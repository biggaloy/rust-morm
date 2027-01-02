//! `morm-admin mgr makemigrations [--plan] [--json] [-n name] [--decide
//! ID=OPT] [--decisions F] [--empty] [--fast]` (R-0949), through
//! `morm_migrate::makemigrations`: a migration is written to
//! `[migrations] dir` only once it's proven on the scratch server.
//!
//! It builds `morm-mgr` for the models' manifest (`--empty` needs none),
//! runs its work in a spawned task, and awaits the scratch cleanup before
//! it exits on every path, Ctrl-C included (R-0595). Each open decision is
//! asked at a terminal; otherwise, or with `--json`, it's printed with its
//! ID quoted for the shell, its evidence and its options, and the run
//! exits `3`. Exit codes (R-0588): `0` ok, `1` error, `2` refused, `3`
//! open decisions.

use std::io::{BufRead, IsTerminal, Write};
use std::process::ExitCode;
use std::sync::Arc;

use morm_core::json::Value;
use morm_core::manifest::Manifest;
use morm_migrate::decision::{Answers, Decision, Direction};
use morm_migrate::files;
use morm_migrate::makemigrations::{
    Effect, Options, Outcome, Status, Stopped, guarded, makemigrations,
};
use morm_migrate::scratch::Scratch;

use crate::cli::{Command, Context, fail};

/// `makemigrations`, in `mgr`'s table.
pub const COMMAND: Command = Command {
    name: "makemigrations",
    about: "prove and write the next migration: makemigrations [--plan] [--json] [-n name] \
            [--decide ID=OPT] [--decisions F] [--empty] [--fast]",
    run,
};

const USAGE: &str = "usage: morm-admin mgr makemigrations [--plan] [--json] [-n name] \
    [--decide ID=OPT] [--decisions F] [--empty] [--fast]\n\n\
    Diffs the migration chain against the models on the scratch server, proves the\n\
    migration there (up reaches the models, down returns, up again, with rows, and\n\
    lint), and only then writes it to [migrations] dir.\n\n\
    \x20 --plan          prove it and print it; write nothing\n\
    \x20 --json          print the outcome as JSON, and ask nothing\n\
    \x20 -n name         the migration's folder name after its number\n\
    \x20 --decide ID=OPT answer a decision, by the ID it printed (repeatable)\n\
    \x20 --decisions F   answer decisions from a file of ID=OPT lines\n\
    \x20 --empty         write an empty migration, for hand-written steps\n\
    \x20 --fast          the simple form where a form for live tables exists\n\n\
    Exit codes: 0 ok, 1 error, 2 refused, 3 open decisions.\n";

/// What the arguments ask for.
#[derive(Debug, Default, PartialEq, Eq)]
struct Args {
    help: bool,
    plan: bool,
    json: bool,
    name: Option<String>,
    decide: Vec<String>,
    decisions: Option<String>,
    empty: bool,
    fast: bool,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut out = Args::default();
    let mut rest = args.iter();
    let value = |flag: &str, v: Option<&String>| {
        v.cloned()
            .ok_or_else(|| format!("morm-admin mgr makemigrations: {flag} needs a value"))
    };
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            a if crate::cli::is_help(a) => out.help = true,
            "--plan" => out.plan = true,
            "--json" => out.json = true,
            "--empty" => out.empty = true,
            "--fast" => out.fast = true,
            "-n" | "--name" => {
                let n = value(arg, rest.next())?;
                if out.name.replace(n).is_some() {
                    return Err("morm-admin mgr makemigrations: -n is given twice".to_owned());
                }
            }
            "--decide" => out.decide.push(value(arg, rest.next())?),
            "--decisions" => {
                let f = value(arg, rest.next())?;
                if out.decisions.replace(f).is_some() {
                    return Err(
                        "morm-admin mgr makemigrations: --decisions is given twice".to_owned()
                    );
                }
            }
            a if a.starts_with("--decide=") => out.decide.push(a["--decide=".len()..].to_owned()),
            a if a.starts_with("--name=") => out.name = Some(a["--name=".len()..].to_owned()),
            a if a.starts_with("--decisions=") => {
                out.decisions = Some(a["--decisions=".len()..].to_owned());
            }
            a => {
                return Err(format!(
                    "morm-admin mgr makemigrations: unknown argument `{a}`\n\n{USAGE}"
                ));
            }
        }
    }
    Ok(out)
}

/// The answers `--decide` and `--decisions` give.
fn answers(args: &Args) -> Result<Answers, String> {
    let mut answers = Answers::new();
    if let Some(path) = &args.decisions {
        let text = std::fs::read_to_string(path).map_err(|e| format!("--decisions {path}: {e}"))?;
        answers
            .add_file(&text)
            .map_err(|e| format!("--decisions {path}: {e}"))?;
    }
    for a in &args.decide {
        answers.add(a).map_err(|e| format!("--decide: {e}"))?;
    }
    Ok(answers)
}

/// Asks a decision on the terminal: its description on stderr, an option
/// read from stdin; an empty line leaves it open.
fn prompt(decision: Decision) -> Option<String> {
    let mut err = std::io::stderr().lock();
    let _ = writeln!(err, "{}", decision.describe());
    loop {
        let _ = write!(
            err,
            "  your answer ({}, or empty to leave it open): ",
            decision.options.join("/")
        );
        let _ = err.flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        if decision.options.iter().any(|o| o == line) {
            return Some(line.to_owned());
        }
        let _ = writeln!(err, "  {line} isn't one of its options");
    }
}

fn run(context: &Context, args: &[String]) -> ExitCode {
    let args = match parse(args) {
        Ok(a) if a.help => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let answers = match answers(&args) {
        Ok(a) => a,
        Err(e) => return fail(format!("morm-admin mgr makemigrations: {e}")),
    };
    let config = match context.config() {
        Ok(c) => c.clone(),
        Err(code) => return code,
    };
    let project = match std::env::current_dir() {
        Ok(p) => p,
        Err(e) => {
            return fail(format!(
                "morm-admin mgr makemigrations: the current directory: {e}"
            ));
        }
    };
    let dir = crate::cli::migrations_dir(&config, &project);
    let manifest = if args.empty {
        Manifest::new("", &[], &[])
    } else {
        match crate::mgr::manifest(&project) {
            Ok(m) => m,
            Err(e) => return fail(format!("morm-admin mgr makemigrations: {e}")),
        }
    };
    let interactive =
        !args.json && std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let options = Options {
        name: args.name.clone(),
        answers,
        plan_only: args.plan,
        empty: args.empty,
        fast: args.fast,
        // On stderr with --json too, whose object goes to stdout.
        progress: Some(Arc::new(|line: &str| {
            eprintln!("morm-admin mgr makemigrations: {line}");
        })),
        prompt: interactive.then(|| Arc::new(prompt) as morm_migrate::makemigrations::Prompt),
        ..Options::default()
    };
    let scratch = match Scratch::from_config(&config) {
        Ok(s) => Arc::new(s),
        Err(e) => return fail(format!("morm-admin mgr makemigrations: {e}")),
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => return fail(format!("morm-admin mgr makemigrations: {e}")),
    };
    let (result, finished) = runtime.block_on(async {
        let s = scratch.clone();
        let work = async move { makemigrations(&s, &config, &manifest, &dir, options).await };
        // Ctrl-C, or SIGTERM, as a cancelled CI job sends (S32-18).
        let stop = async {
            #[cfg(unix)]
            let term = async {
                match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                    Ok(mut s) => {
                        s.recv().await;
                    }
                    Err(_) => std::future::pending::<()>().await,
                }
            };
            #[cfg(not(unix))]
            let term = std::future::pending::<()>();
            let ctrl = async {
                if tokio::signal::ctrl_c().await.is_err() {
                    std::future::pending::<()>().await;
                }
            };
            let (mut ctrl, mut term) = (std::pin::pin!(ctrl), std::pin::pin!(term));
            std::future::poll_fn(|cx| {
                if ctrl.as_mut().poll(cx).is_ready() || term.as_mut().poll(cx).is_ready() {
                    std::task::Poll::Ready(())
                } else {
                    std::task::Poll::Pending
                }
            })
            .await;
        };
        guarded(&scratch, work, stop, None).await
    });
    // A prompt's thread can still be in `read_line` after Ctrl-C: don't
    // wait for it, so the process exits now (S32-18).
    runtime.shutdown_background();
    let left = finished.err();
    if let Some(e) = &left {
        eprintln!("morm-admin mgr makemigrations: {e}");
    }
    let code = match result {
        Ok(outcome) => report(&outcome, &args),
        Err(Stopped::Error(e)) => {
            eprintln!("morm-admin mgr makemigrations: {e}");
            ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(1))
        }
        Err(stopped) => {
            eprintln!(
                "morm-admin mgr makemigrations: {stopped}; nothing was written, and its \
                 temporary databases were dropped"
            );
            ExitCode::from(1)
        }
    };
    if left.is_some() && code == ExitCode::SUCCESS {
        ExitCode::from(1)
    } else {
        code
    }
}

fn s(text: &str) -> Value {
    Value::String(text.to_owned())
}

/// The outcome as one JSON object: its status, exit code, folder, every
/// decision with its ID, evidence, options and answer, the refusals, the
/// answers no decision has, the data effects of a migration written by hand
/// it proved, with why, and the SQL.
fn json(outcome: &Outcome) -> String {
    let status = match &outcome.status {
        Status::NoChanges => "no-changes",
        Status::Planned => "planned",
        Status::Written(_) => "written",
        Status::Open => "open-decisions",
        Status::Refused => "refused",
    };
    let decisions = outcome
        .decisions
        .iter()
        .map(|(d, a)| {
            Value::Object(vec![
                ("id".to_owned(), s(&d.id)),
                ("quoted_id".to_owned(), s(&d.quoted_id())),
                ("kind".to_owned(), s(&d.kind)),
                ("direction".to_owned(), s(d.direction.as_str())),
                ("question".to_owned(), s(&d.question)),
                (
                    "evidence".to_owned(),
                    Value::Object(d.evidence.iter().map(|(k, v)| (k.clone(), s(v))).collect()),
                ),
                (
                    "options".to_owned(),
                    Value::Array(d.options.iter().map(|o| s(o)).collect()),
                ),
                ("answer".to_owned(), a.as_deref().map_or(Value::Null, s)),
            ])
        })
        .collect();
    let list = |items: &[String]| Value::Array(items.iter().map(|i| s(i)).collect());
    let folder = match &outcome.status {
        Status::Written(p) => s(&p.display().to_string()),
        _ => s(&outcome.folder),
    };
    let value = Value::Object(vec![
        ("status".to_owned(), s(status)),
        (
            "exit_code".to_owned(),
            Value::Number(outcome.exit_code().to_string()),
        ),
        ("folder".to_owned(), folder),
        ("decisions".to_owned(), Value::Array(decisions)),
        ("refusals".to_owned(), list(&outcome.refusals)),
        ("unknown".to_owned(), list(&outcome.unknown)),
        ("left_out".to_owned(), list(&outcome.left_out)),
        ("swept".to_owned(), list(&outcome.swept)),
        (
            "sealed".to_owned(),
            outcome
                .sealed
                .as_ref()
                .map_or(Value::Null, |p| s(&p.display().to_string())),
        ),
        (
            "effects".to_owned(),
            Value::Array(
                outcome
                    .effects
                    .iter()
                    .map(|e| {
                        Value::Object(vec![
                            ("direction".to_owned(), s(e.direction.as_str())),
                            ("data_effect".to_owned(), s(&e.effect)),
                            ("why".to_owned(), list(&e.why)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("up".to_owned(), s(&outcome.up)),
        ("down".to_owned(), s(&outcome.down)),
    ]);
    let mut out = String::new();
    files::write_value(&mut out, &value, 0);
    out.push('\n');
    out
}

/// A hand-written migration's effect one way, with why (S32-46).
fn effect(e: &Effect) -> String {
    let (file, flag) = match e.direction {
        Direction::Down => (
            "down.sql",
            ", so rollback will ask for --accept-data-loss before it",
        ),
        _ => ("up.sql", ""),
    };
    if e.why.is_empty() {
        return format!("{file}'s data effect is {}", e.effect);
    }
    format!(
        "{file}'s data effect is {}{flag}: {}",
        e.effect,
        e.why.join("; ")
    )
}

/// Prints the outcome, and gives its exit code.
fn report(outcome: &Outcome, args: &Args) -> ExitCode {
    if args.json {
        print!("{}", json(outcome));
        return ExitCode::from(outcome.exit_code());
    }
    let say = |m: &str| eprintln!("morm-admin mgr makemigrations: {m}");
    for name in &outcome.swept {
        say(&format!(
            "dropped {name}, a temporary database an earlier run left"
        ));
    }
    if let Some(p) = &outcome.sealed {
        say(&format!(
            "proved the SQL written by hand in {}{}",
            p.display(),
            if args.plan {
                "; with --plan its meta.json isn't written"
            } else {
                ", and wrote its fingerprints, data effects and checksum to its meta.json"
            }
        ));
    }
    for e in &outcome.effects {
        say(&effect(e));
    }
    for id in &outcome.unknown {
        say(&format!(
            "no decision of this run has the ID {}; it's ignored",
            morm_migrate::decision::shell_quote(id)
        ));
    }
    for l in &outcome.left_out {
        say(&format!("NOT PROVEN: {l}"));
    }
    for r in &outcome.refusals {
        say(&format!("refused: {r}"));
    }
    for d in outcome.open() {
        eprintln!("{}", d.describe());
    }
    match &outcome.status {
        Status::NoChanges => say("the models match the migration chain: nothing to write"),
        Status::Planned => {
            say(&format!(
                "proven; with --plan nothing is written ({})",
                outcome.folder
            ));
            println!("-- up.sql\n{}-- down.sql\n{}", outcome.up, outcome.down);
        }
        Status::Written(p) => say(&format!("proven and written to {}", p.display())),
        Status::Open => say(&format!(
            "{} open decision(s): answer each with --decide '<ID>'=<option> and run it again; \
             nothing was written",
            outcome.open().count()
        )),
        Status::Refused => say("refused: nothing was written"),
    }
    ExitCode::from(outcome.exit_code())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_owned()).collect()
    }

    // covers: R-0949
    #[test]
    fn every_option_is_read() {
        let a = parse(&strings(&[
            "--plan",
            "--json",
            "-n",
            "add",
            "--decide",
            "a/b=x",
            "--decide=c=d=y",
            "--decisions",
            "f",
            "--empty",
            "--fast",
        ]))
        .unwrap();
        assert_eq!(
            a,
            Args {
                help: false,
                plan: true,
                json: true,
                name: Some("add".to_owned()),
                decide: vec!["a/b=x".to_owned(), "c=d=y".to_owned()],
                decisions: Some("f".to_owned()),
                empty: true,
                fast: true,
            }
        );
        assert!(parse(&strings(&["-h"])).unwrap().help);
        assert!(
            parse(&strings(&["-n"]))
                .unwrap_err()
                .contains("needs a value")
        );
        assert!(
            parse(&strings(&["-n", "a", "-n", "b"]))
                .unwrap_err()
                .contains("twice")
        );
        assert!(
            parse(&strings(&["--url"]))
                .unwrap_err()
                .contains("unknown argument")
        );
    }

    // covers: R-0587, R-1095
    #[test]
    fn answers_come_from_decide_and_a_file() {
        let dir = std::env::temp_dir().join(format!("morm-decisions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("answers");
        std::fs::write(&file, "# answers\nm/rename/public.\"a =b\"/00=rename\n").unwrap();
        let args = Args {
            decide: vec!["m/lossy/public.t.c/11=accept".to_owned()],
            decisions: Some(file.display().to_string()),
            ..Args::default()
        };
        let a = answers(&args).unwrap();
        assert_eq!(a.get("m/rename/public.\"a =b\"/00"), Some("rename"));
        assert_eq!(a.get("m/lossy/public.t.c/11"), Some("accept"));
        let clash = Args {
            decide: vec!["m/rename/public.\"a =b\"/00=drop".to_owned()],
            ..args
        };
        assert!(answers(&clash).unwrap_err().contains("both"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // covers: R-0588
    #[test]
    fn the_json_outcome_holds_the_exit_code() {
        let mut o = Outcome {
            status: Status::Refused,
            decisions: Vec::new(),
            refusals: vec!["no".to_owned()],
            unknown: Vec::new(),
            left_out: vec!["3 rows of t".to_owned()],
            swept: Vec::new(),
            up: String::new(),
            down: String::new(),
            meta: None,
            folder: "0001_migration".to_owned(),
            sealed: None,
            effects: vec![Effect {
                direction: Direction::Down,
                effect: "lossy".to_owned(),
                why: vec!["`DELETE FROM t` isn't known to keep every row and value".to_owned()],
            }],
        };
        assert_eq!(
            effect(&o.effects[0]),
            "down.sql's data effect is lossy, so rollback will ask for --accept-data-loss before \
             it: `DELETE FROM t` isn't known to keep every row and value"
        );
        let text = json(&o);
        let v = morm_core::json::parse(&text).unwrap();
        assert_eq!(v.get("exit_code").and_then(Value::as_u32), Some(2));
        assert_eq!(v.get("status").and_then(Value::as_str), Some("refused"));
        let Some(Value::Array(effects)) = v.get("effects") else {
            panic!("{text}");
        };
        let of = |k: &str| effects[0].get(k).and_then(Value::as_str);
        assert_eq!(
            (of("direction"), of("data_effect")),
            (Some("down"), Some("lossy"))
        );
        o.status = Status::Open;
        let v = morm_core::json::parse(&json(&o)).unwrap();
        assert_eq!(v.get("exit_code").and_then(Value::as_u32), Some(3));
    }
}
