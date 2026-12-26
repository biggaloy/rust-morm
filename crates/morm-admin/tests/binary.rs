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

/// A Cargo workspace of one member, `app`, in a new folder named for
/// `name`, with a broken `morm.toml` in `broken/` and a good one in
/// `elsewhere/`.
fn workspace(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("morm-admin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app/src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("app/Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(root.join("app/src/lib.rs"), "").unwrap();
    std::fs::create_dir_all(root.join("broken")).unwrap();
    std::fs::write(root.join("broken/morm.toml"), "[pol]\nmax = 4\n").unwrap();
    std::fs::create_dir_all(root.join("elsewhere")).unwrap();
    std::fs::write(
        root.join("elsewhere/morm.toml"),
        "[lint]\nbig_table_rows = 5\n",
    )
    .unwrap();
    root
}

fn admin_in(
    dir: &std::path::Path,
    config: Option<&std::path::Path>,
    args: &[&str],
) -> (Option<i32>, String, String) {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_morm-admin"));
    cmd.args(args).current_dir(dir).env_remove("MORM_CONFIG");
    if let Some(config) = config {
        cmd.env("MORM_CONFIG", config);
    }
    let out = cmd.output().expect("morm-admin should start");
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

// Help at every level needs no config, so it works beside a broken
// morm.toml; the command itself, and morm-admin with no arguments, still
// stop on it.
// covers: R-0956
#[test]
fn help_works_beside_a_broken_morm_toml() {
    let root = workspace("help");
    let broken = root.join("broken");
    for args in [
        &["--help"][..],
        &["help"],
        &["mgr", "-h"],
        &["mgr", "help"],
        &["mgr", "lint", "--help"],
    ] {
        let (code, out, err) = admin_in(&broken, None, args);
        assert_eq!(code, Some(0), "{args:?}: {err}");
        assert!(out.starts_with("usage: morm-admin"), "{args:?}: {out}");
    }
    for args in [&[][..], &["mgr"], &["mgr", "lint"]] {
        let (code, _, err) = admin_in(&broken, None, args);
        assert_eq!(code, Some(1), "{args:?}");
        assert!(
            err.starts_with("morm-admin: configuration: ") && err.contains("`pol`"),
            "{args:?}: {err}"
        );
    }
    std::fs::remove_dir_all(&root).unwrap();
}

// `[migrations] dir` is the workspace root's, so a member's folder and a
// morm.toml named by MORM_CONFIG elsewhere both find the chain, and Q6's
// refusal of a chain it can't read holds; an empty chain is said on stderr.
// covers: R-0619
#[test]
fn the_migration_chain_is_found_from_a_member_and_with_morm_config() {
    let root = workspace("chain");
    let canonical = root.canonicalize().unwrap();
    let migrations = canonical.join("morm-migrations");
    // No chain yet: said, with the folder, before the models are built
    // (this workspace has no morm-mgr, so that fails after).
    let (code, _, err) = admin_in(&root.join("app"), None, &["mgr", "lint"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(
        err.contains(&format!(
            "the migration chain is empty: [migrations] dir is {}, which doesn't exist",
            migrations.display()
        )),
        "{err}"
    );
    std::fs::create_dir_all(migrations.join("0001_init")).unwrap();
    let elsewhere = root.join("elsewhere/morm.toml");
    for (dir, config) in [
        (root.join("app"), None),
        (root.clone(), Some(elsewhere.as_path())),
        (root.join("app/src"), Some(elsewhere.as_path())),
    ] {
        let (code, _, err) = admin_in(&dir, config, &["mgr", "lint"]);
        assert_eq!(code, Some(1), "{}: {err}", dir.display());
        assert!(
            err.contains(&format!("{} holds migrations", migrations.display())),
            "{}: {err}",
            dir.display()
        );
    }
    std::fs::remove_dir_all(&root).unwrap();
}
