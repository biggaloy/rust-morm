//! `mgr lint` end to end on a real Postgres (step 31's end-to-end check):
//! models built on the scratch server, a live database reached by `--url`
//! with one big table and one small, and the findings the command gives.

use morm_core::config::File;
use morm_core::meta::{ColumnMeta, IndexMeta, ModelMeta};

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

const fn model(table: &'static str, indexes: &'static [IndexMeta]) -> ModelMeta {
    ModelMeta {
        rust_name: table,
        schema: None,
        table,
        columns: COLUMNS,
        primary_key: &["id"],
        indexes,
        constraints: &[],
        was: &[],
        comment: None,
        extensions: &[],
        storage: None,
    }
}

const BIG: ModelMeta = model("big", &[index("big_n", "n"), index("big_n_id", "n, id")]);
const SMALL: ModelMeta = model("small", &[]);

fn socket_url(name: &str) -> String {
    let e = morm_tests::endpoints();
    format!(
        "postgres://{}@{}:{}/{name}",
        e.user,
        e.socket.0.display().to_string().replace('/', "%2F"),
        e.socket.1
    )
}

// covers: R-0619, R-0318, R-0956
#[tokio::test]
async fn lint_reports_weak_schemas_and_with_url_only_big_tables() {
    let text = format!(
        "[migrations]\nscratch_url = \"{}\"\n",
        socket_url("postgres")
    );
    let file = File {
        path: "morm.toml",
        text: &text,
    };
    let config = morm_migrate::load_config_from(Some(file), &|_| None).unwrap();
    let manifest = Manifest::new("mgr", &[&BIG, &SMALL], &[]);

    // With no --url: the schema findings only.
    let found = lint(&config, &manifest, None).await.unwrap();
    let keys: Vec<String> = found.iter().map(Finding::key).collect();
    assert_eq!(keys, ["redundant-index:public.big.big_n"], "{found:#?}");

    // The live database: n is still an integer, so its type change rewrites
    // both tables; only big holds enough rows to matter.
    let scratch = Scratch::from_config(&config).unwrap();
    let live = scratch.create().await.unwrap();
    live.session()
        .client()
        .batch_execute(
            "CREATE TABLE big (id bigint PRIMARY KEY, n integer);
             CREATE INDEX big_n ON big (n); CREATE INDEX big_n_id ON big (n, id);
             CREATE TABLE small (id bigint PRIMARY KEY, n integer);
             INSERT INTO big SELECT g, g FROM generate_series(1, 20000) g;
             INSERT INTO small VALUES (1, 1);
             ANALYZE;",
        )
        .await
        .unwrap();
    let url = socket_url(live.name());
    let found = lint(&config, &manifest, Some(&url)).await;
    live.drop().await.unwrap();
    scratch.finish().await.unwrap();
    let found = found.unwrap();
    let keys: Vec<String> = found.iter().map(Finding::key).collect();
    assert!(
        keys.contains(&"redundant-index:public.big.big_n".to_owned()),
        "{keys:#?}"
    );
    assert!(
        keys.contains(&"table-rewrite:set_type public.big".to_owned()),
        "{keys:#?}"
    );
    assert!(
        !keys.iter().any(|k| k.contains("public.small")),
        "a small table's statement findings are left out: {keys:#?}"
    );
    assert_eq!(report(&found), ExitCode::from(1));
    assert_eq!(report(&[]), ExitCode::SUCCESS);
}
