//! Getting the models' manifest from `morm-mgr` (R-0045, R-0046).
//!
//! morm-admin never links the user's models. A command that needs them:
//!
//! 1. reads the workspace with `cargo metadata`, and refuses a workspace with
//!    no `morm-mgr` package (naming `morm-admin init`) or a crate built
//!    against another `morm` than `morm-mgr`'s, whose models would register
//!    in that morm's list and be missed;
//! 2. writes `morm-mgr`'s list of crates: every crate the workspace builds
//!    (its members' normal dependencies, path, git or crates.io, followed
//!    through the graph cargo resolves for this host with every member
//!    binary's and example's `required-features` on, but not through a
//!    proc-macro's, which the app never links) whose library depends on
//!    morm, as a dependency in its `Cargo.toml` between the
//!    `# morm-admin: crates` lines, with its own source and the features
//!    cargo resolves for it, and as `use <crate> as _;` in `src/crates.rs`,
//!    with any crate `morm-mgr` names by hand above those lines, so the
//!    linker keeps each one (proof 10). It refuses a source it can't write,
//!    a library that is only a `cdylib` or `staticlib`, a line between the
//!    markers it didn't write, and a crate that depends on morm only on
//!    another platform (found in the graph for every platform), naming
//!    each;
//! 3. builds `morm-mgr`, and every binary crate that depends on morm (where
//!    a model is a compile error, since `morm-mgr` can't link it), with
//!    `--cfg morm_mgr` added to the developer's own rustflags, in a target
//!    directory of the workspace's own, `<target>/morm-mgr/<key>`, so the
//!    app's build never sees the flag and two workspaces sharing a target
//!    directory never share a `morm-mgr`; and, apart from it, the members'
//!    examples and their binaries and examples with `required-features`,
//!    each with those features, so the same error fires there;
//! 4. runs it and reads the JSON manifest it prints, refusing one from any
//!    `morm-mgr` but this workspace's.
//!
//! Commands that don't need the models (`migrate`, `rollback`, `status`,
//! `purge`) never call this, so a production host needs no Rust toolchain.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests set variables"))]
    pub fn set(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.vars.push((key.into(), Some(value.into())));
        self
    }

    /// Removes `key` for the commands.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only the tests remove variables")
    )]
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

/// What a manifest build reads from `cargo metadata`: the workspace's
/// graph as cargo resolves it for this host, and as it resolves it for
/// every platform, each with every member binary's and example's
/// `required-features` on, as cargo builds them.
pub struct Metadata {
    /// The graph for this host (`--filter-platform`).
    host: Value,
    /// The graph for every platform.
    all: Value,
    /// This host's target triple.
    triple: String,
}

/// `cargo metadata` of the workspace at `project`, as [`Metadata`] says.
fn metadata(project: &Path, env: &Env) -> Result<Metadata, MgrError> {
    let triple = host(env)?;
    let base = metadata_run(project, env, Some(&triple), "")?;
    let features = required_features(&base)?.join(",");
    let host = if features.is_empty() {
        base
    } else {
        metadata_run(project, env, Some(&triple), &features)?
    };
    let all = metadata_run(project, env, None, &features)?;
    Ok(Metadata { host, all, triple })
}

/// One `cargo metadata` of the workspace at `project`, resolved for
/// `platform` (every platform when `None`), with `features` on.
fn metadata_run(
    project: &Path,
    env: &Env,
    platform: Option<&str>,
    features: &str,
) -> Result<Value, MgrError> {
    let mut cmd = env.cargo();
    cmd.args(["metadata", "--format-version=1"])
        .current_dir(project);
    if let Some(platform) = platform {
        cmd.args(["--filter-platform", platform]);
    }
    if !features.is_empty() {
        cmd.args(["--features", features]);
    }
    let what = if features.is_empty() {
        "cargo metadata".to_owned()
    } else {
        format!(
            "cargo metadata --features {features} (the required features of the members' \
             binaries and examples)"
        )
    };
    // The first run has no features: a stale line between the markers stops
    // it there. A later run fails on what the features turn on, which the
    // markers' hint wouldn't fix.
    let out = stdout_of(cmd, &what).map_err(|e| {
        if features.is_empty() {
            err(format!(
                "{e}. If cargo names a dependency of {PACKAGE} between its `{CRATES_BEGIN}` \
                 and `{CRATES_END}` lines that no longer exists, delete the lines between \
                 those two; morm-admin writes them again"
            ))
        } else {
            err(format!(
                "{e}. Cargo turns each of these on for every workspace member with a \
                 dependency of that key, not only the binary's or example's package; if \
                 cargo names another member, give the dependency another key in the \
                 binary's or example's package"
            ))
        }
    })?;
    json::parse(&out).map_err(|e| err(format!("cargo metadata: {e}")))
}

/// The host's target triple, from `rustc -vV`: `morm-mgr` is built for it
/// and run on it, so only the dependencies cargo builds for it count.
fn host(env: &Env) -> Result<String, MgrError> {
    let mut cmd = env.command(env.get("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.arg("-vV");
    let out = stdout_of(cmd, "rustc -vV")?;
    out.lines()
        .find_map(|l| l.strip_prefix("host: "))
        .map(str::to_owned)
        .ok_or_else(|| err("rustc -vV: no `host:` line"))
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
    /// Where it comes from: `None` for a path, else cargo's source id.
    source: Option<&'v str>,
    dir: PathBuf,
    /// Its library's name in code, when it has one `morm-mgr` can link.
    lib: Option<String>,
    /// It has a library, but only as a `cdylib` or `staticlib`, which
    /// `morm-mgr` can't link.
    unlinkable_lib: bool,
    /// It has a binary with no `required-features`.
    bin: bool,
    /// It has an example with no `required-features`.
    example: bool,
    /// Its binaries and examples with `required-features`.
    required: Vec<(Kind, &'v str, Vec<&'v str>)>,
    /// Its library is a proc-macro, compiled for the compiler.
    proc_macro: bool,
    /// Its dependencies of every kind and platform, as its `Cargo.toml`
    /// declares them.
    deps: Vec<Dep<'v>>,
}

/// A dependency as a package's `Cargo.toml` declares it.
struct Dep<'v> {
    /// The key it's declared under.
    key: &'v str,
    /// Its package's name.
    name: &'v str,
    /// Its source (a registry or git), when it isn't a path.
    source: Option<&'v str>,
    /// Its path, when it is one.
    path: Option<&'v str>,
    /// Its version requirement.
    req: &'v str,
}

/// A package's node in `cargo metadata`'s resolved graph.
struct Node<'v> {
    id: &'v str,
    /// Its normal dependencies: (the name code uses, package id).
    normal: Vec<(&'v str, &'v str)>,
    /// The platforms its platform-specific normal dependencies are for:
    /// (package id, `cfg(..)` or target triple).
    cfgs: Vec<(&'v str, &'v str)>,
    /// The package ids of its dev-dependencies.
    dev: Vec<&'v str>,
    /// Its features, as cargo resolves them for the workspace.
    features: Vec<&'v str>,
}

/// A binary or an example, as `cargo build` selects one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `--bin`.
    Bin,
    /// `--example`.
    Example,
}

impl Kind {
    fn flag(self) -> &'static str {
        match self {
            Kind::Bin => "--bin",
            Kind::Example => "--example",
        }
    }

    fn noun(self) -> &'static str {
        match self {
            Kind::Bin => "binary",
            Kind::Example => "example",
        }
    }
}

/// A binary or example with `required-features`, which `cargo build`
/// skips without them, built with them where a model in it is an error.
#[derive(Debug, PartialEq, Eq)]
pub struct Required {
    /// Its package.
    pub package: String,
    /// A binary or an example.
    pub kind: Kind,
    /// Its name.
    pub name: String,
    /// Its `required-features`.
    pub features: Vec<String>,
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
    /// The dependency lines morm-admin writes between the markers in its
    /// `Cargo.toml`, sorted.
    pub lines: Vec<String>,
    /// The crates `src/crates.rs` names, by the name code uses.
    pub uses: BTreeSet<String>,
    /// The binary packages built beside it, where a model is an error.
    pub bins: Vec<String>,
    /// The packages whose examples are built, where a model is an error.
    pub examples: Vec<String>,
    /// The binaries and examples with `required-features`, each built with
    /// them.
    pub required: Vec<Required>,
}

/// crates.io's source id in `cargo metadata`.
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The start of the line in `src/crates.rs` recording what morm-admin last
/// wrote between the markers, so a line written there by hand is told
/// apart from one of its own.
const LINES_RECORD: &str = "// morm-admin wrote the Cargo.toml lines with hash ";

/// Reads the workspace from `cargo metadata`'s output, as described in the
/// module's step 1, and plans step 2's list and step 3's builds.
pub fn plan(meta: &Metadata) -> Result<Plan, MgrError> {
    let root = PathBuf::from(text(&meta.host, "workspace_root")?);
    let target_dir = PathBuf::from(text(&meta.host, "target_directory")?);
    let members = members(&meta.host)?;
    let host = Graph::of(&meta.host)?;
    let all = Graph::of(&meta.all)?;
    let package = |id: &str| host.package(id);
    let node = |id: &str| host.node(id);
    let deps_of = |id: &str| host.deps_of(id);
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
    for g in [&host, &all] {
        let is_morm = |id: &str| g.package(id).is_some_and(|p| p.name == "morm");
        for n in &g.nodes {
            if let Some((_, other)) = n.normal.iter().find(|(_, d)| is_morm(d) && *d != morm) {
                let (p, o) = (g.package(n.id), g.package(other));
                return Err(err(format!(
                    "{} {} is built against morm {}, but {PACKAGE} against morm \
                     {morm_version}: its models would register in the other morm's list and \
                     be left out of the manifest. Make every crate use one morm version; \
                     `cargo tree -i morm@{}` shows which crates use the other",
                    p.map_or(n.id, |p| p.name),
                    p.map_or("", |p| p.version),
                    o.map_or("?", |o| o.version),
                    o.map_or("?", |o| o.version),
                )));
            }
        }
    }

    let uses_morm = |id: &str| deps_of(id).iter().any(|(_, d)| *d == morm);
    let toml_path = mgr.dir.join("Cargo.toml");
    let manifest_text = std::fs::read_to_string(&toml_path)
        .map_err(|e| err(format!("reading {PACKAGE}'s Cargo.toml: {e}")))?;
    let (between, _) = split_crates(&manifest_text, &mgr.dir)?;
    let written: BTreeSet<&str> = between.lines().filter_map(dep_key).collect();
    // What morm-mgr's Cargo.toml names itself, outside morm-admin's lines:
    // (the name its code uses, package id).
    let from_written = |name: &str, id: &str| {
        written.iter().any(|k| {
            k.replace('-', "_") == name
                || package(id).is_some_and(|p| p.name == *k && p.lib.as_deref() == Some(name))
        })
    };
    let by_hand: Vec<(&str, &str)> = deps_of(mgr.id)
        .iter()
        .filter(|(name, id)| *id != morm && !from_written(name, id))
        .copied()
        .collect();

    // Every crate the workspace builds, through normal dependencies: from
    // each member but morm-mgr, and each crate morm-mgr names by hand.
    let roots: Vec<&str> = members
        .iter()
        .copied()
        .filter(|id| *id != mgr.id)
        .chain(by_hand.iter().map(|(_, id)| *id))
        .collect();
    let reached = host.walk(&roots, mgr.id, None);

    // A crate that depends on morm on another platform only, or that this
    // host's graph doesn't reach, is refused: its models would be left out.
    for (id, via) in all.walk(&roots, mgr.id, Some(&host)) {
        let uses_anywhere = all.deps_of(id).iter().any(|(_, d)| *d == morm);
        if id == morm || !uses_anywhere || (reached.contains_key(id) && uses_morm(id)) {
            continue;
        }
        let (from, to) = match via {
            Some(edge) if !reached.contains_key(id) => edge,
            _ => (id, morm),
        };
        return Err(platform_only(&all, id, from, to, &meta.triple));
    }

    let mut listed: Vec<&Package<'_>> = Vec::new();
    let mut uses = BTreeSet::new();
    for id in reached.keys() {
        let Some(p) = package(id) else { continue };
        if p.id == morm || !uses_morm(p.id) {
            continue;
        }
        if p.unlinkable_lib {
            return Err(err(format!(
                "{} {} ({}) depends on morm, but its library is only a cdylib or staticlib, \
                 which {PACKAGE} can't link, so its models would be left out of the manifest: \
                 add \"rlib\" to its [lib] crate-type",
                p.name,
                p.version,
                p.dir.display()
            )));
        }
        if let Some((name, _)) = by_hand.iter().find(|(_, d)| d == id) {
            uses.insert((*name).to_owned());
        } else if p.lib.is_some() {
            listed.push(p);
        }
    }
    listed.sort_by(|a, b| (a.name, a.version, a.source).cmp(&(b.name, b.version, b.source)));
    let mut lines = Vec::new();
    for (i, p) in listed.iter().enumerate() {
        let twice = listed.iter().filter(|q| q.name == p.name).count() > 1;
        let key = if twice {
            format!("{}-{}", p.name, i + 1)
        } else {
            p.name.to_owned()
        };
        let features = node(p.id).map_or(&[][..], |n| n.features.as_slice());
        lines.push(dep_line(&key, p, &mgr.dir, features)?);
        uses.insert(if twice {
            key.replace('-', "_")
        } else {
            p.lib.clone().unwrap_or_default()
        });
    }
    lines.sort();
    check_between(between, &lines, &mgr.dir)?;

    // The members' binaries and examples, built with the flag, where a
    // model or query in one is an error.
    let mut bins = Vec::new();
    let mut examples = Vec::new();
    let mut required = Vec::new();
    for p in members.iter().filter_map(|id| package(id)) {
        if p.id == mgr.id || p.id == morm {
            continue;
        }
        let normal = uses_morm(p.id);
        let dev = normal || node(p.id).is_some_and(|n| n.dev.contains(&morm));
        if normal && p.bin {
            bins.push(p.name.to_owned());
        }
        if dev && p.example {
            examples.push(p.name.to_owned());
        }
        for (kind, name, features) in &p.required {
            if normal || (dev && *kind == Kind::Example) {
                required.push(Required {
                    package: p.name.to_owned(),
                    kind: *kind,
                    name: (*name).to_owned(),
                    features: features.iter().map(|f| (*f).to_owned()).collect(),
                });
            }
        }
    }
    bins.sort();
    examples.sort();
    required.sort_by(|a, b| (&a.package, &a.name).cmp(&(&b.package, &b.name)));
    Ok(Plan {
        root,
        target_dir,
        mgr_dir: mgr.dir.clone(),
        mgr_id: mgr.id.to_owned(),
        lines,
        uses,
        bins,
        examples,
        required,
    })
}

/// The workspace's members' package ids.
fn members(meta: &Value) -> Result<Vec<&str>, MgrError> {
    Ok(list(meta, "workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect())
}

/// One of `cargo metadata`'s resolved graphs.
struct Graph<'v> {
    packages: Vec<Package<'v>>,
    nodes: Vec<Node<'v>>,
}

impl<'v> Graph<'v> {
    fn of(meta: &'v Value) -> Result<Self, MgrError> {
        let mut packages = Vec::new();
        for p in list(meta, "packages")? {
            packages.push(package_of(p)?);
        }
        let resolve = meta
            .get("resolve")
            .ok_or_else(|| err("cargo metadata: no `resolve`"))?;
        let mut nodes = Vec::new();
        for node in list(resolve, "nodes")? {
            let mut normal = Vec::new();
            let mut cfgs = Vec::new();
            let mut dev = Vec::new();
            for d in list(node, "deps")? {
                for k in list(d, "dep_kinds")? {
                    match k.get("kind") {
                        Some(Value::Null) => {
                            normal.push((text(d, "name")?, text(d, "pkg")?));
                            if let Some(target) = k.get("target").and_then(Value::as_str) {
                                cfgs.push((text(d, "pkg")?, target));
                            }
                        }
                        Some(k) if k.as_str() == Some("dev") => dev.push(text(d, "pkg")?),
                        _ => {}
                    }
                }
            }
            normal.dedup();
            let features = list(node, "features")?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            nodes.push(Node {
                id: text(node, "id")?,
                normal,
                cfgs,
                dev,
                features,
            });
        }
        Ok(Graph { packages, nodes })
    }

    fn package(&self, id: &str) -> Option<&Package<'v>> {
        self.packages.iter().find(|p| p.id == id)
    }

    fn node(&self, id: &str) -> Option<&Node<'v>> {
        self.nodes.iter().find(|n| n.id == id)
    }

    fn deps_of(&self, id: &str) -> &[(&'v str, &'v str)] {
        self.node(id).map_or(&[][..], |n| n.normal.as_slice())
    }

    /// Every crate reached from `roots` through normal dependencies, but
    /// `skip`, and not through a proc-macro's own dependencies, which are
    /// compiled for the compiler, not the app. With `host`, each comes with
    /// the first dependency on its way there that `host`'s graph lacks:
    /// (from, to).
    fn walk(
        &self,
        roots: &[&'v str],
        skip: &str,
        host: Option<&Graph<'_>>,
    ) -> BTreeMap<&'v str, Option<(&'v str, &'v str)>> {
        let mut reached = BTreeMap::new();
        let mut queue: VecDeque<(&'v str, Option<(&'v str, &'v str)>)> =
            roots.iter().map(|id| (*id, None)).collect();
        while let Some((id, via)) = queue.pop_front() {
            if id == skip || reached.contains_key(id) {
                continue;
            }
            reached.insert(id, via);
            if self.package(id).is_some_and(|p| p.proc_macro) {
                continue;
            }
            for (_, d) in self.deps_of(id) {
                let in_host = host.is_none_or(|h| h.deps_of(id).iter().any(|(_, hd)| hd == d));
                queue.push_back((*d, via.or((!in_host).then_some((id, *d)))));
            }
        }
        reached
    }
}

/// The error for crate `id`, which depends on morm on another platform
/// only, or which this host's graph reaches only through `from`'s
/// dependency on `to`, for another platform: its models would be left out.
fn platform_only(all: &Graph<'_>, id: &str, from: &str, to: &str, triple: &str) -> MgrError {
    let name = |id: &str| {
        all.package(id)
            .map_or_else(|| id.to_owned(), |p| p.name.to_owned())
    };
    let mut cfgs: Vec<&str> = all
        .node(from)
        .map(|n| {
            n.cfgs
                .iter()
                .filter(|(d, _)| *d == to)
                .map(|(_, c)| *c)
                .collect()
        })
        .unwrap_or_default();
    cfgs.sort_unstable();
    cfgs.dedup();
    let table = if cfgs.is_empty() {
        "another platform's dependencies".to_owned()
    } else {
        cfgs.iter()
            .map(|c| format!("`[target.'{c}'.dependencies]`"))
            .collect::<Vec<_>>()
            .join(" or ")
    };
    let how = if from == id {
        format!("depends on morm only under {table}")
    } else {
        format!(
            "depends on morm, but this workspace reaches it only through {}'s dependency on {} \
             under {table}",
            name(from),
            name(to)
        )
    };
    let p = all.package(id);
    err(format!(
        "{} {} ({}) {how}, which cargo doesn't build for this host ({triple}), so {PACKAGE} \
         can't link it and its models would be left out of the manifest: migrations would \
         plan as if their tables weren't declared, and a later one would drop them. Make that \
         dependency unconditional, or move the models into a crate every platform builds",
        name(id),
        p.map_or("?", |p| p.version),
        p.map_or_else(|| "?".into(), |p| p.dir.display().to_string()),
    ))
}

/// Every member binary's and example's `required-features`, as one
/// `cargo metadata --features` list: a feature of its own package as
/// `<package>/<feature>`, a dependency's as written, which cargo applies
/// to every member with a dependency of that key. So two refusals, before
/// cargo runs: a dependency keyed like another member but not that member,
/// since cargo would take the feature for that member's; and a dependency
/// whose key another member uses for a different crate, since cargo would
/// turn the feature on there too, stopping with a resolver error or adding
/// a crate the app never builds. A dependency counts as the same crate when
/// it's the same package from the same path, or from the same source
/// whatever its version requirement and whether either side is optional
/// (requirements cargo can't unify are left to cargo's resolver error), or
/// when the featureless run resolves both to one package.
fn required_features(meta: &Value) -> Result<Vec<String>, MgrError> {
    let g = Graph::of(meta)?;
    let members: Vec<&Package<'_>> = members(meta)?
        .iter()
        .filter_map(|id| g.package(id))
        .collect();
    let mut out = BTreeSet::new();
    for p in members.iter().filter(|p| p.name != PACKAGE) {
        for (kind, target, features) in &p.required {
            for f in features {
                let Some((dep, _)) = f.split_once('/') else {
                    out.insert(format!("{}/{f}", p.name));
                    continue;
                };
                let dep = dep.trim_end_matches('?');
                let other = members.iter().any(|m| m.name == dep)
                    && p.deps.iter().any(|d| d.key == dep && d.name != dep);
                if other {
                    return Err(err(format!(
                        "{}'s {} {target} requires `{f}`, a feature of its dependency `{dep}`, \
                         but a workspace member is also named {dep}, so cargo would turn on \
                         that member's feature instead, and morm-admin would miss the models \
                         the feature brings: give the dependency another key in {}",
                        p.name,
                        kind.noun(),
                        p.dir.join("Cargo.toml").display()
                    )));
                }
                let own: Vec<&Dep<'_>> = p.deps.iter().filter(|d| d.key == dep).collect();
                for m in members.iter().filter(|m| m.id != p.id) {
                    let Some(theirs) = m.deps.iter().find(|t| {
                        t.key == dep
                            && !own.iter().any(|o| {
                                same_decl(o, t)
                                    || resolved(meta, p.id, dep)
                                        .is_some_and(|id| resolved(meta, m.id, dep) == Some(id))
                            })
                    }) else {
                        continue;
                    };
                    return Err(err(format!(
                        "{}'s {} {target} requires `{f}`, a feature of its dependency `{dep}` \
                         ({}), but {} also has a dependency `{dep}`, on {}, and cargo turns \
                         `{f}` on for every member's dependency of that key: the manifest \
                         build would stop on cargo's resolver error, or build a crate the app \
                         doesn't. Give the dependency another key in {}",
                        p.name,
                        kind.noun(),
                        own.first().map_or_else(|| "?".to_owned(), |o| describe(o)),
                        m.name,
                        describe(theirs),
                        p.dir.join("Cargo.toml").display()
                    )));
                }
                out.insert((*f).to_owned());
            }
        }
    }
    Ok(out.into_iter().collect())
}

/// The package id cargo resolves member `id`'s dependency `key` to, of any
/// kind, when the graph has it (an optional dependency that's off doesn't).
fn resolved<'v>(meta: &'v Value, id: &str, key: &str) -> Option<&'v str> {
    let code = key.replace('-', "_");
    list(meta.get("resolve")?, "nodes")
        .ok()?
        .iter()
        .find(|n| n.get("id").and_then(Value::as_str) == Some(id))
        .and_then(|n| list(n, "deps").ok())?
        .iter()
        .find(|d| d.get("name").and_then(Value::as_str) == Some(code.as_str()))
        .and_then(|d| d.get("pkg").and_then(Value::as_str))
}

/// Two dependencies declared on the same crate: the same package from the
/// same path, or from the same registry or git source, whatever their
/// version requirements: cargo unifies those to one version or stops with
/// its own resolver error.
fn same_decl(a: &Dep<'_>, b: &Dep<'_>) -> bool {
    a.name == b.name
        && match (a.path, b.path) {
            (Some(x), Some(y)) => x == y,
            (None, None) => a.source == b.source,
            _ => false,
        }
}

/// A dependency's crate, for a message: its package and where it comes from.
fn describe(d: &Dep<'_>) -> String {
    match (d.path, d.source) {
        (Some(path), _) => format!("{} at {path}", d.name),
        (None, Some(source)) => format!("{} {} from {source}", d.name, d.req),
        (None, None) => format!("{} {}", d.name, d.req),
    }
}

/// One package of `cargo metadata`'s `packages`.
fn package_of(p: &Value) -> Result<Package<'_>, MgrError> {
    let manifest = PathBuf::from(text(p, "manifest_path")?);
    let mut lib = None;
    let mut unlinkable_lib = false;
    let mut bin = false;
    let mut example = false;
    let mut required = Vec::new();
    for t in list(p, "targets")? {
        let kinds: Vec<&str> = list(t, "kind")?.iter().filter_map(Value::as_str).collect();
        let needs: Vec<&str> = t
            .get("required-features")
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let name = text(t, "name")?;
        if kinds.iter().any(|k| matches!(*k, "lib" | "rlib" | "dylib")) {
            lib = Some(name.replace('-', "_"));
        } else if kinds.iter().any(|k| matches!(*k, "cdylib" | "staticlib")) {
            unlinkable_lib = true;
        }
        for (k, kind) in [("bin", Kind::Bin), ("example", Kind::Example)] {
            if !kinds.contains(&k) {
                continue;
            }
            match (needs.is_empty(), kind) {
                (true, Kind::Bin) => bin = true,
                (true, Kind::Example) => example = true,
                (false, _) => required.push((kind, name, needs.clone())),
            }
        }
    }
    let unlinkable_lib = unlinkable_lib && lib.is_none();
    let proc_macro = list(p, "targets")?.iter().any(|t| {
        t.get("kind")
            .and_then(Value::as_array)
            .is_some_and(|k| k.iter().any(|k| k.as_str() == Some("proc-macro")))
    });
    let mut deps = Vec::new();
    for d in list(p, "dependencies")? {
        let name = text(d, "name")?;
        deps.push(Dep {
            key: d.get("rename").and_then(Value::as_str).unwrap_or(name),
            name,
            source: d.get("source").and_then(Value::as_str),
            path: d.get("path").and_then(Value::as_str),
            req: d.get("req").and_then(Value::as_str).unwrap_or(""),
        });
    }
    Ok(Package {
        id: text(p, "id")?,
        name: text(p, "name")?,
        version: text(p, "version")?,
        source: p.get("source").and_then(Value::as_str),
        dir: manifest.parent().map(Path::to_owned).unwrap_or_default(),
        lib,
        unlinkable_lib,
        bin,
        example,
        required,
        proc_macro,
        deps,
    })
}

/// The line morm-admin writes in `morm-mgr`'s `Cargo.toml` for `p`, under
/// `key`: its own source, so cargo resolves the same crate, and its
/// resolved features. A source it can't write is refused, naming the crate.
fn dep_line(
    key: &str,
    p: &Package<'_>,
    mgr_dir: &Path,
    features: &[&str],
) -> Result<String, MgrError> {
    let mut parts = Vec::new();
    if key != p.name {
        parts.push(format!("package = {}", toml_str(p.name)));
    }
    match p.source {
        None => parts.push(format!("path = {}", toml_str(&relative(mgr_dir, &p.dir)?))),
        Some(CRATES_IO) => parts.push(format!(
            "version = {}",
            toml_str(&format!("={}", p.version))
        )),
        Some(s) if git_source(s).is_some() => parts.extend(git_source(s).unwrap_or_default()),
        Some(s) => {
            return Err(err(format!(
                "{} {} comes from {s}, which morm-admin can't write as a dependency of \
                 {PACKAGE} for you: add it to {}, above the `{CRATES_BEGIN}` line, as the \
                 crates that use it name it; morm-admin then names it in {CRATES_RS} itself",
                p.name,
                p.version,
                mgr_dir.join("Cargo.toml").display()
            )));
        }
    }
    parts.push("default-features = false".into());
    if !features.is_empty() {
        let list: Vec<String> = features.iter().map(|f| toml_str(f)).collect();
        parts.push(format!("features = [{}]", list.join(", ")));
    }
    Ok(format!("{key} = {{ {} }}", parts.join(", ")))
}

/// The keys of a git source id, `git+<url>[?branch=|tag=|rev=<name>]#<commit>`,
/// with the same reference, so cargo takes it for the same source; the lock
/// file pins the commit. `None` for any other source, or a reference of
/// another kind.
fn git_source(source: &str) -> Option<Vec<String>> {
    let rest = source.strip_prefix("git+")?;
    let rest = rest.split_once('#').map_or(rest, |(r, _)| r);
    let (url, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut keys = vec![format!("git = {}", toml_str(url))];
    if !query.is_empty() {
        let (kind, name) = query.split_once('=')?;
        if !matches!(kind, "branch" | "tag" | "rev") || name.contains('&') {
            return None;
        }
        keys.push(format!("{kind} = {}", toml_str(&percent_decode(name))));
    }
    Some(keys)
}

/// `s` with `%XX` escapes decoded, as cargo writes a git reference.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Refuses any line between the markers that morm-admin wouldn't write
/// itself, since rewriting them would lose it with its crate's models. The
/// lines it wrote last time, recorded by hash in `src/crates.rs`, are its
/// own, even those for a crate the workspace no longer uses.
fn check_between(between: &str, lines: &[String], mgr_dir: &Path) -> Result<(), MgrError> {
    let rs = std::fs::read_to_string(mgr_dir.join(CRATES_RS)).unwrap_or_default();
    let recorded = rs.lines().find_map(|l| l.strip_prefix(LINES_RECORD));
    if recorded == Some(&*fnv(between.as_bytes())) {
        return Ok(());
    }
    let foreign: Vec<&str> = between
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty() && !lines.iter().any(|w| w == l))
        .collect();
    if foreign.is_empty() {
        return Ok(());
    }
    Err(err(format!(
        "{}: morm-admin rewrites the lines between `{CRATES_BEGIN}` and `{CRATES_END}` on \
         every manifest build, and wouldn't write {}, so it would be lost with any models it \
         brings: move {} above the `{CRATES_BEGIN}` line, where morm-admin keeps it and names \
         its crate in {CRATES_RS} itself, or delete it",
        mgr_dir.join("Cargo.toml").display(),
        foreign
            .iter()
            .map(|l| format!("`{l}`"))
            .collect::<Vec<_>>()
            .join(", "),
        if foreign.len() == 1 { "it" } else { "each" }
    )))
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

/// A TOML basic string, with control characters escaped.
fn toml_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push('\t'),
            c if c.is_ascii_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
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
    let mut lines = String::new();
    for line in &plan.lines {
        lines.push_str(line);
        lines.push('\n');
    }
    let mut new = head.to_owned();
    if !new.ends_with('\n') {
        new.push('\n');
    }
    new.push_str(&lines);
    new.push_str(tail);
    write_if_changed(&path, &new)?;

    let mut rs = format!(
        "// Written by morm-admin on every manifest build: each crate with models,\n\
         // named so the linker keeps it with its models. Don't edit it.\n\
         {LINES_RECORD}{}\n",
        fnv(lines.as_bytes())
    );
    for name in &plan.uses {
        rs.push_str(&format!("use {name} as _;\n"));
    }
    write_if_changed(&plan.mgr_dir.join(CRATES_RS), &rs)
}

/// Writes `text` to `path` unless it's there already, through a temporary
/// file renamed over it, so nothing reading it at the same time sees it
/// half written.
fn write_if_changed(path: &Path, text: &str) -> Result<(), MgrError> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.morm-admin-{}", std::process::id()));
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            err(format!("writing {}: {e}", path.display()))
        })
}

/// FNV-1a, 64 bits, as 16 hex digits: stable across Rust versions.
fn fnv(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// A stable key for the workspace at `root` (FNV-1a, 64 bits), naming its
/// own manifest build directory.
pub fn workspace_key(root: &Path) -> String {
    fnv(root.as_os_str().as_encoded_bytes())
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

/// `cargo build` in `project`'s workspace with `args`, `--cfg morm_mgr` in
/// `form` and `target_dir`, returning its stdout, or an error naming `what`.
fn cargo_build(
    project: &Path,
    args: &[&str],
    target_dir: &Path,
    form: Form,
    env: &Env,
    what: &str,
) -> Result<String, MgrError> {
    let mut cmd = env.cargo();
    cmd.arg("build").args(args);
    cmd.arg("--target-dir").arg(target_dir).current_dir(project);
    add_cfg(
        &mut cmd,
        env.get("CARGO_ENCODED_RUSTFLAGS").as_deref(),
        env.get("RUSTFLAGS").as_deref(),
        form,
    );
    stdout_of(cmd, what)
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
    let mut args = vec!["--message-format=json-render-diagnostics", "--bins"];
    for p in packages {
        args.extend(["-p", p]);
    }
    let out = cargo_build(
        project,
        &args,
        target_dir,
        form,
        env,
        &format!("building {PACKAGE} with --cfg morm_mgr"),
    )?;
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

/// Builds, with the flag in `form`, the members' examples, and their
/// binaries and examples with `required-features`, each with those
/// features, which `build` doesn't: a model or `sql!` query in one is a
/// compile error there. They build apart from `morm-mgr`, so the features
/// they need, and their dev-dependencies', never reach its build.
pub fn check_targets(
    project: &Path,
    plan: &Plan,
    target_dir: &Path,
    form: Form,
    env: &Env,
) -> Result<(), MgrError> {
    if !plan.examples.is_empty() {
        let mut args = vec!["--examples"];
        for p in &plan.examples {
            args.extend(["-p", p]);
        }
        cargo_build(
            project,
            &args,
            target_dir,
            form,
            env,
            &format!(
                "building the examples of {} with --cfg morm_mgr, where a model or `sql!` \
                 query in one is an error",
                plan.examples.join(", ")
            ),
        )?;
    }
    for r in &plan.required {
        let features = r.features.join(",");
        cargo_build(
            project,
            &[
                "-p",
                &r.package,
                r.kind.flag(),
                &r.name,
                "--features",
                &features,
            ],
            target_dir,
            form,
            env,
            &format!(
                "building {}'s {} {} with its required features ({features}) and --cfg \
                 morm_mgr, where a model or `sql!` query in it is an error",
                r.package,
                r.kind.noun(),
                r.name
            ),
        )?;
    }
    Ok(())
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

/// The root folder of the Cargo workspace `project` is in, with
/// morm-admin's own environment: the folder of the `Cargo.toml` `cargo
/// locate-project --workspace` names, the same from any member's folder
/// and the `workspace_root` [`manifest`] builds in.
pub fn workspace_root(project: &Path) -> Result<PathBuf, MgrError> {
    let mut cmd = Env::default().cargo();
    cmd.args(["locate-project", "--workspace", "--message-format", "plain"])
        .current_dir(project);
    let out = stdout_of(cmd, "cargo locate-project --workspace")?;
    let manifest = PathBuf::from(out.trim_end_matches(['\n', '\r']));
    manifest.parent().map(Path::to_path_buf).ok_or_else(|| {
        err(format!(
            "cargo locate-project --workspace named {}, which has no folder",
            manifest.display()
        ))
    })
}

/// The manifest of `project`'s models, with morm-admin's own environment.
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
            Ok(manifest) => {
                // The flag reaches a build in this form, so it reaches
                // these too.
                check_targets(project, &plan, &dir.join(form.dir()), *form, env)?;
                return Ok(manifest);
            }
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
