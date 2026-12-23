//! Getting the models' manifest from `morm-mgr` (R-0045, R-0046).
//!
//! morm-admin never links the user's models. A command that needs them
//! builds the project's `morm-mgr` package with `--cfg morm_mgr`, in a
//! target directory of its own, `<target>/morm-mgr`, so the app's own build
//! never sees the flag and neither build invalidates the other; then runs
//! it and reads the JSON manifest it prints. Commands that don't need the
//! models (`migrate`, `rollback`, `status`, `purge`) never call this, so a
//! production host needs no Rust toolchain.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use morm_core::json;
use morm_core::manifest::Manifest;

/// The package morm-admin builds, a member of the app's workspace.
pub const PACKAGE: &str = "morm-mgr";

/// Why the manifest couldn't be had.
#[derive(Debug)]
pub struct MgrError(String);

impl fmt::Display for MgrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MgrError {}

fn err(message: impl Into<String>) -> MgrError {
    MgrError(message.into())
}

/// The cargo to run: the one that started us, if any, else `cargo`.
fn cargo() -> OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// Runs `cmd`, with its stderr passed through so the developer sees cargo's
/// progress and errors, and returns its stdout, or an error naming `what`.
fn stdout_of(mut cmd: Command, what: &str) -> Result<String, MgrError> {
    let out = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| err(format!("{what}: couldn't start it: {e}")))?;
    if !out.status.success() {
        return Err(err(format!("{what}: {}", out.status)));
    }
    String::from_utf8(out.stdout).map_err(|_| err(format!("{what}: its output isn't UTF-8")))
}

/// The workspace's target directory, as cargo resolves it from the
/// project's config and environment.
fn target_directory(project: &Path) -> Result<PathBuf, MgrError> {
    let mut cmd = Command::new(cargo());
    cmd.args(["metadata", "--format-version=1", "--no-deps"])
        .current_dir(project);
    let out = stdout_of(cmd, "cargo metadata")?;
    let meta = json::parse(&out).map_err(|e| err(format!("cargo metadata: {e}")))?;
    meta.get("target_directory")
        .and_then(json::Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| err("cargo metadata: no target_directory"))
}

/// Adds `--cfg morm_mgr` to the flags cargo passes rustc, keeping the
/// developer's own: appended to `CARGO_ENCODED_RUSTFLAGS` or `RUSTFLAGS`
/// when one is set, since cargo then reads no config; otherwise through
/// `--config build.rustflags`, which cargo joins with the config files'
/// `build.rustflags`. When a config sets `target.<..>.rustflags`, cargo uses
/// those instead and the flag is lost: `morm-mgr` then says so and exits 1,
/// and the developer sets `RUSTFLAGS`.
pub fn add_cfg(cmd: &mut Command, encoded: Option<&OsStr>, plain: Option<&OsStr>) {
    match (encoded, plain) {
        (Some(flags), _) => {
            let mut all = flags.to_owned();
            if !all.is_empty() {
                all.push("\x1f");
            }
            all.push("--cfg\x1fmorm_mgr");
            cmd.env("CARGO_ENCODED_RUSTFLAGS", all);
        }
        (None, Some(flags)) => {
            let mut all = flags.to_owned();
            all.push(" --cfg morm_mgr");
            cmd.env("RUSTFLAGS", all);
        }
        (None, None) => {
            cmd.args(["--config", "build.rustflags=[\"--cfg\", \"morm_mgr\"]"]);
        }
    }
}

/// Builds `package` in `project`'s workspace with `--cfg morm_mgr`, in
/// `target_dir`, and returns the path of its binary of the same name.
pub fn build(project: &Path, package: &str, target_dir: &Path) -> Result<PathBuf, MgrError> {
    let mut cmd = Command::new(cargo());
    cmd.args(["build", "--message-format=json-render-diagnostics", "-p"])
        .arg(package)
        .arg("--target-dir")
        .arg(target_dir)
        .current_dir(project);
    add_cfg(
        &mut cmd,
        std::env::var_os("CARGO_ENCODED_RUSTFLAGS").as_deref(),
        std::env::var_os("RUSTFLAGS").as_deref(),
    );
    let out = stdout_of(cmd, &format!("building {package} with --cfg morm_mgr"))?;
    let mut exe = None;
    for line in out.lines().filter(|l| l.starts_with('{')) {
        let msg = json::parse(line).map_err(|e| err(format!("cargo build's output: {e}")))?;
        let artifact = msg.get("reason").and_then(json::Value::as_str) == Some("compiler-artifact");
        let ours = msg
            .get("target")
            .and_then(|t| t.get("name"))
            .and_then(json::Value::as_str)
            == Some(package);
        if let (true, true, Some(path)) = (
            artifact,
            ours,
            msg.get("executable").and_then(json::Value::as_str),
        ) {
            exe = Some(PathBuf::from(path));
        }
    }
    exe.ok_or_else(|| {
        err(format!(
            "building {package}: it has no binary named {package}"
        ))
    })
}

/// Runs a built `morm-mgr` and reads the manifest it prints.
pub fn run(exe: &Path) -> Result<Manifest, MgrError> {
    let out = stdout_of(Command::new(exe), PACKAGE)?;
    Manifest::from_json(out.trim_end()).map_err(|e| err(format!("{PACKAGE}: {e}")))
}

/// The manifest of `project`'s models: builds its `morm-mgr` package in
/// `<target>/morm-mgr` with `--cfg morm_mgr` and runs it.
pub fn manifest(project: &Path) -> Result<Manifest, MgrError> {
    let target_dir = target_directory(project)?.join(PACKAGE);
    let exe = build(project, PACKAGE, &target_dir)?;
    run(&exe)
}

#[cfg(test)]
#[path = "mgr_tests.rs"]
mod tests;
