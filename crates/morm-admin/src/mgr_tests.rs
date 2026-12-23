//! Step 28's end-to-end check, on the fixture in `tests/mgr/`: models in
//! three crates, one of which nothing references (`morm-mgr-audit`), an app
//! that uses two of them, and a minimal `morm-mgr` that names all three.
//! morm-admin builds `morm-mgr` with `--cfg morm_mgr` in its own target
//! directory and reads the manifest it prints; the app, built as an app is,
//! carries none of the metadata.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use morm_core::ConstraintKind;
use morm_core::ParamKind;
use morm_core::manifest::{Manifest, Model};

use super::*;

/// The repository's workspace, which holds the fixture's crates.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_owned()
}

fn model<'m>(m: &'m Manifest, table: &str) -> &'m Model {
    m.models
        .iter()
        .find(|x| x.table == table)
        .unwrap_or_else(|| panic!("no model for {table} in {m:#?}"))
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

// covers: R-0045, R-0046
#[test]
fn morm_admin_builds_morm_mgr_and_reads_every_crates_models() {
    let m = manifest(&root()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.format, morm_core::manifest::FORMAT);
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

    // The registered sql! query, with each parameter's number, kind, cast,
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
}

// covers: R-0045, R-0046
#[test]
fn the_app_built_as_an_app_carries_none_of_the_metadata() {
    let root = root();
    let target = target_directory(&root).unwrap();
    // The app and morm-mgr built as `cargo build --workspace` builds them:
    // no flag, whatever this test's environment holds.
    let plain = target.join("morm-mgr-plain");
    let status = Command::new(cargo())
        .args(["build", "-p", "morm-mgr-app", "-p", PACKAGE, "--target-dir"])
        .arg(&plain)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(status.success());
    let app = std::fs::read(plain.join("debug").join("morm-mgr-app")).unwrap();
    // The app's own SQL is there, so the search would find text it holds.
    assert!(contains(&app, "\"customer\""));
    for marker in ["MGRMARK", "inventory", "__MORM_META", "mgrmark_clients"] {
        assert!(!contains(&app, marker), "the app's binary holds {marker}");
    }
    // morm-mgr built without the flag registered nothing, and says so
    // rather than printing an empty manifest.
    let e = run(&plain.join("debug").join(PACKAGE))
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("morm-mgr: exit status: 1"), "{e}");

    // The control: the same app built with morm-mgr's flag does carry it,
    // so the search above would have found it.
    let app = build(&root, "morm-mgr-app", &target.join(PACKAGE)).unwrap();
    let app = std::fs::read(app).unwrap();
    assert!(contains(&app, "MGRMARK-shop-customer"));
    assert!(contains(&app, "inventory"));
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
    );
    assert_eq!(
        env(&cmd, "CARGO_ENCODED_RUSTFLAGS").unwrap(),
        "-Copt-level=1\x1f-g\x1f--cfg\x1fmorm_mgr"
    );
    assert_eq!(env(&cmd, "RUSTFLAGS"), None);
    let mut cmd = Command::new("cargo");
    add_cfg(&mut cmd, Some(OsStr::new("")), None);
    assert_eq!(
        env(&cmd, "CARGO_ENCODED_RUSTFLAGS").unwrap(),
        "--cfg\x1fmorm_mgr"
    );
    let mut cmd = Command::new("cargo");
    add_cfg(&mut cmd, None, Some(OsStr::new("-C target-cpu=native")));
    assert_eq!(
        env(&cmd, "RUSTFLAGS").unwrap(),
        "-C target-cpu=native --cfg morm_mgr"
    );
    let mut cmd = Command::new("cargo");
    add_cfg(&mut cmd, None, None);
    assert_eq!(cmd.get_envs().count(), 0);
    let args: Vec<_> = cmd.get_args().collect();
    assert_eq!(
        args,
        ["--config", "build.rustflags=[\"--cfg\", \"morm_mgr\"]"]
    );
}

// A project with no morm-mgr package: the error names the build that failed.
// covers: R-0045
#[test]
fn a_project_without_morm_mgr_is_an_error_naming_it() {
    let root = root();
    let target = target_directory(&root).unwrap().join("morm-mgr-missing");
    let e = build(&root, "no-such-package", &target)
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("building no-such-package with --cfg morm_mgr: exit status"),
        "{e}"
    );
}
