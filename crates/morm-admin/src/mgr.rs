//! Getting the models' manifest from `morm-mgr` (R-0045, R-0046).
//!
//! morm-admin never links the user's models. A command that needs them:
//!
//! 1. reads the workspace with `cargo metadata`, and refuses a workspace with
//!    no `morm-mgr` package (naming `morm-admin init`) or a crate built
//!    against another `morm` than `morm-mgr`'s, whose models would register
//!    in that morm's list and be missed;
//! 2. writes `morm-mgr`'s list of crates: every workspace crate with a
//!    library that depends on morm, as a dependency in its `Cargo.toml`
//!    between the `# morm-admin: crates` lines, and as `use <crate> as _;`
//!    in `src/crates.rs`, with any crate `morm-mgr` names by hand, so a crate
//!    added later is never missed and the linker keeps each one (proof 10);
//! 3. builds `morm-mgr`, and every binary crate that depends on morm (where
//!    a model is a compile error, since `morm-mgr` can't link it), with
//!    `--cfg morm_mgr` added to the developer's own rustflags, in a target
//!    directory of the workspace's own, `<target>/morm-mgr/<key>`, so the
//!    app's build never sees the flag and two workspaces sharing a target
//!    directory never share a `morm-mgr`;
//! 4. runs it and reads the JSON manifest it prints, refusing one from any
//!    `morm-mgr` but this workspace's.
//!
//! Commands that don't need the models (`migrate`, `rollback`, `status`,
//! `purge`) never call this, so a production host needs no Rust toolchain.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use morm_core::json::{self, Value};
use morm_core::manifest::{Manifest, NO_CFG_EXIT};

/// The package morm-admin builds, a member of the app's workspace.
pub const PACKAGE: &str = "morm-mgr";

/// The line in `morm-mgr`'s `Cargo.toml` after which morm-admin writes the
/// crates with models, as dependencies.
pub const CRATES_BEGIN: &str = "# morm-admin: crates";

/// The line that ends them.
pub const CRATES_END: &str = "# morm-admin: end of crates";

/// The file, in `morm-mgr`'s package, where morm-admin writes a
/// `use <crate> as _;` for each crate with models; its `main.rs` includes
/// it.
pub const CRATES_RS: &str = "src/crates.rs";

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

/// The environment cargo and `morm-mgr` run with: morm-admin's own, with
/// any variable set or removed here. Tests use it to run cargo under each
/// kind of rustflags without changing the test process's environment.
#[derive(Clone, Debug, Default)]
pub struct Env {
    vars: Vec<(OsString, Option<OsString>)>,
}

impl Env {
    /// Sets `key` for the commands.
    pub fn set(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.vars.push((key.into(), Some(value.into())));
        self
    }

    /// Removes `key` for the commands.
    pub fn remove(mut self, key: impl Into<OsString>) -> Self {
        self.vars.push((key.into(), None));
        self
    }

    /// `key`'s value as the commands see it.
    fn get(&self, key: &str) -> Option<OsString> {
        match self.vars.iter().rev().find(|(k, _)| k == key) {
            Some((_, v)) => v.clone(),
            None => std::env::var_os(key),
        }
    }

    fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut cmd = Command::new(program);
        for (k, v) in &self.vars {
            match v {
                Some(v) => cmd.env(k, v),
                None => cmd.env_remove(k),
            };
        }
        cmd
    }

    /// A cargo command: the cargo that started us, if any, else `cargo`.
    fn cargo(&self) -> Command {
        self.command(self.get("CARGO").unwrap_or_else(|| "cargo".into()))
    }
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
        return Err(err(format!(
            "{what}: {} (cargo's own message is above)",
            out.status
        )));
    }
    String::from_utf8(out.stdout).map_err(|_| err(format!("{what}: its output isn't UTF-8")))
}

/// `cargo metadata` of the workspace at `project`, resolved, as it builds.
fn metadata(project: &Path, env: &Env) -> Result<Value, MgrError> {
    let mut cmd = env.cargo();
    cmd.args(["metadata", "--format-version=1"])
        .current_dir(project);
    let out = stdout_of(cmd, "cargo metadata").map_err(|e| {
        err(format!(
            "{e}. If cargo names a dependency of {PACKAGE} between its `{CRATES_BEGIN}` and \
             `{CRATES_END}` lines that no longer exists, delete the lines between those two; \
             morm-admin writes them again"
        ))
    })?;
    json::parse(&out).map_err(|e| err(format!("cargo metadata: {e}")))
}

/// A string-valued key of an object in cargo's JSON.
fn text<'v>(value: &'v Value, key: &str) -> Result<&'v str, MgrError> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| err(format!("cargo metadata: no `{key}`")))
}

/// An array-valued key of an object in cargo's JSON.
fn list<'v>(value: &'v Value, key: &str) -> Result<&'v [Value], MgrError> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| err(format!("cargo metadata: no `{key}`")))
}

/// A package, as `cargo metadata` lists it.
struct Package<'v> {
    id: &'v str,
    name: &'v str,
    version: &'v str,
    dir: PathBuf,
    lib: Option<String>,
    bin: bool,
}

/// What a manifest build needs from `cargo metadata`, and the crate list it
/// writes.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// The workspace's root.
    pub root: PathBuf,
    /// Cargo's target directory for it.
    pub target_dir: PathBuf,
    /// The `morm-mgr` package's directory.
    pub mgr_dir: PathBuf,
    /// Its package id.
    pub mgr_id: String,
    /// The dependencies morm-admin writes in its `Cargo.toml`: package name
    /// and path, relative to `mgr_dir`.
    pub deps: Vec<(String, String)>,
    /// The crates `src/crates.rs` names, by the name code uses.
    pub uses: BTreeSet<String>,
    /// The binary packages built beside it, where a model is an error.
    pub bins: Vec<String>,
}

/// Reads the workspace from `cargo metadata`'s output, as described in the
/// module's step 1, and plans step 2's list.
pub fn plan(meta: &Value) -> Result<Plan, MgrError> {
    let root = PathBuf::from(text(meta, "workspace_root")?);
    let target_dir = PathBuf::from(text(meta, "target_directory")?);
    let members: Vec<&str> = list(meta, "workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut packages = Vec::new();
    for p in list(meta, "packages")? {
        let manifest = PathBuf::from(text(p, "manifest_path")?);
        let mut lib = None;
        let mut bin = false;
        for t in list(p, "targets")? {
            for kind in list(t, "kind")?.iter().filter_map(Value::as_str) {
                match kind {
                    "lib" | "rlib" | "dylib" => lib = Some(text(t, "name")?.replace('-', "_")),
                    "bin" => bin = true,
                    _ => {}
                }
            }
        }
        packages.push(Package {
            id: text(p, "id")?,
            name: text(p, "name")?,
            version: text(p, "version")?,
            dir: manifest.parent().map(Path::to_owned).unwrap_or_default(),
            lib,
            bin,
        });
    }
    let package = |id: &str| packages.iter().find(|p| p.id == id);
    let resolve = meta
        .get("resolve")
        .ok_or_else(|| err("cargo metadata: no `resolve`"))?;
    // Each package's normal dependencies: (the name code uses, package id).
    let mut normal: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
    for node in list(resolve, "nodes")? {
        let mut deps = Vec::new();
        for d in list(node, "deps")? {
            let is_normal = list(d, "dep_kinds")?
                .iter()
                .any(|k| matches!(k.get("kind"), Some(Value::Null)));
            if is_normal {
                deps.push((text(d, "name")?, text(d, "pkg")?));
            }
        }
        normal.push((text(node, "id")?, deps));
    }
    let deps_of = |id: &str| {
        normal
            .iter()
            .find(|(n, _)| *n == id)
            .map_or(&[][..], |(_, d)| d.as_slice())
    };
    let is_morm = |id: &str| package(id).is_some_and(|p| p.name == "morm");

    let mgr = members
        .iter()
        .filter_map(|id| package(id))
        .find(|p| p.name == PACKAGE)
        .ok_or_else(|| {
            err(format!(
                "this workspace ({}) has no {PACKAGE} package, which morm-admin builds to read \
                 your models: run `morm-admin init` to create it",
                root.display()
            ))
        })?;
    let morm = deps_of(mgr.id)
        .iter()
        .map(|(_, id)| *id)
        .find(|id| is_morm(id))
        .ok_or_else(|| {
            err(format!(
                "{PACKAGE} ({}) doesn't depend on morm, so it can't print the manifest: \
                 `morm-admin init` writes its Cargo.toml with that dependency",
                mgr.dir.display()
            ))
        })?;
    let morm_version = package(morm).map_or("?", |p| p.version);

    // A crate built against another morm registers its models in that
    // morm's list, which this morm-mgr never reads.
    for (id, deps) in &normal {
        if let Some((_, other)) = deps.iter().find(|(_, d)| is_morm(d) && *d != morm) {
            let (p, o) = (package(id), package(other));
            return Err(err(format!(
                "{} {} is built against morm {}, but {PACKAGE} against morm {morm_version}: \
                 its models would register in the other morm's list and be left out of the \
                 manifest. Make every crate use one morm version; `cargo tree -i morm@{}` \
                 shows which crates use the other",
                p.map_or(*id, |p| p.name),
                p.map_or("", |p| p.version),
                o.map_or("?", |o| o.version),
                o.map_or("?", |o| o.version),
            )));
        }
    }

    let uses_morm = |id: &str| deps_of(id).iter().any(|(_, d)| *d == morm);
    let manifest_text = std::fs::read_to_string(mgr.dir.join("Cargo.toml"))
        .map_err(|e| err(format!("reading {PACKAGE}'s Cargo.toml: {e}")))?;
    let (written, _) = split_crates(&manifest_text, &mgr.dir)?;
    let written: BTreeSet<&str> = written.lines().filter_map(dep_key).collect();
    // What morm-mgr's Cargo.toml names itself, outside morm-admin's lines.
    let by_hand: BTreeSet<&str> = deps_of(mgr.id)
        .iter()
        .filter_map(|(_, id)| package(id))
        .map(|p| p.name)
        .filter(|n| !written.contains(n))
        .collect();

    let mut deps = Vec::new();
    let mut uses = BTreeSet::new();
    let mut bins = Vec::new();
    for p in members.iter().filter_map(|id| package(id)) {
        if p.id == mgr.id || p.id == morm || !uses_morm(p.id) {
            continue;
        }
        if p.bin {
            bins.push(p.name.to_owned());
        }
        if let (Some(lib), false) = (&p.lib, by_hand.contains(p.name)) {
            deps.push((p.name.to_owned(), relative(&mgr.dir, &p.dir)?));
            uses.insert(lib.clone());
        }
    }
    // Crates morm-mgr names by hand, such as one from outside the
    // workspace, that have models to keep, by the name its code uses.
    for (name, id) in deps_of(mgr.id) {
        if *id != morm && uses_morm(id) && package(id).is_some_and(|p| by_hand.contains(p.name)) {
            uses.insert((*name).to_owned());
        }
    }
    deps.sort();
    bins.sort();
    Ok(Plan {
        root,
        target_dir,
        mgr_dir: mgr.dir.clone(),
        mgr_id: mgr.id.to_owned(),
        deps,
        uses,
        bins,
    })
}

/// The key of a `name = ...` line in a TOML table.
fn dep_key(line: &str) -> Option<&str> {
    let (key, _) = line.split_once('=')?;
    let key = key.trim();
    (!key.is_empty() && !key.starts_with('#')).then_some(key)
}

/// `Cargo.toml`'s text split around morm-admin's lines: (what's between
/// them, (the text up to and including the first, from the second on)).
fn split_crates<'t>(text: &'t str, dir: &Path) -> Result<(&'t str, (&'t str, &'t str)), MgrError> {
    let line_at = |marker: &str| {
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            if line.trim_end() == marker {
                return Some((at, at + line.len()));
            }
            at += line.len();
        }
        None
    };
    match (line_at(CRATES_BEGIN), line_at(CRATES_END)) {
        (Some((_, begin)), Some((end, _))) if begin <= end => {
            Ok((&text[begin..end], (&text[..begin], &text[end..])))
        }
        _ => Err(err(format!(
            "{}: no `{CRATES_BEGIN}` line followed by a `{CRATES_END}` line, where morm-admin \
             writes the workspace's crates with models. `morm-admin init` writes them; add the \
             two lines at the end of its [dependencies]",
            dir.join("Cargo.toml").display()
        ))),
    }
}

/// `to` relative to `from`, with `/` between parts, for a `path =` key.
fn relative(from: &Path, to: &Path) -> Result<String, MgrError> {
    let parts = |p: &Path| -> Vec<OsString> {
        p.components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| c.as_os_str().to_owned())
            .collect()
    };
    let (from, to_parts) = (parts(from), parts(to));
    let same = from
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut out: Vec<String> = vec!["..".into(); from.len() - same];
    for part in &to_parts[same..] {
        out.push(
            part.to_str()
                .ok_or_else(|| err(format!("{}: not UTF-8", to.display())))?
                .to_owned(),
        );
    }
    Ok(if out.is_empty() {
        ".".into()
    } else {
        out.join("/")
    })
}

/// A TOML basic string.
fn toml_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Writes step 2's list into `morm-mgr`'s `Cargo.toml` and `src/crates.rs`,
/// each only when it changes, so a fresh build stays fresh.
pub fn write_crates(plan: &Plan) -> Result<(), MgrError> {
    let path = plan.mgr_dir.join("Cargo.toml");
    let old = std::fs::read_to_string(&path)
        .map_err(|e| err(format!("reading {}: {e}", path.display())))?;
    let (_, (head, tail)) = split_crates(&old, &plan.mgr_dir)?;
    let mut new = head.to_owned();
    if !new.ends_with('\n') {
        new.push('\n');
    }
    for (name, dir) in &plan.deps {
        new.push_str(&format!("{name} = {{ path = {} }}\n", toml_str(dir)));
    }
    new.push_str(tail);
    write_if_changed(&path, &new)?;

    let mut rs = String::from(
        "// Written by morm-admin on every manifest build: each crate with models,\n\
         // named so the linker keeps it with its models. Don't edit it.\n",
    );
    for name in &plan.uses {
        rs.push_str(&format!("use {name} as _;\n"));
    }
    write_if_changed(&plan.mgr_dir.join(CRATES_RS), &rs)
}

fn write_if_changed(path: &Path, text: &str) -> Result<(), MgrError> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::write(path, text).map_err(|e| err(format!("writing {}: {e}", path.display())))
}

/// A stable key for the workspace at `root` (FNV-1a, 64 bits), naming its
/// own manifest build directory.
pub fn workspace_key(root: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in root.as_os_str().as_encoded_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Where `--cfg morm_mgr` goes when neither `RUSTFLAGS` nor
/// `CARGO_ENCODED_RUSTFLAGS` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// `--config build.rustflags`, which cargo joins with the config files'
    /// and `CARGO_BUILD_RUSTFLAGS`, but drops when any target rustflags
    /// apply.
    Build,
    /// `--config target.'cfg(all())'.rustflags`, which cargo joins with the
    /// target rustflags that apply (`target.<triple>`, `target.'cfg(..)'`,
    /// `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`), and uses instead of
    /// `build.rustflags`, so it's right only when those apply.
    Target,
}

impl Form {
    fn dir(self) -> &'static str {
        match self {
            Form::Build => "build-rustflags",
            Form::Target => "target-rustflags",
        }
    }
}

/// Adds `--cfg morm_mgr` to the flags cargo passes rustc, keeping the
/// developer's own: appended to `CARGO_ENCODED_RUSTFLAGS` or `RUSTFLAGS`
/// when one is set, since cargo then reads no config's rustflags; otherwise
/// in `form`.
pub fn add_cfg(cmd: &mut Command, encoded: Option<&OsStr>, plain: Option<&OsStr>, form: Form) {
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
            let key = match form {
                Form::Build => "build.rustflags",
                Form::Target => "target.'cfg(all())'.rustflags",
            };
            cmd.args(["--config", &format!("{key}=[\"--cfg\", \"morm_mgr\"]")]);
        }
    }
}

/// Builds `packages` (the first is `morm-mgr`, by its package id `mgr_id`)
/// in `project`'s workspace with `--cfg morm_mgr` in `form`, in
/// `target_dir`, and returns the path of `morm-mgr`'s binary.
pub fn build(
    project: &Path,
    packages: &[&str],
    mgr_id: &str,
    target_dir: &Path,
    form: Form,
    env: &Env,
) -> Result<PathBuf, MgrError> {
    let mut cmd = env.cargo();
    cmd.args([
        "build",
        "--message-format=json-render-diagnostics",
        "--bins",
    ]);
    for p in packages {
        cmd.arg("-p").arg(p);
    }
    cmd.arg("--target-dir").arg(target_dir).current_dir(project);
    add_cfg(
        &mut cmd,
        env.get("CARGO_ENCODED_RUSTFLAGS").as_deref(),
        env.get("RUSTFLAGS").as_deref(),
        form,
    );
    let out = stdout_of(cmd, &format!("building {PACKAGE} with --cfg morm_mgr"))?;
    let mut exe = None;
    for line in out.lines().filter(|l| l.starts_with('{')) {
        let msg = json::parse(line).map_err(|e| err(format!("cargo build's output: {e}")))?;
        let artifact = msg.get("reason").and_then(Value::as_str) == Some("compiler-artifact");
        let ours = msg.get("package_id").and_then(Value::as_str) == Some(mgr_id)
            && msg
                .get("target")
                .and_then(|t| t.get("name"))
                .and_then(Value::as_str)
                == Some(PACKAGE);
        if let (true, true, Some(path)) = (
            artifact,
            ours,
            msg.get("executable").and_then(Value::as_str),
        ) {
            exe = Some(PathBuf::from(path));
        }
    }
    exe.ok_or_else(|| {
        err(format!(
            "building {PACKAGE}: it has no binary named {PACKAGE}"
        ))
    })
}

/// Why running `morm-mgr` gave no manifest.
#[derive(Debug)]
pub enum RunError {
    /// It was built without `--cfg morm_mgr`.
    NoCfg,
    /// Anything else.
    Other(MgrError),
}

/// Runs a built `morm-mgr` and reads the manifest it prints, refusing one
/// that isn't from the `morm-mgr` package at `mgr_dir`.
pub fn run(exe: &Path, mgr_dir: &Path, env: &Env) -> Result<Manifest, RunError> {
    let out = env
        .command(exe)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| RunError::Other(err(format!("{PACKAGE}: couldn't start it: {e}"))))?;
    if out.status.code() == Some(i32::from(NO_CFG_EXIT)) {
        return Err(RunError::NoCfg);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(RunError::Other(err(format!(
            "{PACKAGE} ({}) failed, {}: {}",
            exe.display(),
            out.status,
            stderr.trim()
        ))));
    }
    let bad = |e: &dyn fmt::Display| {
        RunError::Other(err(format!(
            "{PACKAGE} ({}) printed something that isn't a manifest: {e}. Its main must be \
             `morm::__private::mgr_main(env!(\"CARGO_MANIFEST_DIR\"))`, as `morm-admin init` \
             writes it, and nothing else may print to stdout",
            exe.display()
        )))
    };
    let text = String::from_utf8(out.stdout).map_err(|_| bad(&"its output isn't UTF-8"))?;
    let manifest = Manifest::from_json(text.trim_end()).map_err(|e| bad(&e))?;
    let same = |a: &Path, b: &Path| {
        a == b
            || matches!(
                (std::fs::canonicalize(a), std::fs::canonicalize(b)),
                (Ok(a), Ok(b)) if a == b
            )
    };
    if !same(Path::new(&manifest.mgr_dir), mgr_dir) {
        return Err(RunError::Other(err(format!(
            "{} was built from the {PACKAGE} package in {}, not this workspace's, in {}: its \
             models are another project's, so morm-admin won't use them. Delete {} and run \
             the command again",
            exe.display(),
            manifest.mgr_dir,
            mgr_dir.display(),
            exe.parent().unwrap_or(exe).display(),
        ))));
    }
    Ok(manifest)
}

/// The manifest of `project`'s models, with morm-admin's own environment.
#[cfg_attr(
    test,
    expect(
        dead_code,
        reason = "tests call manifest_with, each with its own environment"
    )
)]
pub fn manifest(project: &Path) -> Result<Manifest, MgrError> {
    manifest_with(project, &Env::default())
}

/// The manifest of `project`'s models, as the module describes, with
/// cargo and `morm-mgr` run in `env`.
pub fn manifest_with(project: &Path, env: &Env) -> Result<Manifest, MgrError> {
    let plan = plan(&metadata(project, env)?)?;
    write_crates(&plan)?;
    let dir = plan
        .target_dir
        .join(PACKAGE)
        .join(workspace_key(&plan.root));
    let mut packages = vec![PACKAGE];
    packages.extend(plan.bins.iter().map(String::as_str));
    let flags_set = env.get("CARGO_ENCODED_RUSTFLAGS").is_some() || env.get("RUSTFLAGS").is_some();
    let forms: &[Form] = if flags_set {
        &[Form::Build]
    } else {
        &[Form::Build, Form::Target]
    };
    for form in forms {
        let exe = build(
            project,
            &packages,
            &plan.mgr_id,
            &dir.join(form.dir()),
            *form,
            env,
        )?;
        match run(&exe, &plan.mgr_dir, env) {
            Ok(manifest) => return Ok(manifest),
            Err(RunError::Other(e)) => return Err(e),
            // Target rustflags apply, so cargo dropped build.rustflags.
            Err(RunError::NoCfg) => {}
        }
    }
    let how = if env.get("CARGO_ENCODED_RUSTFLAGS").is_some() {
        "appended to CARGO_ENCODED_RUSTFLAGS"
    } else if flags_set {
        "appended to RUSTFLAGS"
    } else {
        "through build.rustflags, and then through target.'cfg(all())'.rustflags, each joined \
         with your cargo config's own"
    };
    Err(err(format!(
        "{PACKAGE} was built without `--cfg morm_mgr`, though morm-admin added it ({how}), so \
         no model registered itself and there is no manifest. Something between cargo and rustc \
         dropped the flag, such as a RUSTC_WRAPPER or build.rustc-wrapper that rewrites rustc's \
         flags; `cargo build -p {PACKAGE} -v` in this workspace shows the flags rustc gets"
    )))
}

#[cfg(test)]
#[path = "mgr_tests.rs"]
mod tests;
