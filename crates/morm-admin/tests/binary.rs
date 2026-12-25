// covers: R-0042
#[test]
fn the_binary_runs() {
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_morm-admin"))
        .status()
        .expect("morm-admin should start");
    assert!(status.success(), "morm-admin exited with {status}");
}

// bench.yml measures this command, so it has to keep exiting 0.
// covers: R-0794
#[test]
fn the_command_bench_measures_exits_zero() {
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_morm-admin"))
        .arg("--version")
        .status()
        .expect("morm-admin should start");
    assert!(
        status.success(),
        "morm-admin --version exited with {status}"
    );
}

fn admin(args: &[&str]) -> (Option<i32>, String, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_morm-admin"))
        .args(args)
        .output()
        .expect("morm-admin should start");
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

// morm-admin dispatches each command through its table, and `mgr`
// dispatches its own commands, each its own module, through another.
// covers: R-0956
#[test]
fn mgr_dispatches_its_commands_by_name() {
    let (code, out, err) = admin(&["mgr"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.starts_with("usage: morm-admin mgr <command>"), "{out}");
    assert!(out.contains("\n  lint  "), "{out}");
    let (code, out, _) = admin(&["--help"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("\n  mgr  "), "{out}");
    let (code, _, err) = admin(&["mgr", "nope"]);
    assert_eq!(code, Some(1));
    assert_eq!(
        err,
        "morm-admin mgr: unknown command `nope`; the commands are: lint\n"
    );
    let (code, _, err) = admin(&["nope"]);
    assert_eq!(code, Some(1));
    assert!(
        err.contains("unknown command `nope`; the commands are: mgr"),
        "{err}"
    );
    let (code, out, _) = admin(&["mgr", "lint", "--help"]);
    assert_eq!(code, Some(0));
    assert!(
        out.starts_with("usage: morm-admin mgr lint [--url <url>]"),
        "{out}"
    );
    let (code, _, err) = admin(&["mgr", "lint", "--fast"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("unknown argument `--fast`"), "{err}");
}
