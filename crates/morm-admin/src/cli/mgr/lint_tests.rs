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
             CREATE TABLE small (id bigint PRIMARY KEY, n integer);",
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
        "secret-name:account.Password_Hash",
        "unbounded-decimal:account.balance",
        "unbounded-decimal:account.history",
    ];

    // With no --url: every finding, the pending migration's statements on
    // both tables included.
    let (found, unused) = lint(&config(""), &manifest, &chain(), None).await.unwrap();
    assert!(unused.is_empty());
    let mut expected: Vec<String> = model_findings.iter().map(|k| (*k).to_owned()).collect();
    expected.extend([
        "redundant-index:public.big.big_n".to_owned(),
        "table-rewrite:set_type public.big".to_owned(),
        "table-rewrite:set_type public.small".to_owned(),
    ]);
    expected.sort();
    assert_eq!(keys(&found), expected, "{found:#?}");

    // With an empty chain the models are all new: creating a table rewrites
    // nothing.
    let (found, _) = lint(&config(""), &manifest, &[], None).await.unwrap();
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
                    \"data-loss:drop_column public.gone\"]";
    let set = lint(&config(settings), &manifest, &chain(), Some(&url)).await;
    live.drop().await.unwrap();
    scratch.finish().await.unwrap();

    let (found, _) = default.unwrap();
    let keys_default = keys(&found);
    assert!(
        keys_default.contains(&"table-rewrite:set_type public.big".to_owned()),
        "{keys_default:#?}"
    );
    assert!(
        !keys_default.iter().any(|k| k.contains("public.small")),
        "a small table's statement findings are left out: {keys_default:#?}"
    );
    for k in model_findings {
        assert!(keys_default.contains(&k.to_owned()), "{k}");
    }
    assert!(keys_default.contains(&"redundant-index:public.big.big_n".to_owned()));

    let (found, unused) = set.unwrap();
    let keys_set = keys(&found);
    assert!(
        keys_set.contains(&"table-rewrite:set_type public.small".to_owned()),
        "{keys_set:#?}"
    );
    assert!(
        !keys_set.contains(&"redundant-index:public.big.big_n".to_owned()),
        "{keys_set:#?}"
    );
    assert_eq!(unused, ["data-loss:drop_column public.gone"]);

    assert_eq!(report(&found, &unused), ExitCode::from(1));
    assert_eq!(report(&[], &unused), ExitCode::SUCCESS);
}
