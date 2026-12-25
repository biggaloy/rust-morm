//! `morm-admin mgr lint [--url <url>]` (R-0619): risky statements and weak
//! schemas, through `morm_migrate::lint`.
//!
//! It replays the migration chain on scratch and builds the models there,
//! as `makemigrations` does, and reports:
//!
//! - the model findings of the manifest: columns named like a secret that
//!   aren't `secret` (R-0263), `Decimal` fields on an unbounded `numeric`
//!   (R-0427);
//! - the schema findings of what the models build: foreign keys with no
//!   index, redundant indexes (R-0318) and `SECURITY DEFINER` functions
//!   with no `SET search_path` of their own (R-0110);
//! - the statement findings of the pending migration, the ops from the
//!   chain to the models, each op's own declared ones included (R-0988).
//!   With `--url`, only those on tables big enough to matter, by the sizes
//!   it reads there and `[lint]`'s bounds; `--url` gives sizes and nothing
//!   else.
//!
//! The findings whose keys `[lint] accept` lists are left out (R-1315).
//! Each other one prints as `<rule>: <subject>: <message>` on stdout, and it
//! exits `1` when there's any, `0` when there's none. An accepted key that
//! matched nothing is named on stderr, so it can be dropped.

use std::path::Path;
use std::process::ExitCode;

use morm_core::config::{Config, Connection};
use morm_core::manifest::Manifest;
use morm_migrate::connect::Connector;
use morm_migrate::lint::{self, Finding, Sizes, Threshold};
use morm_migrate::scratch::{ChainMigration, Scratch};
use morm_migrate::{diff, plan};

use crate::cli::{Command, fail};

/// `lint`, in `mgr`'s table.
pub const COMMAND: Command = Command {
    name: "lint",
    about: "report risky statements and weak schemas: lint [--url <url>]",
    run,
};

const USAGE: &str = "usage: morm-admin mgr lint [--url <url>]\n\n\
    Builds the migration chain and the models on the scratch server and\n\
    reports weak schemas and the risky statements of the pending migration.\n\
    With --url, reads that database's table sizes and reports risky\n\
    statements only on tables big enough to matter ([lint] in morm.toml).\n\
    Findings listed in [lint] accept are left out.\n";

/// What `lint`'s arguments ask for.
#[derive(Debug, PartialEq, Eq)]
enum Args {
    Help,
    Lint { url: Option<String> },
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut url = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let value = match arg.as_str() {
            "--help" | "-h" => return Ok(Args::Help),
            "--url" => rest
                .next()
                .cloned()
                .ok_or("morm-admin mgr lint: --url needs a URL")?,
            a if a.starts_with("--url=") => a["--url=".len()..].to_owned(),
            a => {
                return Err(format!(
                    "morm-admin mgr lint: unknown argument `{a}`\n\n{USAGE}"
                ));
            }
        };
        if url.replace(value).is_some() {
            return Err("morm-admin mgr lint: --url is given twice".to_owned());
        }
    }
    Ok(Args::Lint { url })
}

fn run(config: &Config, args: &[String]) -> ExitCode {
    let url = match parse(args) {
        Ok(Args::Help) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Args::Lint { url }) => url,
        Err(e) => return fail(e),
    };
    let project = match std::env::current_dir() {
        Ok(p) => p,
        Err(e) => return fail(format!("morm-admin mgr lint: the current directory: {e}")),
    };
    let chain = match chain(&project.join(&config.migrations.dir)) {
        Ok(c) => c,
        Err(e) => return fail(format!("morm-admin mgr lint: {e}")),
    };
    let manifest = match crate::mgr::manifest(&project) {
        Ok(m) => m,
        Err(e) => return fail(format!("morm-admin mgr lint: {e}")),
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => return fail(format!("morm-admin mgr lint: {e}")),
    };
    match runtime.block_on(lint(config, &manifest, &chain, url.as_deref())) {
        Ok((findings, unused)) => report(&findings, &unused),
        Err(e) => {
            eprintln!("morm-admin mgr lint: {e}");
            ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(1))
        }
    }
}

/// The migration chain in `dir`, `[migrations] dir`: empty when it holds
/// no migration, as for a project that has none yet. Reading a chain of
/// migrations is `makemigrations`' own work, so lint refuses a directory
/// that holds one rather than lint against the wrong chain.
fn chain(dir: &Path) -> Result<Vec<ChainMigration>, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        if entry.path().is_dir() {
            return Err(format!(
                "{} holds migrations, and this morm-admin can't read a migration chain yet, so \
                 it can't lint the pending migration against it; it lints a project with no \
                 migrations",
                dir.display()
            ));
        }
    }
    Ok(Vec::new())
}

/// Prints each finding and each accepted key that matched none, and gives
/// exit code `1` when there's any finding.
fn report(findings: &[Finding], unused: &[String]) -> ExitCode {
    for f in findings {
        println!("{f}");
    }
    for key in unused {
        eprintln!(
            "morm-admin mgr lint: [lint] accept lists `{key}`, which matched no finding; drop it"
        );
    }
    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "morm-admin mgr lint: {} finding{}",
            findings.len(),
            if findings.len() == 1 { "" } else { "s" }
        );
        ExitCode::from(1)
    }
}

/// The findings for `manifest`'s models, less those `[lint] accept` lists,
/// and the accepted keys that matched none: the model findings, the schema
/// findings of what the models build on scratch, and the statement findings
/// of the ops from `chain`, replayed on scratch, to the models; with `url`,
/// only those on tables big enough to matter by the sizes read there.
pub(crate) async fn lint(
    config: &Config,
    manifest: &Manifest,
    chain: &[ChainMigration],
    url: Option<&str>,
) -> morm_migrate::Result<(Vec<Finding>, Vec<String>)> {
    let scratch = Scratch::from_config(config)?;
    let built = async {
        let before = scratch.chain_schema(chain).await?;
        let models = scratch.models_schema(manifest).await?;
        Ok::<_, morm_migrate::Error>((before, models))
    }
    .await;
    scratch.finish().await?;
    let (before, models) = built?;
    let mut findings = lint::models(&manifest.models);
    findings.extend(lint::schema(&models));
    let plan = plan(diff(&before, &models));
    let statements = lint::statements(plan.ops());
    match url {
        None => findings.extend(statements),
        Some(url) => {
            let connection = Connection::from_url(url, "--url")?;
            let session = Connector::new(connection)?.open().await?;
            let sizes = Sizes::read(session.client()).await;
            session.close().await;
            findings.extend(lint::by_size(
                statements,
                &sizes?,
                Threshold::from(&config.lint),
            ));
        }
    }
    let (kept, unused) = lint::accept(findings, &config.lint.accept);
    let unused = unused.into_iter().map(str::to_owned).collect();
    Ok((kept, unused))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_owned()).collect()
    }

    // The chain is empty for a project with no migrations; a directory
    // holding one is refused rather than linted against the wrong chain.
    // covers: R-0619
    #[test]
    fn a_project_with_no_migrations_has_an_empty_chain() {
        let dir = std::env::temp_dir().join(format!("morm-lint-chain-{}", std::process::id()));
        assert_eq!(chain(&dir.join("none")), Ok(Vec::new()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(chain(&dir), Ok(Vec::new()));
        std::fs::write(dir.join("README"), "notes").unwrap();
        assert_eq!(chain(&dir), Ok(Vec::new()));
        std::fs::create_dir(dir.join("0001_init")).unwrap();
        let e = chain(&dir).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(e.contains("holds migrations"), "{e}");
    }

    // covers: R-0619
    #[test]
    fn url_is_read_in_either_form_once() {
        assert_eq!(parse(&[]), Ok(Args::Lint { url: None }));
        let url = Some("postgres://h/db".to_owned());
        assert_eq!(
            parse(&strings(&["--url", "postgres://h/db"])),
            Ok(Args::Lint { url: url.clone() })
        );
        assert_eq!(
            parse(&strings(&["--url=postgres://h/db"])),
            Ok(Args::Lint { url })
        );
        assert_eq!(parse(&strings(&["-h"])), Ok(Args::Help));
        assert!(
            parse(&strings(&["--url"]))
                .unwrap_err()
                .contains("needs a URL")
        );
        assert!(
            parse(&strings(&["--url", "a", "--url", "b"]))
                .unwrap_err()
                .contains("twice")
        );
        assert!(
            parse(&strings(&["--fast"]))
                .unwrap_err()
                .contains("unknown argument `--fast`")
        );
    }
}

#[cfg(all(test, feature = "postgres-tests"))]
#[path = "lint_tests.rs"]
mod pg_tests;
