//! Step 31 on a real Postgres: the end-to-end check for `lint`. Each rule
//! fires on a fixture that breaks it and stays quiet on one that doesn't,
//! on definitions as the catalog reader reads them from the server, and
//! with a database's real sizes only tables big enough to matter keep
//! their statement findings (R-0619, R-0988).

mod common;

use common::{database, run};
use morm_migrate::lint::{self, Finding, OpFinding, Rule, Sizes, TableSize, Threshold};
use morm_migrate::schema::QualifiedName;
use morm_migrate::{diff, plan};

/// `[lint]`'s default bounds: 10,000 rows or 10 MiB.
fn threshold() -> Threshold {
    let t = Threshold::from(&morm_core::config::Config::default().lint);
    assert_eq!((t.rows, t.bytes), (10_000, 10 << 20));
    t
}

fn keys(findings: &[Finding]) -> Vec<String> {
    let mut keys: Vec<String> = findings.iter().map(Finding::key).collect();
    keys.sort();
    keys
}

/// Each schema rule's breaking fixtures, in `bad_*`, and fixtures that
/// keep it, in `good_*`.
const SCHEMA: &str = "
    CREATE TABLE parent (id bigint PRIMARY KEY, a int, b int, UNIQUE (a, b));
    CREATE TABLE bad (id bigint PRIMARY KEY, p bigint REFERENCES parent (id),
                      pa int, pb int, x int, y int, z int,
                      FOREIGN KEY (pa, pb) REFERENCES parent (a, b));
    CREATE INDEX bad_pa ON bad (pa);
    CREATE INDEX bad_x ON bad (x);
    CREATE INDEX bad_xy ON bad (x, y);
    CREATE INDEX bad_z_hash ON bad USING hash (z);
    CREATE INDEX bad_z ON bad (z);
    CREATE INDEX bad_id ON bad (id);
    CREATE INDEX bad_copy_a ON bad (y, z);
    CREATE INDEX bad_copy_b ON bad (y, z);
    CREATE TABLE good (id bigint PRIMARY KEY, p bigint REFERENCES parent (id),
                       q bigint REFERENCES parent (id), pa int, pb int, x int, y int,
                       w text, v int,
                       FOREIGN KEY (pa, pb) REFERENCES parent (a, b));
    CREATE INDEX good_p ON good (p DESC);
    CREATE INDEX good_q_hash ON good USING hash (q);
    CREATE INDEX good_pb_pa ON good (pb, pa, x);
    CREATE UNIQUE INDEX good_x ON good (x);
    CREATE INDEX good_xy ON good (x, y);
    CREATE INDEX good_y_part ON good (y) WHERE y > 0;
    CREATE INDEX good_yx ON good (y, x);
    CREATE INDEX good_w ON good (w text_pattern_ops);
    CREATE INDEX good_w_v ON good (w, v);
    CREATE INDEX good_lower ON good (lower(w));
    CREATE INDEX good_v_incl ON good (v) INCLUDE (w);
    CREATE INDEX good_v_w ON good (v, w);
    CREATE TABLE self_ref (id bigint PRIMARY KEY, up bigint REFERENCES self_ref (id),
                           UNIQUE (up, id));
    CREATE FUNCTION bad_definer(n int) RETURNS int LANGUAGE sql SECURITY DEFINER
        AS 'SELECT n';
    CREATE FUNCTION good_definer() RETURNS int LANGUAGE sql SECURITY DEFINER
        SET search_path = pg_catalog, pg_temp AS 'SELECT 1';
    CREATE FUNCTION good_invoker() RETURNS text LANGUAGE sql
        AS $$SELECT ' SECURITY DEFINER'$$;
    CREATE PROCEDURE bad_procedure() LANGUAGE sql SECURITY DEFINER AS 'SELECT 1';
    CREATE FUNCTION bad_stable() RETURNS int LANGUAGE sql STABLE SECURITY DEFINER
        AS 'SELECT 1';
    CREATE FUNCTION bad_strict(n int) RETURNS int LANGUAGE sql STRICT SECURITY DEFINER
        AS 'SELECT n';
    CREATE FUNCTION bad_full(n int) RETURNS int LANGUAGE sql IMMUTABLE PARALLEL SAFE
        STRICT SECURITY DEFINER LEAKPROOF COST 5 AS 'SELECT n';
    CREATE FUNCTION bad_other_setting() RETURNS int LANGUAGE sql STABLE SECURITY DEFINER
        SET work_mem = '64MB' AS 'SELECT 1';
    CREATE FUNCTION good_stable() RETURNS int LANGUAGE sql STABLE STRICT SECURITY DEFINER
        LEAKPROOF COST 5 SET search_path = pg_catalog, pg_temp AS 'SELECT 1';
";

// covers: R-0318, R-0110, R-0619
#[tokio::test]
async fn each_schema_rule_fires_on_its_fixture_and_stays_quiet_on_the_others() {
    let mut db = database(SCHEMA).await;
    let schema = db.read().await.unwrap();
    db.drop().await.unwrap();
    let findings = lint::schema(&schema);
    assert_eq!(
        keys(&findings),
        [
            "fk-without-index:public.bad(p)",
            "fk-without-index:public.bad(pa, pb)",
            "redundant-index:public.bad.bad_copy_b",
            "redundant-index:public.bad.bad_id",
            "redundant-index:public.bad.bad_x",
            "redundant-index:public.bad.bad_z_hash",
            "security-definer-search-path:public.bad_definer(n integer)",
            "security-definer-search-path:public.bad_full(n integer)",
            "security-definer-search-path:public.bad_other_setting()",
            "security-definer-search-path:public.bad_procedure()",
            "security-definer-search-path:public.bad_stable()",
            "security-definer-search-path:public.bad_strict(n integer)",
        ],
        "{findings:#?}"
    );
    // A schema finding is never filtered by size.
    assert!(findings.iter().all(|f| f.sized_by.is_none()));
    let id = findings
        .iter()
        .find(|f| f.subject == "public.bad.bad_id")
        .unwrap();
    assert!(
        id.message.contains("primary key bad_pkey"),
        "{}",
        id.message
    );
    let hash = findings
        .iter()
        .find(|f| f.subject == "public.bad.bad_z_hash")
        .unwrap();
    assert!(
        hash.message.contains("hash index bad_z_hash"),
        "{}",
        hash.message
    );
}

const BEFORE: &str = "
    CREATE TABLE big (id bigint PRIMARY KEY, n int, m int, t text);
    CREATE TABLE small (id bigint PRIMARY KEY, n int, m int, t text);
    INSERT INTO big SELECT g, g, g, 'x' FROM generate_series(1, 20000) g;
    INSERT INTO small SELECT g, g, g, 'x' FROM generate_series(1, 10) g;
";

const AFTER: &str = "
    CREATE TABLE big (id bigint PRIMARY KEY, n bigint, m int NOT NULL, extra int);
    CREATE TABLE small (id bigint PRIMARY KEY, n bigint, m int NOT NULL, extra int);
";

// covers: R-0619, R-0988
#[tokio::test]
async fn statement_findings_come_from_each_op_and_url_keeps_big_tables_only() {
    let before_db = database(BEFORE).await;
    // The planner's estimate, as a real database has it once analyzed.
    run(before_db.session().client(), "ANALYZE").await;
    let mut before_db = before_db;
    let before = before_db.read().await.unwrap();
    let sizes = Sizes::read(before_db.session().client()).await.unwrap();
    before_db.drop().await.unwrap();
    let mut after_db = database(AFTER).await;
    let after = after_db.read().await.unwrap();
    after_db.drop().await.unwrap();

    let big = QualifiedName::new("public", "big");
    let small = QualifiedName::new("public", "small");
    assert_eq!(sizes.get(&big).unwrap().rows, 20_000, "{sizes:?}");
    assert_eq!(sizes.matters(&small, threshold()), Some(false));
    assert_eq!(sizes.matters(&big, threshold()), Some(true));

    // One op declares a finding of its own, as a later op kind would.
    let mut ops = diff(&before, &after);
    let declared = ops
        .iter()
        .position(|op| op.name() == "add_column")
        .expect("the diff adds extra");
    let op = ops.remove(declared).with_finding(OpFinding {
        code: "test-declared",
        message: "declared by the op".into(),
    });
    ops.insert(declared, op);
    let plan = plan(ops);
    let findings = lint::statements(plan.ops());
    let all = keys(&findings);
    for table in ["big", "small"] {
        for key in [
            format!("table-rewrite:set_type public.{table}.n"),
            format!("table-scan:set_not_null public.{table}.m"),
            format!("data-loss:drop_column public.{table}.t"),
        ] {
            assert!(all.contains(&key), "{key} in {all:#?}");
        }
    }
    assert!(
        all.contains(&"test-declared:add_column public.big.extra".to_owned()),
        "{all:#?}"
    );
    // Adding a nullable column with no default is a catalog change only.
    assert!(
        findings
            .iter()
            .all(|f| f.rule != Rule::TableRewrite || !f.subject.starts_with("add_column")),
        "{findings:#?}"
    );
    let rewrite = findings
        .iter()
        .find(|f| f.key() == "table-rewrite:set_type public.big.n")
        .unwrap();
    assert!(
        rewrite.message.contains("ACCESS EXCLUSIVE"),
        "{}",
        rewrite.message
    );

    // --url: of the sized findings only the big table's stay, the declared
    // one with them; data lost is kept on every table.
    let kept = lint::by_size(
        findings.clone(),
        &sizes,
        threshold(),
        &before,
        &Default::default(),
    );
    assert!(kept.missing.is_empty());
    let kept = kept.findings;
    assert!(!kept.is_empty());
    assert!(
        kept.iter()
            .all(|f| f.sized_by.as_ref().is_none_or(|t| *t == big)),
        "{kept:#?}"
    );
    assert_eq!(
        kept.len(),
        findings
            .iter()
            .filter(|f| f.sized_by.as_ref().is_none_or(|t| *t == big))
            .count()
    );
    assert!(kept.iter().any(|f| f.rule == Rule::Op("test-declared")));
    let small_loss = "data-loss:drop_column public.small.t";
    assert!(kept.iter().any(|f| f.key() == small_loss), "{kept:#?}");
    let declared_small = lint::statements(
        [
            &morm_migrate::Op::new(morm_migrate::ops::OpKind::SetNotNull {
                table: small.clone(),
                column: "n".into(),
                from: false,
                to: true,
            })
            .with_finding(OpFinding {
                code: "test-declared",
                message: "declared".into(),
            }),
        ]
        .into_iter(),
    );
    assert!(
        lint::by_size(
            declared_small,
            &sizes,
            threshold(),
            &before,
            &Default::default()
        )
        .findings
        .is_empty()
    );
    // One past either bound matters. A table the database doesn't have
    // and the chain does is kept and named, since the database isn't at
    // the chain's state; one the chain doesn't have either is new, and
    // quiet.
    let mut by_bytes = Sizes::default();
    by_bytes.insert(
        small.clone(),
        TableSize {
            rows: 0,
            bytes: threshold().bytes,
        },
    );
    assert_eq!(by_bytes.matters(&small, threshold()), Some(true));
    assert_eq!(by_bytes.matters(&big, threshold()), None);
    let kept = lint::by_size(
        findings.clone(),
        &by_bytes,
        threshold(),
        &before,
        &Default::default(),
    );
    assert_eq!(kept.missing, std::slice::from_ref(&big));
    assert!(
        kept.findings
            .iter()
            .any(|f| f.key() == "table-rewrite:set_type public.big.n")
    );
    let kept = lint::by_size(
        findings,
        &by_bytes,
        threshold(),
        &morm_migrate::Schema::default(),
        &Default::default(),
    );
    assert!(kept.missing.is_empty());
    assert!(
        kept.findings
            .iter()
            .all(|f| f.sized_by.as_ref() != Some(&big)),
        "{:#?}",
        kept.findings
    );
}

// A table never vacuumed or analyzed is judged by its pages, not left at
// no rows, and a partitioned table counts every partition, analyzed or not.
// covers: R-0619
#[tokio::test]
async fn sizes_estimate_an_unanalyzed_table_from_its_pages() {
    let db = database(
        "CREATE TABLE fresh (id bigint PRIMARY KEY, n int) WITH (autovacuum_enabled = off);
         INSERT INTO fresh SELECT g, g FROM generate_series(1, 50000) g;
         CREATE TABLE p (id bigint, k int) PARTITION BY RANGE (k);
         CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (0) TO (100)
             WITH (autovacuum_enabled = off);
         CREATE TABLE p2 PARTITION OF p FOR VALUES FROM (100) TO (200)
             WITH (autovacuum_enabled = off);
         INSERT INTO p SELECT g, g % 200 FROM generate_series(1, 30000) g;
         ANALYZE p1;",
    )
    .await;
    let reltuples: Vec<f32> = db
        .session()
        .client()
        .query(
            "SELECT reltuples FROM pg_class WHERE relname IN ('fresh', 'p2') ORDER BY relname",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    let sizes = Sizes::read(db.session().client()).await.unwrap();
    db.drop().await.unwrap();
    // Neither has statistics yet.
    assert_eq!(reltuples, [-1.0, -1.0]);
    let fresh = QualifiedName::new("public", "fresh");
    let size = sizes.get(&fresh).unwrap();
    assert!(size.bytes < threshold().bytes, "{size:?}");
    assert!((45_000..=65_000).contains(&size.rows), "{size:?}");
    assert_eq!(sizes.matters(&fresh, threshold()), Some(true));
    let p = sizes.get(&QualifiedName::new("public", "p")).unwrap();
    assert!((27_000..=35_000).contains(&p.rows), "{p:?}");
}

// covers: R-0619
#[tokio::test]
async fn sizes_count_a_partitioned_table_by_its_partitions() {
    let db = database(
        "CREATE TABLE p (id bigint, k int) PARTITION BY RANGE (k);
         CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (0) TO (100);
         CREATE TABLE p2 PARTITION OF p FOR VALUES FROM (100) TO (200);
         CREATE MATERIALIZED VIEW mv AS SELECT 1 AS one;
         INSERT INTO p SELECT g, g % 200 FROM generate_series(1, 30000) g;
         ANALYZE;",
    )
    .await;
    let sizes = Sizes::read(db.session().client()).await.unwrap();
    db.drop().await.unwrap();
    let p = sizes.get(&QualifiedName::new("public", "p")).unwrap();
    assert_eq!(p.rows, 30_000);
    assert!(p.bytes > 0);
    // Each partition has its own size too, as the diff names it.
    let p1 = sizes.get(&QualifiedName::new("public", "p1")).unwrap();
    let p2 = sizes.get(&QualifiedName::new("public", "p2")).unwrap();
    assert_eq!(p1.rows + p2.rows, 30_000);
    assert_eq!(p1.bytes + p2.bytes, p.bytes);
    assert!(sizes.get(&QualifiedName::new("public", "mv")).is_some());
}

/// The chain's partitioned table: a small partition and a big one, the
/// big one's under a sub-partitioned partition.
const PARTITIONS: &str = "
    CREATE TABLE p (id bigint, k int) PARTITION BY RANGE (k);
    CREATE TABLE p_small PARTITION OF p FOR VALUES FROM (0) TO (100);
    CREATE TABLE p_mid PARTITION OF p FOR VALUES FROM (100) TO (300)
        PARTITION BY RANGE (k);
    CREATE TABLE p_big PARTITION OF p_mid FOR VALUES FROM (100) TO (300);
";

// With --url naming the chain's own database, a finding on a small
// partition is left out and one on a big partition kept, each by its own
// size, and no partition is named as missing.
// covers: R-0619
#[tokio::test]
async fn url_sizes_each_partition_by_its_own_size() {
    let mut before_db = database(&format!(
        "{PARTITIONS}
         INSERT INTO p SELECT g, 0 FROM generate_series(1, 50) g;
         INSERT INTO p SELECT g, 100 + g % 200 FROM generate_series(1, 20000) g;
         ANALYZE;"
    ))
    .await;
    let before = before_db.read().await.unwrap();
    let sizes = Sizes::read(before_db.session().client()).await.unwrap();
    before_db.drop().await.unwrap();
    let mut after_db = database(&format!(
        "{PARTITIONS}
         CREATE INDEX p_small_k ON p_small (k);
         CREATE INDEX p_big_k ON p_big (k);"
    ))
    .await;
    let after = after_db.read().await.unwrap();
    after_db.drop().await.unwrap();

    let name = |t: &str| QualifiedName::new("public", t);
    assert_eq!(sizes.get(&name("p_small")).unwrap().rows, 50, "{sizes:?}");
    assert_eq!(sizes.get(&name("p_big")).unwrap().rows, 20_000);
    assert_eq!(sizes.get(&name("p_mid")).unwrap().rows, 20_000);
    assert_eq!(sizes.get(&name("p")).unwrap().rows, 20_050);
    assert_eq!(sizes.matters(&name("p_small"), threshold()), Some(false));
    assert_eq!(sizes.matters(&name("p_big"), threshold()), Some(true));

    let plan = plan(diff(&before, &after));
    let findings = lint::statements(plan.ops());
    let all = keys(&findings);
    for table in ["p_small", "p_big"] {
        assert!(
            findings
                .iter()
                .any(|f| f.sized_by.as_ref() == Some(&name(table))),
            "{table} in {all:#?}"
        );
    }
    let kept = lint::by_size(findings, &sizes, threshold(), &before, &Default::default());
    assert!(kept.missing.is_empty(), "{:?}", kept.missing);
    assert!(
        kept.findings
            .iter()
            .any(|f| f.sized_by.as_ref() == Some(&name("p_big"))),
        "{:#?}",
        kept.findings
    );
    assert!(
        kept.findings
            .iter()
            .all(|f| f.sized_by.as_ref() != Some(&name("p_small"))),
        "{:#?}",
        kept.findings
    );
}
