//! `morm-admin mgr lint [--url <url>]` (R-0619): risky statements and weak
//! schemas, through `morm_migrate::lint`.
//!
//! It builds the models on scratch, as `makemigrations` does, and reports
//! the schema findings of what they build: foreign keys with no index,
//! redundant indexes (R-0318) and `SECURITY DEFINER` functions with no
//! `SET search_path` of their own (R-0110). With `--url`, it also reads the
//! database there, diffs it against the models, and reports the statement
//! findings of the ops that would bring it to them, each op's own declared
//! ones included (R-0988), only on tables big enough to matter, by the
//! sizes it reads there.
//!
//! Each finding prints as `<rule>: <subject>: <message>` on stdout, and it
//! exits `1` when there's any, `0` when there's none.

use std::process::ExitCode;

use morm_core::config::{Config, Connection};
use morm_core::manifest::Manifest;
use morm_migrate::connect::Connector;
use morm_migrate::lint::{self, Finding, Sizes, Threshold};
use morm_migrate::scratch::Scratch;
use morm_migrate::{catalog, diff, plan};

use crate::cli::{Command, fail};

/// `lint`, in `mgr`'s table.
pub const COMMAND: Command = Command {
    name: "lint",
    about: "report risky statements and weak schemas: lint [--url <url>]",
    run,
};

const USAGE: &str = "usage: morm-admin mgr lint [--url <url>]\n\n\
    Builds the models on the scratch server and reports weak schemas. With\n\
    --url, also reads that database and reports the risky statements that\n\
    would bring it to the models, on tables big enough to matter.\n";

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
    match runtime.block_on(lint(config, &manifest, url.as_deref())) {
        Ok(findings) => report(&findings),
        Err(e) => {
            eprintln!("morm-admin mgr lint: {e}");
            ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(1))
        }
    }
}

/// Prints each finding, and gives exit code `1` when there's any.
fn report(findings: &[Finding]) -> ExitCode {
    for f in findings {
        println!("{f}");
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

/// The findings for `manifest`'s models: the schema findings of what they
/// build on scratch, and with `url`, the statement findings of the ops from
/// the database there to them, on tables big enough to matter.
async fn lint(
    config: &Config,
    manifest: &Manifest,
    url: Option<&str>,
) -> morm_migrate::Result<Vec<Finding>> {
    let scratch = Scratch::from_config(config)?;
    let models = scratch.models_schema(manifest).await;
    scratch.finish().await?;
    let models = models?;
    let mut findings = lint::schema(&models);
    if let Some(url) = url {
        let connection = Connection::from_url(url, "--url")?;
        let mut session = Connector::new(connection)?.open().await?;
        let read = async {
            let live = catalog::read(session.client_mut()).await?;
            let sizes = Sizes::read(session.client()).await?;
            Ok::<_, morm_migrate::Error>((live, sizes))
        }
        .await;
        session.close().await;
        let (live, sizes) = read?;
        let plan = plan(diff(&live, &models));
        findings.extend(lint::by_size(
            lint::statements(plan.ops()),
            &sizes,
            Threshold::DEFAULT,
        ));
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_owned()).collect()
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
