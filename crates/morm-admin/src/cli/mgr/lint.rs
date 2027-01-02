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
//!   chain to the models, planned as `makemigrations` plans them, with the
//!   renames a `was` answers (and the names they carry), each op's own
//!   declared ones included (R-0988).
//!   With `--url`, of the lock, rewrite and declared findings only those on
//!   tables big enough to matter, by the sizes it reads there and
//!   `[lint]`'s bounds, and those on tables the chain has and that
//!   database doesn't, which it names on stderr; data lost is reported on
//!   every table. A table the pending migration renames is sized by its old
//!   name, which that database has. `--url` gives sizes and nothing else.
//!
//! The findings whose keys `[lint] accept` lists are left out (R-1315),
//! matched before `--url`'s size filter. Each other one prints as
//! `<rule>: <subject>: <message>` on stdout, and it exits `1` when there's
//! any, `0` when there's none. An accepted key that matched nothing is
//! named on stderr, so it can be dropped.
//!
//! A relative `[migrations] dir` is resolved against the folder of the
//! `morm.toml` that was loaded ([`crate::cli::migrations_dir`]), and an
//! empty chain is said on stderr, with the absolute folder it read.

use std::path::Path;
use std::process::ExitCode;

use morm_core::config::{Config, Connection};
use morm_core::manifest::Manifest;
use morm_migrate::connect::Connector;
use morm_migrate::lint::{self, Finding, Sizes, Threshold};
use morm_migrate::schema::QualifiedName;
use morm_migrate::scratch::{ChainMigration, Scratch};

use crate::cli::{Command, Context, fail};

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
            a if crate::cli::is_help(a) => return Ok(Args::Help),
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

fn run(context: &Context, args: &[String]) -> ExitCode {
    let url = match parse(args) {
        Ok(Args::Help) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Args::Lint { url }) => url,
        Err(e) => return fail(e),
    };
    let config = match context.config() {
        Ok(c) => c,
        Err(code) => return code,
    };
    let project = match std::env::current_dir() {
        Ok(p) => p,
        Err(e) => return fail(format!("morm-admin mgr lint: the current directory: {e}")),
    };
    let dir = crate::cli::migrations_dir(config, &project);
    let chain = match chain(&dir) {
        Ok(c) => c,
        Err(e) => return fail(format!("morm-admin mgr lint: {e}")),
    };
    if chain.is_empty() {
        eprintln!("morm-admin mgr lint: {}", empty_chain(&dir));
    }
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
        Ok(linted) => report(&linted),
        Err(e) => {
            eprintln!("morm-admin mgr lint: {e}");
            ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(1))
        }
    }
}

/// What stderr says when the chain in `dir` is empty.
fn empty_chain(dir: &Path) -> String {
    let what = if dir.exists() {
        "holds no migration"
    } else {
        "doesn't exist"
    };
    format!(
        "the migration chain is empty: [migrations] dir is {}, which {what}, so lint takes every \
         model's table as new and reports no risky statement",
        dir.display()
    )
}

/// The migration chain in `dir`, `[migrations] dir`, as `makemigrations`
/// reads it (R-0594): each migration's up, split at its markers, in chain
/// order; empty when it holds no migration, as for a project that has none
/// yet. A chain `makemigrations` would refuse, diverged, edited or
/// incomplete, is refused the same way.
fn chain(dir: &Path) -> Result<Vec<ChainMigration>, String> {
    let read = morm_migrate::files::read_chain(dir).map_err(|e| e.to_string())?;
    read.iter()
        .map(|m| m.chain_migration().map_err(|e| e.to_string()))
        .collect()
}

/// What [`lint()`] found.
#[derive(Debug)]
pub(crate) struct Linted {
    /// The findings to report.
    pub findings: Vec<Finding>,
    /// The `[lint] accept` keys that matched no finding.
    pub unused: Vec<String>,
    /// With `--url`, the tables the chain has and that database doesn't,
    /// whose findings were kept.
    pub missing: Vec<QualifiedName>,
}

/// Prints each finding, each accepted key that matched none, and each
/// table `--url`'s database lacks, and gives exit code `1` when there's
/// any finding.
fn report(linted: &Linted) -> ExitCode {
    let findings = &linted.findings;
    for f in findings {
        println!("{f}");
    }
    for key in &linted.unused {
        eprintln!(
            "morm-admin mgr lint: [lint] accept lists `{key}`, which matched no finding; drop it"
        );
    }
    for table in &linted.missing {
        eprintln!(
            "morm-admin mgr lint: --url's database has no table {table}, which the migration \
             chain has, so it isn't at the chain's state; that table's findings are kept"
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
/// of the ops from `chain`, replayed on scratch, to the models. Accepted
/// keys are matched first; then with `url` the lock, rewrite and declared
/// findings are kept only on tables big enough to matter by the sizes read
/// there, or that the chain has and that database lacks.
pub(crate) async fn lint(
    config: &Config,
    manifest: &Manifest,
    chain: &[ChainMigration],
    url: Option<&str>,
) -> morm_migrate::Result<Linted> {
    let scratch = Scratch::from_config(config)?;
    // Planned as makemigrations plans it: the renames a `was` answers, and
    // the names they carry, before the diff (R-0594, S32-9).
    let built = morm_migrate::makemigrations::pending(&scratch, manifest, chain).await;
    scratch.finish().await?;
    let (before, models, plan) = built?;
    let mut findings = lint::models(&manifest.models);
    findings.extend(lint::schema(&models));
    findings.extend(lint::statements(plan.ops()));
    // Accepted keys first, so one for a table `--url` finds small is
    // still used, not named as matching nothing.
    let (kept, unused) = lint::accept(findings, &config.lint.accept);
    let unused = unused.into_iter().map(str::to_owned).collect();
    let (findings, missing) = match url {
        None => (kept, Vec::new()),
        Some(url) => {
            let connection = Connection::from_url(url, "--url")?;
            let session = Connector::new(connection)?.open().await?;
            let sizes = Sizes::read(session.client()).await;
            session.close().await;
            let sized = lint::by_size(
                kept,
                &sizes?,
                Threshold::from(&config.lint),
                &before,
                &plan.renamed_tables(),
            );
            (sized.findings, sized.missing)
        }
    };
    Ok(Linted {
        findings,
        unused,
        missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_owned()).collect()
    }

    // The chain is empty for a project with no migrations; a directory
    // holding migrations is read as makemigrations reads it, and one that
    // isn't a whole migration is refused.
    // covers: R-0619, R-0594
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
        assert!(e.contains("0001_init isn't a whole migration"), "{e}");
        std::fs::remove_dir_all(dir.join("0001_init")).unwrap();
        let up = "-- morm:step tx\nCREATE TABLE t (id bigint);\n-- morm:step no-tx\nSELECT 1;\n";
        let down = "-- morm:step tx\nDROP TABLE t;\n";
        let mut meta = morm_migrate::files::Meta::from_json(
            "{\"format\": 1, \"id\": \"a1\", \"parent\": null, \"phase\": null, \
             \"pg_major\": 18, \"schema_before\": \"\", \"schema_after\": \"\", \"objects\": [], \
             \"checksum\": \"\", \"decisions\": [], \"data_effect\": \"none\", \
             \"down_data_effect\": \"none\", \"hand_written\": false, \"op_data\": {\"up\": [], \"down\": []}}",
        )
        .unwrap();
        meta.checksum = morm_migrate::files::checksum(up, down, &meta);
        morm_migrate::files::write(&dir, "0001_init", up, down, &meta).unwrap();
        let read = chain(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].id, "a1");
        assert_eq!(read[0].steps.len(), 2);
    }

    // A relative [migrations] dir is the loaded morm.toml's folder's, or
    // the current directory's when none was loaded; an absolute one stays.
    // covers: R-0619
    #[test]
    fn the_migrations_dir_is_the_loaded_morm_tomls_folders() {
        let cwd = Path::new("/no/such/work");
        let loaded = |path: &str, text: &str| {
            morm_migrate::load_config_from(Some(morm_core::config::File { path, text }), &|_| None)
                .unwrap()
        };
        let none = Config::default();
        assert_eq!(
            crate::cli::migrations_dir(&none, cwd),
            Path::new("/no/such/work/morm-migrations")
        );
        let here = loaded("morm.toml", "");
        assert_eq!(
            crate::cli::migrations_dir(&here, cwd),
            Path::new("/no/such/work/morm-migrations")
        );
        let named = loaded("/no/such/conf/morm.toml", "");
        assert_eq!(
            crate::cli::migrations_dir(&named, cwd),
            Path::new("/no/such/conf/morm-migrations")
        );
        let relative = loaded("deploy/morm.toml", "[migrations]\ndir = \"m\"\n");
        assert_eq!(
            crate::cli::migrations_dir(&relative, cwd),
            Path::new("/no/such/work/deploy/m")
        );
        let absolute = loaded("/no/such/conf/morm.toml", "[migrations]\ndir = \"/m\"\n");
        assert_eq!(crate::cli::migrations_dir(&absolute, cwd), Path::new("/m"));
    }

    // An empty chain is said with the absolute folder read.
    // covers: R-0619
    #[test]
    fn an_empty_chain_is_said_with_its_folder() {
        let said = empty_chain(Path::new("/work/space/morm-migrations"));
        assert!(
            said.contains("/work/space/morm-migrations, which doesn't exist"),
            "{said}"
        );
        assert!(said.contains("no risky statement"), "{said}");
        let here = std::env::current_dir().unwrap();
        assert!(empty_chain(&here).contains("which holds no migration"));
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
        assert_eq!(parse(&strings(&["help"])), Ok(Args::Help));
        assert_eq!(parse(&strings(&["--url", "x", "help"])), Ok(Args::Help));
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
