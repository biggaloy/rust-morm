//! `mgr lint` end to end on a real Postgres (step 31's end-to-end check):
//! a migration chain made by hand, replayed on the scratch server; models
//! built there; and a live database reached by `--url`, with one big table
//! and one small, which gives only their sizes.

use morm_core::config::File;
use morm_core::meta::{ColumnMeta, IndexMeta, ModelMeta};
use morm_migrate::scratch::{ChainStep, StepKind};

use super::*;

const fn column(name: &'static str, sql_type: &'static str, nullable: bool) -> ColumnMeta {
    ColumnMeta {
        name,
        field: name,
        sql_type,
        nullable,
        default: None,
        identity: false,
        generated: None,
        was: &[],
        comment: None,
        labels: &[],
        secret: false,
        decimal: false,
    }
}

const fn secret(mut c: ColumnMeta) -> ColumnMeta {
    c.secret = true;
    c
}

const fn decimal(mut c: ColumnMeta) -> ColumnMeta {
    c.decimal = true;
    c
}

const fn index(name: &'static str, key: &'static str) -> IndexMeta {
    IndexMeta {
        name,
        key,
        unique: false,
        method: "btree",
        predicate: None,
        include: None,
        nulls_not_distinct: false,
    }
}

const COLUMNS: &[ColumnMeta] = &[column("id", "bigint", false), column("n", "bigint", true)];

const fn model(
    table: &'static str,
    columns: &'static [ColumnMeta],
    indexes: &'static [IndexMeta],
) -> ModelMeta {
    ModelMeta {
        rust_name: table,
        schema: None,
        table,
        columns,
        primary_key: &["id"],
        indexes,
        constraints: &[],
        was: &[],
        comment: None,
        extensions: &[],
        storage: None,
    }
}

const BIG: ModelMeta = model(
    "big",
    COLUMNS,
    &[index("big_n", "n"), index("big_n_id", "n, id")],
);
const SMALL: ModelMeta = model("small", COLUMNS, &[]);
/// R-0263's and R-0427's fixtures: each breaking column, and one beside it
/// that doesn't.
const ACCOUNT: ModelMeta = model(
    "account",
    &[
        column("id", "bigint", false),
        column("Password_Hash", "text", false),
        secret(column("api_token", "text", false)),
        column("note", "text", true),
        decimal(column("balance", "numeric", false)),
        decimal(column("history", "NUMERIC[]", true)),
        decimal(column("price", "numeric(20,4)", false)),
        column("exact", "numeric", false),
    ],
    &[],
);

/// The chain as the project's migrations built it: `n` still an integer,
/// so the pending migration's type change rewrites both tables.
fn chain() -> Vec<ChainMigration> {
    vec![ChainMigration {
        id: "0001_init".to_owned(),
        steps: vec![ChainStep::new(
            StepKind::Tx,
            "CREATE TABLE big (id bigint PRIMARY KEY, n integer);
             CREATE INDEX big_n ON big (n); CREATE INDEX big_n_id ON big (n, id);
             CREATE TABLE small (id bigint PRIMARY KEY, n integer, gone text);",
        )],
    }]
}

fn socket_url(name: &str) -> String {
    let e = morm_tests::endpoints();
    format!(
        "postgres://{}@{}:{}/{name}",
        e.user,
        e.socket.0.display().to_string().replace('/', "%2F"),
        e.socket.1
    )
}

fn config(lint: &str) -> Config {
    let text = format!(
        "[migrations]\nscratch_url = \"{}\"\n[lint]\n{lint}\n",
        socket_url("postgres")
    );
    let file = File {
        path: "morm.toml",
        text: &text,
    };
    morm_migrate::load_config_from(Some(file), &|_| None).unwrap()
}

fn keys(found: &[Finding]) -> Vec<String> {
    let mut keys: Vec<String> = found.iter().map(Finding::key).collect();
    keys.sort();
    keys
}

// covers: R-0619, R-0318, R-0956, R-0263, R-0427, R-1315
#[tokio::test]
async fn lint_reports_the_pending_migration_and_with_url_only_big_tables() {
    let manifest = Manifest::new("mgr", &[&BIG, &SMALL, &ACCOUNT], &[]);
    let model_findings = [
        "secret-name:public.account.Password_Hash",
        "unbounded-decimal:public.account.balance",
        "unbounded-decimal:public.account.history",
    ];

    // With no --url: every finding, the pending migration's statements on
    // both tables included.
    let linted = lint(&config(""), &manifest, &chain(), None).await.unwrap();
    assert!(linted.unused.is_empty() && linted.missing.is_empty());
    let mut expected: Vec<String> = model_findings.iter().map(|k| (*k).to_owned()).collect();
    expected.extend([
        "data-loss:drop_column public.small.gone".to_owned(),
        "redundant-index:public.big.big_n".to_owned(),
        "table-rewrite:set_type public.big.n".to_owned(),
        "table-rewrite:set_type public.small.n".to_owned(),
    ]);
    expected.sort();
    assert_eq!(keys(&linted.findings), expected, "{linted:#?}");

    // With an empty chain the models are all new: creating a table rewrites
    // nothing.
    let found = lint(&config(""), &manifest, &[], None)
        .await
        .unwrap()
        .findings;
    assert!(
        !found.iter().any(|f| f.rule == lint::Rule::TableRewrite),
        "{found:#?}"
    );

    // The live database --url names: only its sizes count, so its own
    // schema, here unlike the chain's, changes nothing.
    let scratch = Scratch::from_config(&config("")).unwrap();
    let live = scratch.create().await.unwrap();
    live.session()
        .client()
        .batch_execute(
            "CREATE TABLE big (id bigint PRIMARY KEY, n bigint, extra text);
             CREATE TABLE small (id bigint PRIMARY KEY);
             INSERT INTO big SELECT g, g FROM generate_series(1, 20000) g;
             INSERT INTO small VALUES (1);
             ANALYZE;",
        )
        .await
        .unwrap();
    let url = socket_url(live.name());
    let default = lint(&config(""), &manifest, &chain(), Some(&url)).await;
    // [lint]'s bounds, lowered so the small table matters too; and an
    // accepted finding with a key that matches none.
    let settings = "big_table_rows = 1\naccept = [\"redundant-index:public.big.big_n\", \
                    \"data-loss:drop_column public.gone.x\"]";
    let set = lint(&config(settings), &manifest, &chain(), Some(&url)).await;
    // The default bounds, and an accepted key for the small table's
    // rewrite: matched before the size filter, so it's used.
    let small_rewrite = "table-rewrite:set_type public.small.n";
    let settings = format!("accept = [\"{small_rewrite}\"]");
    let accepted_small = lint(&config(&settings), &manifest, &chain(), Some(&url)).await;
    // A database that isn't at the chain's state: it has neither table.
    let empty = scratch.create().await.unwrap();
    let empty_url = socket_url(empty.name());
    let not_there = lint(&config(""), &manifest, &chain(), Some(&empty_url)).await;
    empty.drop().await.unwrap();
    live.drop().await.unwrap();
    scratch.finish().await.unwrap();

    let linted = default.unwrap();
    assert!(linted.missing.is_empty());
    let keys_default = keys(&linted.findings);
    assert!(
        keys_default.contains(&"table-rewrite:set_type public.big.n".to_owned()),
        "{keys_default:#?}"
    );
    assert!(
        !keys_default.contains(&small_rewrite.to_owned()),
        "a small table's rewrite is left out: {keys_default:#?}"
    );
    // Data lost is reported whatever the table's size.
    assert!(
        keys_default.contains(&"data-loss:drop_column public.small.gone".to_owned()),
        "{keys_default:#?}"
    );
    for k in model_findings {
        assert!(keys_default.contains(&k.to_owned()), "{k}");
    }
    assert!(keys_default.contains(&"redundant-index:public.big.big_n".to_owned()));

    let linted = set.unwrap();
    let keys_set = keys(&linted.findings);
    assert!(
        keys_set.contains(&small_rewrite.to_owned()),
        "{keys_set:#?}"
    );
    assert!(
        !keys_set.contains(&"redundant-index:public.big.big_n".to_owned()),
        "{keys_set:#?}"
    );
    assert_eq!(linted.unused, ["data-loss:drop_column public.gone.x"]);
    assert_eq!(report(&linted), ExitCode::from(1));

    let linted = accepted_small.unwrap();
    assert!(linted.unused.is_empty(), "{linted:#?}");
    assert!(!keys(&linted.findings).contains(&small_rewrite.to_owned()));

    // Every table the chain has is missing there, so their findings are
    // kept, and named.
    let linted = not_there.unwrap();
    let big = QualifiedName::new("public", "big");
    let small = QualifiedName::new("public", "small");
    let mut missing = linted.missing.clone();
    missing.sort();
    assert_eq!(missing, [big, small], "{linted:#?}");
    let keys_missing = keys(&linted.findings);
    for k in ["table-rewrite:set_type public.big.n", small_rewrite] {
        assert!(
            keys_missing.contains(&k.to_owned()),
            "{k} in {keys_missing:#?}"
        );
    }

    let quiet = Linted {
        findings: Vec::new(),
        unused: vec!["x:y".to_owned()],
        missing: Vec::new(),
    };
    assert_eq!(report(&quiet), ExitCode::SUCCESS);
}

const fn was(mut c: ColumnMeta, old: &'static [&'static str]) -> ColumnMeta {
    c.was = old;
    c
}

const RENAMED: ModelMeta = model(
    "small",
    &[
        column("id", "bigint", false),
        was(column("total", "integer", true), &["n"]),
    ],
    &[],
);

// S32-9: the pending migration is planned as makemigrations plans it, so a
// column a `was` renames is linted as its rename, not as a drop and an add,
// which would report its data lost.
// covers: R-0619, R-0594
#[tokio::test]
async fn lint_plans_the_renames_was_answers() {
    let manifest = Manifest::new("mgr", &[&RENAMED], &[]);
    let chain = vec![ChainMigration {
        id: "0001_init".to_owned(),
        steps: vec![ChainStep::new(
            StepKind::Tx,
            "CREATE TABLE small (id bigint PRIMARY KEY, n integer);",
        )],
    }];
    let linted = lint(&config(""), &manifest, &chain, None).await.unwrap();
    // A rename takes its lock only briefly and rewrites nothing, so it has
    // no finding; planned as a drop and an add it had `data-loss`.
    assert_eq!(keys(&linted.findings), Vec::<String>::new());
    // The same models with no `was`: the rename is open, so it plans as
    // the diff has it.
    const PLAIN: ModelMeta = model(
        "small",
        &[
            column("id", "bigint", false),
            column("total", "integer", true),
        ],
        &[],
    );
    let manifest = Manifest::new("mgr", &[&PLAIN], &[]);
    let linted = lint(&config(""), &manifest, &chain, None).await.unwrap();
    assert_eq!(
        keys(&linted.findings),
        ["data-loss:drop_column public.small.n"]
    );
}

// S32-25: a table a `was` renames is sized by the name the chain and
// --url's database have, its old one, so a rewrite of it is reported when
// it's big there, left out when it's small, and kept, naming the old name,
// when that database lacks it; so with a column of it renamed too.
// covers: R-0619, R-0594
#[tokio::test]
async fn lint_sizes_a_table_a_was_renames_by_its_old_name() {
    const RENAMES: &[ColumnMeta] = &[
        column("id", "bigint", false),
        was(column("total", "bigint", true), &["n"]),
        column("k", "bigint", true),
    ];
    const EVENTS: ModelMeta = ModelMeta {
        was: &["big"],
        ..model("events", RENAMES, &[])
    };
    const NOTES: ModelMeta = ModelMeta {
        was: &["small"],
        ..model("notes", RENAMES, &[])
    };
    let manifest = Manifest::new("mgr", &[&EVENTS, &NOTES], &[]);
    let tables = "CREATE TABLE big (id bigint PRIMARY KEY, n integer, k integer);
         CREATE TABLE small (id bigint PRIMARY KEY, n integer, k integer);";
    let chain = vec![ChainMigration {
        id: "0001_init".to_owned(),
        steps: vec![ChainStep::new(StepKind::Tx, tables)],
    }];
    let events = [
        "table-rewrite:set_type public.events.k",
        "table-rewrite:set_type public.events.total",
    ];
    let notes = [
        "table-rewrite:set_type public.notes.k",
        "table-rewrite:set_type public.notes.total",
    ];
    let plain = lint(&config(""), &manifest, &chain, None).await.unwrap();
    assert_eq!(keys(&plain.findings), [events, notes].concat());

    let scratch = Scratch::from_config(&config("")).unwrap();
    let live = scratch.create().await.unwrap();
    let rows = "INSERT INTO big SELECT g, g, g FROM generate_series(1, 20000) g;
         INSERT INTO small VALUES (1, 1, 1); ANALYZE;";
    live.session()
        .client()
        .batch_execute(&format!("{tables} {rows}"))
        .await
        .unwrap();
    let url = socket_url(live.name());
    let sized = lint(&config(""), &manifest, &chain, Some(&url)).await;
    let empty = scratch.create().await.unwrap();
    let not_there = lint(
        &config(""),
        &manifest,
        &chain,
        Some(&socket_url(empty.name())),
    )
    .await;
    // Once the migration ran there, the tables have their new names.
    live.session()
        .client()
        .batch_execute("ALTER TABLE big RENAME TO events; ALTER TABLE small RENAME TO notes;")
        .await
        .unwrap();
    let after = lint(&config(""), &manifest, &chain, Some(&url)).await;
    empty.drop().await.unwrap();
    live.drop().await.unwrap();
    scratch.finish().await.unwrap();
    for linted in [sized.unwrap(), after.unwrap()] {
        assert!(linted.missing.is_empty(), "{linted:#?}");
        assert_eq!(keys(&linted.findings), events, "{linted:#?}");
    }
    let linted = not_there.unwrap();
    assert_eq!(keys(&linted.findings), [events, notes].concat());
    let mut missing = linted.missing.clone();
    missing.sort();
    assert_eq!(
        missing,
        [
            QualifiedName::new("public", "big"),
            QualifiedName::new("public", "small")
        ]
    );
}
