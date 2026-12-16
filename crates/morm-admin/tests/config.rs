//! morm-admin reads the config through morm-core, so a file the app refuses
//! stops it with the same message (T-0298, T-0322).

use std::path::PathBuf;
use std::process::Command;

use morm_core::config::{Config, File};

/// Runs morm-admin with `text` as its config file and nothing else in its
/// environment, returning its exit code and stderr.
fn run(name: &str, text: &str) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("morm-admin-config-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path: PathBuf = dir.join(format!("{name}.toml"));
    std::fs::write(&path, text).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_morm-admin"))
        .env_clear()
        .env("MORM_CONFIG", &path)
        .output()
        .expect("morm-admin should start");
    std::fs::remove_file(&path).unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// The message the app's config loading gives for the same file.
fn app_message(path: &str, text: &str) -> String {
    Config::load_from(Some(File { path, text }), &|_| None)
        .expect_err("the app refuses it too")
        .message()
        .to_owned()
}

fn refused_alike(name: &str, text: &str) -> String {
    let dir = std::env::temp_dir().join(format!("morm-admin-config-{}", std::process::id()));
    let path = dir.join(format!("{name}.toml"));
    let (code, stderr) = run(name, text);
    let message = app_message(path.to_str().unwrap(), text);
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(stderr, format!("morm-admin: configuration: {message}\n"));
    message
}

// covers: T-0298, R-1235
#[test]
fn a_timezone_key_stops_morm_admin_with_the_apps_message() {
    for (name, text, table) in [
        ("db", "[database]\ntimezone = \"UTC\"\n", "[database]"),
        (
            "mig",
            "[database.migration]\ntimezone = \"UTC\"\n",
            "[database.migration]",
        ),
        ("pool", "[pool]\ntimezone = \"UTC\"\n", "[pool]"),
        ("jobs", "[pools.jobs]\ntimezone = \"UTC\"\n", "[pools.jobs]"),
    ] {
        let message = refused_alike(name, text);
        assert!(
            message.contains(&format!("`timezone` in {table}")),
            "{message}"
        );
        assert!(message.contains("always run in UTC"), "{message}");
    }
}

// covers: T-0322, R-1275
#[test]
fn an_unknown_key_stops_morm_admin_with_the_apps_message() {
    for (name, text, needle) in [
        (
            "cooldwn",
            "[pool]\nstale_cooldwn = \"60s\"\n",
            "Did you mean `stale_cooldown`?",
        ),
        (
            "misplaced",
            "[database]\nwait_timeout = \"5s\"\n",
            "is a setting of [pool]",
        ),
        ("pol", "[pol]\nmax = 4\n", "Did you mean [pool]?"),
        (
            "removed",
            "[migrations]\nstale_first_failure_max = 4\n",
            "was removed",
        ),
    ] {
        let message = refused_alike(name, text);
        assert!(message.contains(needle), "{message}");
        if !needle.contains("removed") {
            assert!(message.contains("the morm.toml morm ships"), "{message}");
        }
    }
    // The shipped file starts it.
    let (code, stderr) = run("shipped", include_str!("../../morm-core/morm.toml"));
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
}
