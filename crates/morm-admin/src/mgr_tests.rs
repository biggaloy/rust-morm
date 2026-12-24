//! Step 28's end-to-end checks. Most run on copies of the fixture in
//! `tests/mgr/`, a project of its own: models in three crates, one of which
//! nothing references (`morm-mgr-audit`), an app that uses two of them, and
//! a minimal `morm-mgr`. Each copy gets the repository's `Cargo.lock`, so
//! nothing is fetched, and a cargo config pointing every copy at one shared
//! target directory, as `CARGO_TARGET_DIR` or `build.target-dir` would. The
//! checks of cargo's rustflags, of a missing `morm-mgr` and of a second
//! morm run on small workspaces written here.

use std::path::{Path, PathBuf};
use std::process::Command;

use morm_core::ConstraintKind;
use morm_core::ParamKind;
use morm_core::manifest::{Manifest, Model};

use super::*;

/// The repository.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_owned()
}

/// Where these tests keep their projects and builds.
fn scratch() -> PathBuf {
    repo().join("target").join("mgr-tests")
}

/// The target directory every fixture copy shares.
fn shared_target() -> PathBuf {
    scratch().join("target")
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == "target" || name == "Cargo.lock" {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to.join(&name));
        } else {
            std::fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}

/// A fresh project at `<scratch>/<name>`, emptied first.
fn project(name: &str) -> PathBuf {
    let dir = scratch().join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A fresh copy of the fixture, named `name`, building in the shared target
/// directory.
fn fixture(name: &str) -> PathBuf {
    let dir = project(name);
    copy_dir(&repo().join("tests").join("mgr"), &dir);
    let morm = repo().join("crates").join("morm");
    let toml = read(&dir.join("Cargo.toml")).replace(
        "path = \"../../crates/morm\"",
        &format!("path = {}", toml_str(morm.to_str().unwrap())),
    );
    write(&dir.join("Cargo.toml"), &toml);
    std::fs::copy(repo().join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();
    write(
        &dir.join(".cargo").join("config.toml"),
        &format!(
            "[build]\ntarget-dir = {}\n",
            toml_str(shared_target().to_str().unwrap())
        ),
    );
    dir
}

/// The host's target triple.
fn host() -> String {
    let out = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .arg("-vV")
        .output()
        .unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .unwrap()
        .to_owned()
}

/// `CARGO_TARGET_<TRIPLE>_RUSTFLAGS` for the host.
fn host_rustflags_var() -> String {
    format!(
        "CARGO_TARGET_{}_RUSTFLAGS",
        host().to_uppercase().replace(['-', '.'], "_")
    )
}

/// The environment with none of the developer's rustflags, target
/// directory or rustc wrapper, so each test sets exactly what it checks.
fn clean_env() -> Env {
    let mut env = Env::default();
    for key in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_BUILD_RUSTFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_TARGET",
        "RUSTC_WRAPPER",
        "CARGO_BUILD_RUSTC_WRAPPER",
    ] {
        env = env.remove(key);
    }
    env.remove(host_rustflags_var())
}

fn same_dir(a: &str, b: &Path) -> bool {
    std::fs::canonicalize(a).unwrap() == std::fs::canonicalize(b).unwrap()
}

fn model<'m>(m: &'m Manifest, table: &str) -> &'m Model {
    m.models
        .iter()
        .find(|x| x.table == table)
        .unwrap_or_else(|| panic!("no model for {table} in {m:#?}"))
}

fn tables(m: &Manifest) -> Vec<&str> {
    m.models.iter().map(|x| x.table.as_str()).collect()
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

/// Where morm-admin builds `project`'s morm-mgr with `form`.
fn build_dir(project: &Path, form: Form) -> PathBuf {
    let plan = plan(&metadata(project, &clean_env()).unwrap()).unwrap();
    assert_eq!(plan.target_dir, shared_target());
    shared_target()
        .join(PACKAGE)
        .join(workspace_key(&plan.root))
        .join(form.dir())
}

// covers: R-0045, R-0046
#[test]
fn morm_admin_builds_morm_mgr_and_reads_every_crates_models() {
    let dir = fixture("main");
    let m = manifest_with(&dir, &clean_env()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.format, morm_core::manifest::FORMAT);
    assert!(same_dir(&m.mgr_dir, &dir.join(PACKAGE)), "{}", m.mgr_dir);
    // Every model of all three crates, sorted, the crate nothing references
    // included (its two models), and none twice.
    let tables: Vec<_> = m
        .models
        .iter()
        .map(|x| (x.schema.as_deref(), x.table.as_str(), x.rust_name.as_str()))
        .collect();
    assert_eq!(
        tables,
        [
            (None, "customer", "Customer"),
            (Some("audit"), "audit_entry", "Entry"),
            (Some("audit"), "login", "Login"),
            (Some("billing"), "invoice", "Invoice"),
            (Some("shop"), "order", "Order"),
        ]
    );
    assert_eq!(m.extensions, ["citext"]);

    // A model's metadata comes through whole: base columns first, types,
    // nullability, defaults, flags, `was` hints, comments and constraints.
    let customer = model(&m, "customer");
    let names: Vec<_> = customer.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["id", "created_at", "updated_at", "name", "email"]);
    let col = |n: &str| customer.columns.iter().find(|c| c.name == n).unwrap();
    assert!(col("id").identity && !col("id").nullable);
    assert_eq!(col("created_at").default.as_deref(), Some("now()"));
    assert_eq!(col("name").sql_type, "text");
    assert_eq!(
        col("name").comment.as_deref(),
        Some("Their name. MGRMARK-shop-name")
    );
    assert!(col("email").nullable);
    assert_eq!(col("email").was, ["mgrmark_mail"]);
    assert!(col("email").labels.is_empty());
    assert_eq!(customer.primary_key, ["id"]);
    assert_eq!(customer.was, ["mgrmark_clients"]);
    assert_eq!(
        customer.comment.as_deref(),
        Some("Customers. MGRMARK-shop-customer")
    );
    assert_eq!(customer.extensions, ["citext"]);
    assert!(
        customer
            .constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::Unique && c.name == "__UNQ_customer_name__"),
        "{:#?}",
        customer.constraints
    );
    let order = model(&m, "order");
    assert!(
        order
            .constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::ForeignKey && c.definition.contains("\"customer\"")),
        "{:#?}",
        order.constraints
    );
    assert_eq!(
        order
            .columns
            .iter()
            .find(|c| c.name == "total")
            .unwrap()
            .default
            .as_deref(),
        Some("0")
    );
    let invoice = model(&m, "invoice");
    assert_eq!(invoice.columns[0].sql_type, "uuid");
    assert_eq!(invoice.storage.as_deref(), Some("fillfactor=80"));
    assert!(
        invoice
            .constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::Check && c.definition.contains("amount_cents >= 0"))
    );
    assert!(invoice.indexes.iter().any(|i| i.key.contains("\"due\"")));
    let entry = model(&m, "audit_entry");
    assert_eq!(entry.primary_key, ["seq"]);
    assert_eq!(model(&m, "login").columns[0].name, "who");

    // The query the fixture registers through the macro's `query` arm, as
    // step 45's `sql!` will, with each parameter's number, kind, cast,
    // model, column and source.
    assert_eq!(m.queries.len(), 1);
    let q = &m.queries[0];
    assert!(q.text.ends_with("-- MGRMARK-shop-query"));
    assert_eq!(
        (q.file.as_str(), q.line, q.column),
        ("tests/mgr/shop/src/lib.rs", 33, 5)
    );
    assert_eq!(q.params.len(), 2);
    assert_eq!(q.params[0].kind, ParamKind::Field);
    assert_eq!(q.params[0].model.as_deref(), Some("Order"));
    assert_eq!(q.params[0].column.as_deref(), Some("customer_id"));
    assert_eq!(q.params[0].source, "${id: Order::F.customer_id}");
    assert_eq!(
        (
            q.params[1].number,
            q.params[1].kind,
            q.params[1].cast.as_str()
        ),
        (2, ParamKind::Free, "int4")
    );
    assert_eq!(q.params[1].model, None);

    // morm-admin wrote the crate list as the fixture has it: the three
    // crates with libraries, not the app, which is a binary.
    let mgr = dir.join(PACKAGE);
    assert_eq!(
        read(&mgr.join("Cargo.toml")),
        read(&repo().join("tests/mgr/morm-mgr/Cargo.toml"))
    );
    assert_eq!(
        read(&mgr.join(CRATES_RS)),
        read(&repo().join("tests/mgr/morm-mgr/src/crates.rs"))
    );
    // The app, a binary that depends on morm, was built with the flag
    // beside morm-mgr, where a model in it would be an error; the build
    // with the flag does carry the metadata, so the search in
    // `the_app_built_as_an_app_carries_none_of_the_metadata` would find it.
    let app = std::fs::read(build_dir(&dir, Form::Build).join("debug/morm-mgr-app")).unwrap();
    assert!(contains(&app, "MGRMARK-shop-customer"));
    assert!(contains(&app, "inventory"));
}

// covers: R-0045, R-0046
#[test]
fn the_app_built_as_an_app_carries_none_of_the_metadata() {
    let dir = fixture("plain");
    // The app and morm-mgr built as `cargo build --workspace` builds them,
    // with no flag.
    let plain = scratch().join("plain-target");
    let mut cmd = clean_env().cargo();
    let status = cmd
        .args(["build", "-p", "morm-mgr-app", "-p", PACKAGE, "--target-dir"])
        .arg(&plain)
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());
    let app = std::fs::read(plain.join("debug").join("morm-mgr-app")).unwrap();
    // The app's own SQL is there, so the search would find text it holds.
    assert!(contains(&app, "\"customer\""));
    for marker in ["MGRMARK", "inventory", "__MORM_META", "mgrmark_clients"] {
        assert!(!contains(&app, marker), "the app's binary holds {marker}");
    }
    // morm-mgr built without the flag registered nothing, and says so with
    // its own exit code, rather than printing an empty manifest; its
    // message sends the developer to morm-admin.
    let exe = plain.join("debug").join(PACKAGE);
    let out = Command::new(&exe).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(i32::from(morm_core::manifest::NO_CFG_EXIT))
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("no `--cfg morm_mgr`")
            && stderr.contains("run the morm-admin command that needs it"),
        "{stderr}"
    );
    assert!(matches!(
        run(&exe, &dir.join(PACKAGE), &clean_env()),
        Err(RunError::NoCfg)
    ));
}

// Two projects whose cargo config sends both to one target directory: each
// gets its own manifest build directory and reads only its own models, in
// either order; a morm-mgr built for one is refused for the other. The
// second project's crate list starts empty, and gains a crate added to the
// workspace. A model or an `sql!` query in a binary crate stops the build,
// saying to move it.
// covers: R-0046
#[test]
fn two_projects_sharing_a_target_directory_each_read_their_own_models() {
    let a = fixture("ws-a");
    let b = fixture("ws-b");
    // b's morm-mgr names no crate yet, and b has a crate added later.
    let mgr_toml = b.join(PACKAGE).join("Cargo.toml");
    let text = read(&mgr_toml);
    let (listed, _) = split_crates(&text, &b).unwrap();
    write(&mgr_toml, &text.replace(listed, ""));
    std::fs::remove_file(b.join(PACKAGE).join(CRATES_RS)).unwrap();
    let ws = read(&b.join("Cargo.toml")).replace("\"shop\"]", "\"shop\", \"extra\"]");
    write(&b.join("Cargo.toml"), &ws);
    write(
        &b.join("extra/Cargo.toml"),
        "[package]\nname = \"morm-mgr-extra\"\nversion.workspace = true\n\
         edition.workspace = true\npublish = false\n\n[dependencies]\nmorm.workspace = true\n",
    );
    write(
        &b.join("extra/src/lib.rs"),
        "//! A crate added after morm-mgr was written.\n\n\
         #[morm::model(table = \"extra\")]\npub struct Extra {\n    pub note: String,\n}\n",
    );

    let env = clean_env();
    let ma = manifest_with(&a, &env).unwrap_or_else(|e| panic!("{e}"));
    let mb = manifest_with(&b, &env).unwrap_or_else(|e| panic!("{e}"));
    let ma2 = manifest_with(&a, &env).unwrap_or_else(|e| panic!("{e}"));
    let five = ["customer", "audit_entry", "login", "invoice", "order"];
    assert_eq!(tables(&ma), five);
    assert_eq!(ma2, ma);
    assert_eq!(
        tables(&mb),
        [
            "customer",
            "extra",
            "audit_entry",
            "login",
            "invoice",
            "order"
        ]
    );
    assert!(same_dir(&ma.mgr_dir, &a.join(PACKAGE)));
    assert!(same_dir(&mb.mgr_dir, &b.join(PACKAGE)));
    assert_ne!(build_dir(&a, Form::Build), build_dir(&b, Form::Build));

    // morm-admin wrote b's list: every crate with a library that depends
    // on morm, the one added later included.
    let listed = read(&mgr_toml);
    for line in [
        "morm-mgr-audit = { path = \"../audit\", default-features = false }",
        "morm-mgr-extra = { path = \"../extra\", default-features = false }",
        "morm-mgr-shop = { path = \"../shop\", default-features = false }",
    ] {
        assert!(listed.contains(line), "{listed}");
    }
    assert!(!listed.contains("morm-mgr-app"), "{listed}");
    assert!(read(&b.join(PACKAGE).join(CRATES_RS)).contains("use morm_mgr_extra as _;\n"));

    // b's morm-mgr, run for a, is refused: its models are b's.
    let exe_b = build_dir(&b, Form::Build).join("debug").join(PACKAGE);
    let Err(RunError::Other(e)) = run(&exe_b, &a.join(PACKAGE), &env) else {
        panic!("b's morm-mgr was accepted for a");
    };
    let e = e.to_string();
    assert!(e.contains("not this workspace's"), "{e}");

    // A model and an `sql!` query in the app, a binary: morm-mgr can't link
    // them, so building it with the flag stops, saying of each to move it
    // into a library. The query is a hand-written `QueryMeta`, registered as
    // `sql!` registers it.
    let main = b.join("app/src/main.rs");
    write(
        &main,
        &format!(
            "{}\n#[morm::model(table = \"in_the_app\")]\npub struct InTheApp {{\n    pub x: i64,\n}}\n\n\
             pub const IN_THE_APP_QUERY: morm::__private::meta::QueryMeta = \
             morm::__private::meta::QueryMeta {{\n    text: \"SELECT 1\",\n    \
             file: \"app/src/main.rs\",\n    line: 1,\n    column: 1,\n    params: &[],\n}};\n\n\
             morm::__morm_register!(query IN_THE_APP_QUERY);\n",
            read(&main)
        ),
    );
    let e = manifest_with(&b, &env).unwrap_err().to_string();
    assert!(
        e.starts_with("building morm-mgr with --cfg morm_mgr: exit status"),
        "{e}"
    );
    let out = env
        .cargo()
        .args(["build", "-p", "morm-mgr-app", "--target-dir"])
        .arg(build_dir(&b, Form::Build))
        .args(["--config", "build.rustflags=[\"--cfg\", \"morm_mgr\"]"])
        .current_dir(&b)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("model `InTheApp` is in a binary crate")
            && stderr.contains("`sql!` query `IN_THE_APP_QUERY` is in a binary crate")
            && stderr.contains("move it into a library crate"),
        "{stderr}"
    );
}

// The review's case: a cargo config with target rustflags, as for a linker
// or target-cpu, makes cargo drop build.rustflags. morm-admin then joins the
// flag with them, and both reach the build: the fixture's audit crate has a
// model only under the config's own cfg.
// covers: R-0046
#[test]
fn target_rustflags_in_cargo_config_are_joined_with_the_flag() {
    let dir = fixture("flags");
    let config = dir.join(".cargo/config.toml");
    write(
        &config,
        &format!(
            "{}\n[target.{}]\nrustflags = [\"--cfg\", \"mgr_user_flag\"]\n",
            read(&config),
            host()
        ),
    );
    let toml = dir.join("audit/Cargo.toml");
    write(
        &toml,
        &format!(
            "{}\n[lints.rust]\nunexpected_cfgs = {{ level = \"warn\", check-cfg = [\"cfg(mgr_user_flag)\"] }}\n",
            read(&toml)
        ),
    );
    let lib = dir.join("audit/src/lib.rs");
    write(
        &lib,
        &format!(
            "{}\n/// Only with the config's own flag.\n#[cfg(mgr_user_flag)]\n\
             #[morm::model(table = \"user_flag\", schema = \"audit\")]\npub struct UserFlag {{\n    pub on: bool,\n}}\n",
            read(&lib)
        ),
    );
    let m = manifest_with(&dir, &clean_env()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        tables(&m),
        [
            "customer",
            "audit_entry",
            "login",
            "user_flag",
            "invoice",
            "order"
        ]
    );
}

/// A small workspace: a stand-in `morm`, a `morm-mgr` that prints a
/// manifest only when built with `--cfg morm_mgr` (exiting as the real one
/// does without it) and lists a query named `user_flag` when the
/// developer's own `--cfg user_flag` reached it, and a library that depends
/// on morm. It builds in seconds, so every kind of rustflags can be tried.
fn small_workspace(name: &str) -> PathBuf {
    let dir = project(name);
    write(
        &dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"morm\", \"morm-mgr\", \"lib\"]\n",
    );
    let package = |name: &str| {
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
             publish = false\n\n[lints.rust]\nunexpected_cfgs = \"allow\"\n"
        )
    };
    write(&dir.join("morm/Cargo.toml"), &package("morm"));
    write(&dir.join("morm/src/lib.rs"), "");
    write(
        &dir.join("lib/Cargo.toml"),
        &format!(
            "{}\n[dependencies]\nmorm = {{ path = \"../morm\" }}\n",
            package("small-lib")
        ),
    );
    write(&dir.join("lib/src/lib.rs"), "use morm as _;\n");
    write(
        &dir.join("morm-mgr/Cargo.toml"),
        &format!(
            "{}\n[dependencies]\nmorm = {{ path = \"../morm\" }}\n{CRATES_BEGIN}\n{CRATES_END}\n",
            package(PACKAGE)
        ),
    );
    write(
        &dir.join("morm-mgr/src/main.rs"),
        &format!(
            r##"include!("crates.rs");

fn main() -> std::process::ExitCode {{
    if !cfg!(morm_mgr) {{
        return std::process::ExitCode::from({});
    }}
    let query = if cfg!(user_flag) {{
        r#"{{"text":"user_flag","file":"f","line":1,"column":1,"params":[]}}"#
    }} else {{
        ""
    }};
    println!(
        "{{{{\"format\":1,\"mgr_dir\":{{:?}},\"models\":[],\"extensions\":[],\"queries\":[{{query}}]}}}}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::process::ExitCode::SUCCESS
}}
"##,
            morm_core::manifest::NO_CFG_EXIT
        ),
    );
    dir
}

// Every place a developer's rustflags can come from: each keeps them, and
// adds the flag, so morm-mgr prints its manifest and the developer's own
// `--cfg user_flag` shows in it.
// covers: R-0046
#[test]
fn every_kind_of_rustflags_reaches_the_build_with_the_flag() {
    let dir = small_workspace("small-flags");
    let config = dir.join(".cargo/config.toml");
    let target = format!(
        "[build]\ntarget-dir = {}\n",
        toml_str(shared_target().to_str().unwrap())
    );
    let user = "[\"--cfg\", \"user_flag\"]";
    let cases: Vec<(&str, Env, String)> = vec![
        ("no rustflags", clean_env(), String::new()),
        (
            "RUSTFLAGS",
            clean_env().set("RUSTFLAGS", "--cfg user_flag"),
            String::new(),
        ),
        (
            "CARGO_ENCODED_RUSTFLAGS",
            clean_env().set("CARGO_ENCODED_RUSTFLAGS", "--cfg\x1fuser_flag"),
            String::new(),
        ),
        (
            "build.rustflags in config",
            clean_env(),
            format!("rustflags = {user}\n"),
        ),
        (
            "CARGO_BUILD_RUSTFLAGS",
            clean_env().set("CARGO_BUILD_RUSTFLAGS", "--cfg user_flag"),
            String::new(),
        ),
        (
            "target.<triple>.rustflags in config",
            clean_env(),
            format!("\n[target.{}]\nrustflags = {user}\n", host()),
        ),
        (
            "target.'cfg(..)'.rustflags in config",
            clean_env(),
            format!("\n[target.'cfg(any(unix, windows))']\nrustflags = {user}\n"),
        ),
        (
            "CARGO_TARGET_<TRIPLE>_RUSTFLAGS",
            clean_env().set(host_rustflags_var(), "--cfg user_flag"),
            String::new(),
        ),
        (
            "build.rustflags and target rustflags in config",
            clean_env(),
            format!(
                "rustflags = [\"--cfg\", \"dropped_by_cargo\"]\n\n[target.{}]\nrustflags = {user}\n",
                host()
            ),
        ),
    ];
    for (case, env, extra) in cases {
        write(&config, &format!("{target}{extra}"));
        let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{case}: {e}"));
        let user_flag = m.queries.iter().any(|q| q.text == "user_flag");
        assert_eq!(user_flag, case != "no rustflags", "{case}");
        assert!(same_dir(&m.mgr_dir, &dir.join(PACKAGE)), "{case}");
    }
    // The stand-in library depends on morm, so morm-admin listed it.
    assert_eq!(
        read(&dir.join(PACKAGE).join(CRATES_RS)).lines().last(),
        Some("use small_lib as _;")
    );
}

// A workspace without morm-mgr, or whose morm-mgr has no lines for the
// crate list, is refused before anything builds, naming `morm-admin init`.
// covers: R-0045
#[test]
fn a_project_without_morm_mgr_is_told_to_run_init() {
    let dir = small_workspace("small-no-mgr");
    write(
        &dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"morm\", \"lib\"]\nexclude = [\"morm-mgr\"]\n",
    );
    let e = manifest_with(&dir, &clean_env()).unwrap_err().to_string();
    assert!(
        e.contains("has no morm-mgr package") && e.contains("run `morm-admin init`"),
        "{e}"
    );

    let dir = small_workspace("small-no-lines");
    let toml = dir.join("morm-mgr/Cargo.toml");
    let text = read(&toml)
        .replace(&format!("{CRATES_BEGIN}\n"), "")
        .replace(&format!("{CRATES_END}\n"), "");
    write(&toml, &text);
    let e = manifest_with(&dir, &clean_env()).unwrap_err().to_string();
    assert!(
        e.contains(CRATES_BEGIN) && e.contains("`morm-admin init` writes them"),
        "{e}"
    );
}

// A crate built against another morm than morm-mgr's would register its
// models in that morm's list, which morm-mgr never reads: refused, naming
// the crate and both versions.
// covers: R-0046
#[test]
fn a_crate_built_against_a_second_morm_is_refused() {
    let dir = small_workspace("small-second-morm");
    // A second, incompatible morm beside the workspace, and a crate on it.
    let other = scratch().join("small-second-morm-other");
    if other.exists() {
        std::fs::remove_dir_all(&other).unwrap();
    }
    write(
        &other.join("Cargo.toml"),
        "[package]\nname = \"morm\"\nversion = \"0.0.9\"\nedition = \"2024\"\n\n[workspace]\n",
    );
    write(&other.join("src/lib.rs"), "");
    write(
        &dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"morm\", \"morm-mgr\", \"lib\", \"legacy\"]\n",
    );
    write(
        &dir.join("legacy/Cargo.toml"),
        &format!(
            "[package]\nname = \"legacy\"\nversion = \"0.2.0\"\nedition = \"2024\"\n\n\
             [dependencies]\nmorm = {{ path = {} }}\n",
            toml_str(other.to_str().unwrap())
        ),
    );
    write(&dir.join("legacy/src/lib.rs"), "");
    let e = manifest_with(&dir, &clean_env()).unwrap_err().to_string();
    assert!(
        e.starts_with("legacy 0.2.0 is built against morm 0.0.9, but morm-mgr against morm 0.1.0")
            && e.contains("cargo tree -i morm@0.0.9"),
        "{e}"
    );
}

// covers: R-0046
#[test]
fn the_flag_is_added_to_the_developers_own_rustflags() {
    let env = |cmd: &Command, key: &str| {
        cmd.get_envs()
            .find(|(k, _)| *k == OsStr::new(key))
            .and_then(|(_, v)| v)
            .map(|v| v.to_owned())
    };
    let mut cmd = Command::new("cargo");
    add_cfg(
        &mut cmd,
        Some(OsStr::new("-Copt-level=1\x1f-g")),
        Some(OsStr::new("-Dx")),
        Form::Target,
    );
    assert_eq!(
        env(&cmd, "CARGO_ENCODED_RUSTFLAGS").unwrap(),
        "-Copt-level=1\x1f-g\x1f--cfg\x1fmorm_mgr"
    );
    assert_eq!(env(&cmd, "RUSTFLAGS"), None);
    assert_eq!(cmd.get_args().count(), 0);
    let mut cmd = Command::new("cargo");
    add_cfg(&mut cmd, Some(OsStr::new("")), None, Form::Build);
    assert_eq!(
        env(&cmd, "CARGO_ENCODED_RUSTFLAGS").unwrap(),
        "--cfg\x1fmorm_mgr"
    );
    let mut cmd = Command::new("cargo");
    add_cfg(
        &mut cmd,
        None,
        Some(OsStr::new("-C target-cpu=native")),
        Form::Build,
    );
    assert_eq!(
        env(&cmd, "RUSTFLAGS").unwrap(),
        "-C target-cpu=native --cfg morm_mgr"
    );
    for (form, key) in [
        (Form::Build, "build.rustflags"),
        (Form::Target, "target.'cfg(all())'.rustflags"),
    ] {
        let mut cmd = Command::new("cargo");
        add_cfg(&mut cmd, None, None, form);
        assert_eq!(cmd.get_envs().count(), 0);
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(
            args,
            ["--config", &format!("{key}=[\"--cfg\", \"morm_mgr\"]")]
        );
    }
}

// The pieces of the crate list: paths relative to morm-mgr, TOML strings,
// and the workspace's key, which must not change between morm-admin
// versions, or every build directory would be rebuilt.
// covers: R-0046
#[test]
fn the_crate_list_is_written_with_relative_paths_and_a_stable_key() {
    let p = |s: &str| PathBuf::from(s);
    assert_eq!(
        relative(&p("/w/morm-mgr"), &p("/w/shop")).unwrap(),
        "../shop"
    );
    assert_eq!(
        relative(&p("/w/tools/morm-mgr"), &p("/w/crates/a/b")).unwrap(),
        "../../crates/a/b"
    );
    assert_eq!(relative(&p("/w"), &p("/w/a")).unwrap(), "a");
    assert_eq!(relative(&p("/w"), &p("/w")).unwrap(), ".");
    assert_eq!(toml_str("a\"b\\c"), "\"a\\\"b\\\\c\"");
    // Control characters, legal in a Unix path, are escaped; a tab needn't be.
    assert_eq!(toml_str("a\nb\u{7f}\tc"), "\"a\\u000Ab\\u007F\tc\"");
    assert_eq!(workspace_key(Path::new("/work/app")), "c2ce89292ac1e897");
    assert_ne!(
        workspace_key(Path::new("/work/app")),
        workspace_key(Path::new("/work/app2"))
    );
}

/// Appends `extra` to the file at `path`.
fn append(path: &Path, extra: &str) {
    write(path, &format!("{}{extra}", read(path)));
}

/// A library package at `dir`, named `name`, with `deps` under
/// `[dependencies]`, `rest` after them, and `lib` as its `src/lib.rs`.
fn package(dir: &Path, name: &str, deps: &str, rest: &str, lib: &str) {
    write(
        &dir.join("Cargo.toml"),
        &format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
             publish = false\n\n[dependencies]\n{deps}\n\n{rest}"
        ),
    );
    write(&dir.join("src/lib.rs"), lib);
}

/// The repository's morm, as a dependency line.
fn morm_dep() -> String {
    format!(
        "morm = {{ path = {} }}",
        toml_str(repo().join("crates/morm").to_str().unwrap())
    )
}

// The review's cases for S28-10 and S28-11: models in a crate outside the
// workspace (a path dependency in a nested workspace of its own) that no
// code references, and models behind a feature that a crate with no morm
// dependency turns on, are all in the manifest, each crate written with its
// own source and the features cargo resolves for it. A line morm-admin wrote
// for a crate the workspace no longer uses is its own, and goes quietly.
// covers: R-0046
#[test]
fn crates_outside_the_workspace_and_features_turned_on_elsewhere_are_in_the_manifest() {
    let dir = fixture("outside");
    // A workspace of its own, which the app's leaves out.
    let ws = read(&dir.join("Cargo.toml")).replace(
        "\n[workspace.package]",
        "exclude = [\"nested\"]\n\n[workspace.package]",
    );
    write(&dir.join("Cargo.toml"), &ws);
    write(
        &dir.join("nested/Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"outside\"]\n",
    );
    package(
        &dir.join("nested/outside"),
        "morm-mgr-outside",
        &morm_dep(),
        "[features]\nextra = []\n",
        "//! Outside the workspace, in a nested one; nothing references it.\n\n\
         #[morm::model(table = \"outside\")]\npub struct Outside {\n    pub x: i64,\n}\n\n\
         #[cfg(feature = \"extra\")]\n#[morm::model(table = \"outside_extra\")]\n\
         pub struct OutsideExtra {\n    pub y: i64,\n}\n",
    );
    let shop = dir.join("shop/Cargo.toml");
    let outside_dep =
        "morm-mgr-outside = { path = \"../nested/outside\", features = [\"extra\"] }\n";
    append(&shop, &format!("{outside_dep}\n[features]\nextra = []\n"));
    append(
        &dir.join("shop/src/lib.rs"),
        "\n/// Only with the feature the tool turns on.\n#[cfg(feature = \"extra\")]\n\
         #[morm::model(table = \"shop_extra\", schema = \"shop\")]\npub struct ShopExtra {\n    pub z: i64,\n}\n",
    );
    // A binary with no morm dependency, the only crate that turns on
    // shop's feature.
    let ws = read(&dir.join("Cargo.toml")).replace("\"shop\"]", "\"shop\", \"tool\"]");
    write(&dir.join("Cargo.toml"), &ws);
    write(
        &dir.join("tool/Cargo.toml"),
        "[package]\nname = \"morm-mgr-tool\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
         publish = false\n\n[dependencies]\n\
         morm-mgr-shop = { path = \"../shop\", features = [\"extra\"] }\n",
    );
    write(&dir.join("tool/src/main.rs"), "fn main() {}\n");

    let env = clean_env();
    let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        tables(&m),
        [
            "customer",
            "outside",
            "outside_extra",
            "audit_entry",
            "login",
            "invoice",
            "order",
            "shop_extra"
        ]
    );
    let toml = read(&dir.join(PACKAGE).join("Cargo.toml"));
    for line in [
        "morm-mgr-outside = { path = \"../nested/outside\", default-features = false, features = [\"extra\"] }\n",
        "morm-mgr-shop = { path = \"../shop\", default-features = false, features = [\"extra\"] }\n",
    ] {
        assert!(toml.contains(line), "{toml}");
    }
    assert!(!toml.contains("morm-mgr-tool"), "{toml}");
    assert!(read(&dir.join(PACKAGE).join(CRATES_RS)).contains("use morm_mgr_outside as _;\n"));

    // shop stops using the outside crate. morm-mgr's line for it still
    // resolves, but it's the line morm-admin wrote, so it goes, with the
    // crate's models.
    write(&shop, &read(&shop).replace(outside_dep, ""));
    let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    assert!(!tables(&m).contains(&"outside"), "{:?}", tables(&m));
    assert!(!read(&dir.join(PACKAGE).join("Cargo.toml")).contains("morm-mgr-outside"));
}

// S28-13: a line written by hand between the markers stops the build,
// naming it, and stays; moved above the begin marker, it's kept and its
// crate is named in crates.rs.
// covers: R-0046
#[test]
fn a_line_written_by_hand_between_the_markers_stops_the_build() {
    let dir = fixture("by-hand");
    let ws = read(&dir.join("Cargo.toml")).replace(
        "\n[workspace.package]",
        "exclude = [\"hand\"]\n\n[workspace.package]",
    );
    write(&dir.join("Cargo.toml"), &ws);
    package(
        &dir.join("hand"),
        "morm-mgr-hand",
        &morm_dep(),
        "[workspace]\n",
        "//! A crate only morm-mgr names.\n\n\
         #[morm::model(table = \"hand\")]\npub struct Hand {\n    pub x: i64,\n}\n",
    );
    let env = clean_env();
    manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    let toml = dir.join(PACKAGE).join("Cargo.toml");
    let line = "morm-mgr-hand = { path = \"../hand\" }";
    let edited = read(&toml).replace(
        &format!("{CRATES_END}\n"),
        &format!("# a note\n{line}\n{CRATES_END}\n"),
    );
    write(&toml, &edited);
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.contains(&format!("wouldn't write `# a note`, `{line}`"))
            && e.contains("move each above the `# morm-admin: crates` line"),
        "{e}"
    );
    assert_eq!(read(&toml), edited);

    let moved = read(&toml)
        .replace(&format!("# a note\n{line}\n"), "")
        .replace(
            &format!("{CRATES_BEGIN}\n"),
            &format!("{line}\n{CRATES_BEGIN}\n"),
        );
    write(&toml, &moved);
    let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    assert!(tables(&m).contains(&"hand"), "{:?}", tables(&m));
    assert!(read(&toml).contains(&format!("{line}\n{CRATES_BEGIN}\n")));
    assert!(read(&dir.join(PACKAGE).join(CRATES_RS)).contains("use morm_mgr_hand as _;\n"));
}

/// The stderr of a failing `cargo build` in `dir` with `args` and the flag,
/// in the build form's directory.
fn build_stderr(dir: &Path, args: &[&str]) -> String {
    let out = clean_env()
        .cargo()
        .arg("build")
        .args(args)
        .arg("--target-dir")
        .arg(build_dir(dir, Form::Build))
        .args(["--config", "build.rustflags=[\"--cfg\", \"morm_mgr\"]"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(!out.status.success());
    String::from_utf8(out.stderr).unwrap()
}

// S28-12: an example, and a binary with required features, are built under
// the cfg (the binary with its features), so a model in one stops the
// build; a library depending on morm that is only a cdylib is refused.
// covers: R-0046
#[test]
fn models_in_examples_and_required_feature_binaries_stop_the_build() {
    let dir = fixture("targets");
    let env = clean_env();
    let model = "#[morm::model(table = \"in_target\")]\npub struct M {\n    pub x: i64,\n}\n\n\
                 fn main() {}\n";
    // An example and a required-features binary with no models build.
    let demo = dir.join("shop/examples/demo.rs");
    write(&demo, "fn main() {}\n");
    append(
        &dir.join("app/Cargo.toml"),
        "\n[features]\ntool = []\n\n[[bin]]\nname = \"tool\"\npath = \"src/tool.rs\"\n\
         required-features = [\"tool\"]\n",
    );
    let tool = dir.join("app/src/tool.rs");
    write(&tool, "fn main() {}\n");
    manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));

    write(&demo, model);
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with("building the examples of morm-mgr-shop with --cfg morm_mgr"),
        "{e}"
    );
    let stderr = build_stderr(&dir, &["--examples", "-p", "morm-mgr-shop"]);
    assert!(
        stderr.contains("model `M` is in a binary crate"),
        "{stderr}"
    );
    write(&demo, "fn main() {}\n");

    write(&tool, model);
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with(
            "building morm-mgr-app's binary tool with its required features (tool) and --cfg \
             morm_mgr"
        ),
        "{e}"
    );
    let stderr = build_stderr(
        &dir,
        &["-p", "morm-mgr-app", "--bin", "tool", "--features", "tool"],
    );
    assert!(
        stderr.contains("model `M` is in a binary crate"),
        "{stderr}"
    );
    write(&tool, "fn main() {}\n");

    // A cdylib-only library that depends on morm: refused before building.
    let ws = read(&dir.join("Cargo.toml")).replace("\"shop\"]", "\"shop\", \"cdy\"]");
    write(&dir.join("Cargo.toml"), &ws);
    package(
        &dir.join("cdy"),
        "morm-mgr-cdy",
        "morm.workspace = true",
        "[lib]\ncrate-type = [\"cdylib\"]\n",
        "",
    );
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with("morm-mgr-cdy 0.1.0 (")
            && e.contains("only a cdylib or staticlib")
            && e.contains("add \"rlib\" to its [lib] crate-type"),
        "{e}"
    );
}

/// Leaves the crates at `names` out of the fixture's workspace.
fn exclude(dir: &Path, names: &[&str]) {
    let list: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    let ws = read(&dir.join("Cargo.toml")).replace(
        "\n[workspace.package]",
        &format!("exclude = [{}]\n\n[workspace.package]", list.join(", ")),
    );
    write(&dir.join("Cargo.toml"), &ws);
}

/// A model named `table`, as a crate's `src/lib.rs`.
fn model_lib(table: &str) -> String {
    format!("#[morm::model(table = \"{table}\")]\npub struct M {{\n    pub x: i64,\n}}\n")
}

// S28-16: a crate with models that only another platform's dependency
// brings (a `cfg` or a cross-compile target), and one that depends on morm
// only on another platform, are refused before anything builds, naming the
// crate and the platform; once the dependency is for this host, the
// crate's models are in the manifest.
// covers: R-0046
#[test]
fn a_crate_with_models_only_another_platform_builds_is_refused() {
    let dir = fixture("platform");
    exclude(&dir, &["plat"]);
    let plat = dir.join("plat");
    package(
        &plat,
        "morm-mgr-plat",
        &morm_dep(),
        "[workspace]\n",
        &model_lib("plat"),
    );
    let shop = dir.join("shop/Cargo.toml");
    let base = read(&shop);
    let env = clean_env();
    let host = host();
    for (key, shown) in [
        ("'cfg(windows)'", "'cfg(windows)'"),
        ("x86_64-pc-windows-msvc", "'x86_64-pc-windows-msvc'"),
    ] {
        write(
            &shop,
            &format!(
                "{base}\n[target.{key}.dependencies]\nmorm-mgr-plat = {{ path = \"../plat\" }}\n"
            ),
        );
        let e = manifest_with(&dir, &env).unwrap_err().to_string();
        assert!(
            e.starts_with("morm-mgr-plat 0.1.0 (")
                && e.contains(&format!(
                    "depends on morm, but this workspace reaches it only through \
                     morm-mgr-shop's dependency on morm-mgr-plat under \
                     `[target.{shown}.dependencies]`, which cargo doesn't build for this host \
                     ({host})"
                ))
                && e.contains("Make that dependency unconditional"),
            "{e}"
        );
    }

    // Reached on every platform, but depending on morm only on Windows.
    package(
        &plat,
        "morm-mgr-plat",
        "",
        &format!(
            "[workspace]\n\n[target.'cfg(windows)'.dependencies]\n{}\n",
            morm_dep()
        ),
        &format!("#[cfg(windows)]\n{}", model_lib("plat")),
    );
    write(
        &shop,
        &format!("{base}morm-mgr-plat = {{ path = \"../plat\" }}\n"),
    );
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with("morm-mgr-plat 0.1.0 (")
            && e.contains(&format!(
                "depends on morm only under `[target.'cfg(windows)'.dependencies]`, which cargo \
                 doesn't build for this host ({host})"
            )),
        "{e}"
    );

    // A dependency for this host is listed, and its models are in.
    package(
        &plat,
        "morm-mgr-plat",
        &morm_dep(),
        "[workspace]\n",
        &model_lib("plat"),
    );
    write(
        &shop,
        &format!(
            "{base}\n[target.'cfg(not(windows))'.dependencies]\n\
             morm-mgr-plat = {{ path = \"../plat\" }}\n"
        ),
    );
    let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    assert!(tables(&m).contains(&"plat"), "{:?}", tables(&m));
    assert!(
        read(&dir.join(PACKAGE).join("Cargo.toml"))
            .contains("morm-mgr-plat = { path = \"../plat\", default-features = false }\n")
    );
}

// S28-17 and S28-19: a crate with models that only a binary's required
// features turn on, and a feature of a dependency that only an example's
// required features turn on, are in the manifest, each crate listed with
// those features; a crate with models that only a proc-macro depends on is
// compiled for the compiler, not the app, so it isn't listed. A required
// feature of a dependency whose key is another member's name is refused.
// covers: R-0046
#[test]
fn required_features_count_and_a_proc_macros_dependencies_dont() {
    let dir = fixture("required");
    exclude(&dir, &["adm", "rx", "pm", "pmdep"]);
    package(
        &dir.join("adm"),
        "morm-mgr-adm",
        &morm_dep(),
        "[workspace]\n",
        &model_lib("adm_t"),
    );
    package(
        &dir.join("rx"),
        "morm-mgr-rx",
        &morm_dep(),
        "[workspace]\n\n[features]\nextra = []\n",
        &format!("#[cfg(feature = \"extra\")]\n{}", model_lib("rx_extra")),
    );
    package(
        &dir.join("pm"),
        "morm-mgr-pm",
        "morm-mgr-pmdep = { path = \"../pmdep\" }",
        "[workspace]\n\n[lib]\nproc-macro = true\n",
        "",
    );
    package(
        &dir.join("pmdep"),
        "morm-mgr-pmdep",
        &morm_dep(),
        "[workspace]\n",
        &model_lib("pmdep_t"),
    );
    let app = dir.join("app/Cargo.toml");
    append(
        &app,
        "adm = { package = \"morm-mgr-adm\", path = \"../adm\", optional = true }\n\
         morm-mgr-rx = { path = \"../rx\" }\n\
         morm-mgr-pm = { path = \"../pm\" }\n\n\
         [features]\nadmin = [\"dep:adm\"]\n\n\
         [[bin]]\nname = \"tool\"\npath = \"src/tool.rs\"\nrequired-features = [\"admin\"]\n\n\
         [[example]]\nname = \"demo\"\nrequired-features = [\"morm-mgr-rx/extra\"]\n",
    );
    write(
        &dir.join("app/src/tool.rs"),
        "use adm as _;\n\nfn main() {}\n",
    );
    write(&dir.join("app/examples/demo.rs"), "fn main() {}\n");

    let env = clean_env();
    let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    let t = tables(&m);
    assert!(t.contains(&"adm_t") && t.contains(&"rx_extra"), "{t:?}");
    assert!(!t.contains(&"pmdep_t"), "{t:?}");
    let toml = read(&dir.join(PACKAGE).join("Cargo.toml"));
    for line in [
        "morm-mgr-adm = { path = \"../adm\", default-features = false }\n",
        "morm-mgr-rx = { path = \"../rx\", default-features = false, features = [\"extra\"] }\n",
    ] {
        assert!(toml.contains(line), "{toml}");
    }
    assert!(!toml.contains("morm-mgr-pm"), "{toml}");

    // The dependency's key is another member's name.
    write(
        &app,
        &read(&app)
            .replace(
                "morm-mgr-rx = { path = \"../rx\" }",
                "morm-mgr-audit = { package = \"morm-mgr-rx\", path = \"../rx\" }",
            )
            .replace("\"morm-mgr-rx/extra\"", "\"morm-mgr-audit/extra\""),
    );
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with(
            "morm-mgr-app's example demo requires `morm-mgr-audit/extra`, a feature of its \
             dependency `morm-mgr-audit`, but a workspace member is also named morm-mgr-audit"
        ),
        "{e}"
    );
}

// S28-23: cargo turns a required `dep/feature` on for every member with a
// dependency of that key. When another member's dependency of that key is a
// different crate, plain or optional, it's refused before cargo runs, naming
// both members, the key and the crates; the same crate under that key is
// fine. A failure of `cargo metadata` with the required features on doesn't
// carry the hint about morm-mgr's marker lines.
// covers: R-0046
#[test]
fn a_required_feature_of_a_key_another_member_uses_for_another_crate_is_refused() {
    let dir = fixture("required-key");
    exclude(&dir, &["rx", "other"]);
    package(
        &dir.join("rx"),
        "morm-mgr-rx",
        &morm_dep(),
        "[workspace]\n\n[features]\nextra = []\n",
        &format!("#[cfg(feature = \"extra\")]\n{}", model_lib("rx_extra")),
    );
    package(
        &dir.join("other"),
        "morm-mgr-other",
        &morm_dep(),
        "[workspace]\n\n[features]\nextra = []\n",
        &model_lib("other_t"),
    );
    append(
        &dir.join("app/Cargo.toml"),
        "rx = { package = \"morm-mgr-rx\", path = \"../rx\" }\n\n\
         [[example]]\nname = \"demo\"\nrequired-features = [\"rx/extra\"]\n",
    );
    write(&dir.join("app/examples/demo.rs"), "fn main() {}\n");
    let shop = dir.join("shop/Cargo.toml");
    let shop_toml = read(&shop);
    let env = clean_env();

    // The same crate under the same key in another member: fine.
    write(
        &shop,
        &format!("{shop_toml}rx = {{ package = \"morm-mgr-rx\", path = \"../rx\" }}\n"),
    );
    let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    assert!(tables(&m).contains(&"rx_extra"), "{:?}", tables(&m));

    // Another crate under that key, plainly and optionally: refused, before
    // cargo could stop on its resolver error or turn the optional one on.
    for (how, decl) in [
        (
            "plain",
            "rx = { package = \"morm-mgr-other\", path = \"../other\" }\n",
        ),
        (
            "optional",
            "rx = { package = \"morm-mgr-other\", path = \"../other\", optional = true }\n",
        ),
    ] {
        write(&shop, &format!("{shop_toml}{decl}"));
        let e = manifest_with(&dir, &env).unwrap_err().to_string();
        assert!(
            e.starts_with(
                "morm-mgr-app's example demo requires `rx/extra`, a feature of its dependency \
                 `rx` (morm-mgr-rx at "
            ) && e.contains("but morm-mgr-shop also has a dependency `rx`, on morm-mgr-other at ")
                && e.contains("Give the dependency another key in ")
                && !e.contains(CRATES_BEGIN),
            "{how}: {e}"
        );
    }
    // The fix the message names: another key in the example's package.
    write(
        &shop,
        &format!("{shop_toml}rx = {{ package = \"morm-mgr-other\", path = \"../other\" }}\n"),
    );
    let app = dir.join("app/Cargo.toml");
    write(
        &app,
        &read(&app)
            .replace("rx = { package", "rx2 = { package")
            .replace("\"rx/extra\"", "\"rx2/extra\""),
    );
    let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    let t = tables(&m);
    assert!(t.contains(&"rx_extra") && t.contains(&"other_t"), "{t:?}");

    // cargo's own error with the features on: no hint about the markers.
    write(
        &app,
        &read(&app).replace("\"rx2/extra\"", "\"rx2/missing\""),
    );
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with("cargo metadata --features ")
            && e.contains("for every workspace member with a dependency of that key")
            && !e.contains(CRATES_BEGIN),
        "{e}"
    );
}

// S28-26: the same package from the same source is the same crate whatever
// the version requirement and whether either side is optional, so
// `serde = "1"` beside `serde = "1.0.200"` builds the manifest, each side
// optional in turn, with both crates' models. S28-27: when the other
// member's side is optional, cargo turns it on with that member's feature of
// that name, so a model behind that feature joins the manifest. Another
// package under the key is still refused.
// covers: R-0046
#[test]
fn a_required_feature_of_a_key_another_member_uses_for_the_same_crate_is_accepted() {
    let dir = fixture("required-same");
    let app = dir.join("app/Cargo.toml");
    let app_toml = read(&app);
    let shop = dir.join("shop/Cargo.toml");
    let shop_toml = read(&shop);
    append(
        &dir.join("shop/src/lib.rs"),
        "\n#[cfg(feature = \"serde\")]\n#[morm::model(table = \"shop_when_serde\")]\n\
         pub struct WhenSerde {\n    pub x: i64,\n}\n",
    );
    write(&dir.join("app/examples/demo.rs"), "fn main() {}\n");
    let example = "\n[[example]]\nname = \"demo\"\nrequired-features = [\"serde/rc\"]\n";
    let env = clean_env();

    // Another package under the key, from the same registry: refused.
    write(&app, &format!("{app_toml}serde = \"1\"\n{example}"));
    write(
        &shop,
        &format!("{shop_toml}serde = {{ package = \"serde_json\", version = \"1\" }}\n"),
    );
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with(
            "morm-mgr-app's example demo requires `serde/rc`, a feature of its dependency \
             `serde` (serde ^1 from registry+"
        ) && e.contains("but morm-mgr-shop also has a dependency `serde`, on serde_json ^1 from ")
            && e.contains("Give the dependency another key in "),
        "{e}"
    );

    for (ours, theirs, theirs_optional) in [
        ("serde = \"1\"", "serde = \"1.0.200\"", false),
        (
            "serde = { version = \"1\", optional = true }",
            "serde = \"1.0.200\"",
            false,
        ),
        (
            "serde = \"1\"",
            "serde = { version = \"1.0.200\", optional = true }",
            true,
        ),
        (
            "serde = { version = \"1\", optional = true }",
            "serde = { version = \"1.0.200\", optional = true }",
            true,
        ),
    ] {
        write(&app, &format!("{app_toml}{ours}\n{example}"));
        write(&shop, &format!("{shop_toml}{theirs}\n"));
        let m = manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{ours} / {theirs}: {e}"));
        let t = tables(&m);
        assert!(
            t.contains(&"customer") && t.contains(&"order"),
            "{ours} / {theirs}: {t:?}"
        );
        assert_eq!(
            t.contains(&"shop_when_serde"),
            theirs_optional,
            "{ours} / {theirs}: {t:?}"
        );
    }
}

// S28-24, choice 35: a member whose morm dependency only a required feature
// turns on has its binary built under the cfg with that feature, so a model
// in it stops the manifest build with the binary-crate error instead of
// being left out.
// covers: R-0046
#[test]
fn a_model_in_a_binary_whose_morm_only_a_required_feature_turns_on_stops_the_build() {
    let dir = fixture("required-orm");
    let ws = read(&dir.join("Cargo.toml")).replace("\"shop\"]", "\"shop\", \"opt\"]");
    write(&dir.join("Cargo.toml"), &ws);
    package(
        &dir.join("opt"),
        "morm-mgr-opt",
        "morm = { workspace = true, optional = true }",
        "[features]\norm = [\"dep:morm\"]\n\n\
         [[bin]]\nname = \"ormtool\"\npath = \"src/ormtool.rs\"\nrequired-features = [\"orm\"]\n",
        "",
    );
    let tool = dir.join("opt/src/ormtool.rs");
    write(&tool, "fn main() {}\n");
    let env = clean_env();
    manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));

    write(
        &tool,
        "#[morm::model(table = \"in_ormtool\")]\npub struct M {\n    pub x: i64,\n}\n\n\
         fn main() {}\n",
    );
    let e = manifest_with(&dir, &env).unwrap_err().to_string();
    assert!(
        e.starts_with(
            "building morm-mgr-opt's binary ormtool with its required features (orm) and --cfg \
             morm_mgr"
        ),
        "{e}"
    );
    let stderr = build_stderr(
        &dir,
        &[
            "-p",
            "morm-mgr-opt",
            "--bin",
            "ormtool",
            "--features",
            "orm",
        ],
    );
    assert!(
        stderr.contains("model `M` is in a binary crate"),
        "{stderr}"
    );
}

// A crate from a git repository is written with its own source and
// reference, so cargo resolves the one crate the workspace uses, not a
// second copy. On the small workspace, with its stand-in morm moved into
// the repository beside the crate (a path dependency inside a git
// repository is part of that source), and a cargo home of its own for the
// clone.
// covers: R-0046
#[test]
fn a_git_crate_is_written_with_its_own_source() {
    let dir = small_workspace("small-git");
    let repo_dir = project("small-git-repo");
    write(
        &repo_dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"morm\", \"models\"]\n",
    );
    copy_dir(&dir.join("morm"), &repo_dir.join("morm"));
    package(
        &repo_dir.join("models"),
        "git-models",
        "morm = { path = \"../morm\" }",
        "",
        "use morm as _;\n",
    );
    let vcs = |args: &[&str]| {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t.invalid"])
            .args(args)
            .current_dir(&repo_dir)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    };
    vcs(&["init", "-q", "-b", "main"]);
    vcs(&["add", "."]);
    vcs(&["commit", "-q", "-m", "models"]);
    let url = format!("file://{}", repo_dir.display());
    let from_git = format!("morm = {{ git = {}, branch = \"main\" }}", toml_str(&url));
    write(
        &dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"morm-mgr\", \"lib\"]\n",
    );
    for toml in ["lib/Cargo.toml", "morm-mgr/Cargo.toml"] {
        let toml = dir.join(toml);
        write(
            &toml,
            &read(&toml).replace("morm = { path = \"../morm\" }", &from_git),
        );
    }
    std::fs::remove_dir_all(dir.join("morm")).unwrap();
    append(
        &dir.join("lib/Cargo.toml"),
        &format!(
            "git-models = {{ git = {}, branch = \"main\" }}\n",
            toml_str(&url)
        ),
    );
    write(
        &dir.join(".cargo/config.toml"),
        &format!(
            "[build]\ntarget-dir = {}\n",
            toml_str(shared_target().to_str().unwrap())
        ),
    );
    let env = clean_env().set("CARGO_HOME", scratch().join("small-git-cargo-home"));
    manifest_with(&dir, &env).unwrap_or_else(|e| panic!("{e}"));
    let line = format!(
        "git-models = {{ git = {}, branch = \"main\", default-features = false }}\n",
        toml_str(&url)
    );
    let toml = read(&dir.join(PACKAGE).join("Cargo.toml"));
    assert!(toml.contains(&line), "{toml}");
    assert!(read(&dir.join(PACKAGE).join(CRATES_RS)).contains("use git_models as _;\n"));
    let meta = metadata(&dir, &env).unwrap();
    let copies = list(&meta.host, "packages")
        .unwrap()
        .iter()
        .filter(|p| text(p, "name").unwrap() == "git-models")
        .count();
    assert_eq!(copies, 1);
}

// The sources morm-admin writes, and the one it refuses: crates.io by its
// exact version, git by its URL and reference, a path relative to
// morm-mgr; any other registry names the crate and what to do. A crate's
// resolved features turn its defaults off, so only those are on.
// covers: R-0046
#[test]
fn each_source_is_written_as_cargo_resolves_it() {
    let pkg = |source: Option<&'static str>| Package {
        id: "x",
        name: "models",
        version: "1.2.3",
        source,
        dir: PathBuf::from("/w/models"),
        lib: Some("models".into()),
        unlinkable_lib: false,
        bin: false,
        example: false,
        required: Vec::new(),
        proc_macro: false,
        deps: Vec::new(),
    };
    let mgr = Path::new("/w/morm-mgr");
    assert_eq!(
        dep_line("models", &pkg(None), mgr, &["default", "pg"]).unwrap(),
        "models = { path = \"../models\", default-features = false, features = [\"default\", \"pg\"] }"
    );
    assert_eq!(
        dep_line("models-2", &pkg(Some(CRATES_IO)), mgr, &[]).unwrap(),
        "models-2 = { package = \"models\", version = \"=1.2.3\", default-features = false }"
    );
    for (source, keys) in [
        (
            "git+https://example.com/m.git?branch=feat%2Fx#0123abcd",
            "git = \"https://example.com/m.git\", branch = \"feat/x\"",
        ),
        (
            "git+https://example.com/m.git?tag=v1#0123abcd",
            "git = \"https://example.com/m.git\", tag = \"v1\"",
        ),
        (
            "git+https://example.com/m.git?rev=0123#0123abcd",
            "git = \"https://example.com/m.git\", rev = \"0123\"",
        ),
        (
            "git+https://example.com/m.git#0123abcd",
            "git = \"https://example.com/m.git\"",
        ),
    ] {
        assert_eq!(
            dep_line("models", &pkg(Some(source)), mgr, &[]).unwrap(),
            format!("models = {{ {keys}, default-features = false }}")
        );
    }
    assert!(
        dep_line(
            "models",
            &pkg(Some("git+https://example.com/m.git?other=x#0123")),
            mgr,
            &[]
        )
        .is_err()
    );
    let e = dep_line(
        "models",
        &pkg(Some("sparse+https://my-registry.example/index/")),
        mgr,
        &[],
    )
    .unwrap_err()
    .to_string();
    assert!(
        e.starts_with("models 1.2.3 comes from sparse+https://my-registry.example/index/")
            && e.contains(&format!("above the `{CRATES_BEGIN}` line")),
        "{e}"
    );
}

// What counts as morm-admin's own between the markers: the lines it wrote
// last time (by the hash crates.rs records), or ones it would write now;
// blank lines are harmless. Anything else is named.
// covers: R-0046
#[test]
fn only_morm_admins_own_lines_between_the_markers_are_replaced() {
    let dir = project("between");
    let mine = "a = { path = \"../a\", default-features = false }\n";
    let now = vec!["b = { path = \"../b\", default-features = false }".to_owned()];
    write(
        &dir.join(CRATES_RS),
        &format!("{LINES_RECORD}{}\n", fnv(mine.as_bytes())),
    );
    assert!(check_between(mine, &now, &dir).is_ok());
    assert!(check_between(&format!("\n{}\n", now[0]), &now, &dir).is_ok());
    let e = check_between(&format!("{mine}c = \"1\"\n"), &now, &dir)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains(
            "wouldn't write `a = { path = \"../a\", default-features = false }`, `c = \"1\"`"
        ),
        "{e}"
    );
    std::fs::remove_file(dir.join(CRATES_RS)).unwrap();
    assert!(check_between(mine, &now, &dir).is_err());
    assert!(check_between("", &now, &dir).is_ok());
}
