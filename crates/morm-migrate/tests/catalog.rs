//! Step 29's catalog reader on a real Postgres: everything the plan manages
//! reads into the IR (R-0528, R-0546); what a child or a partition holds
//! from its parent reads once, on the parent (R-1174, T-0259); a
//! partition's key and identity (R-1183, R-1187, T-0265); enum labels read
//! inside a transaction after ADD VALUE, and a swap to the same labels shows
//! no drift (R-0986).

mod common;

use std::collections::BTreeSet;

use common::{database, major, run};
use morm_core::manifest::Manifest;
use morm_core::meta::{ColumnMeta, IndexMeta, ModelMeta};
use morm_migrate::schema::{
    ConstraintKind, Grantee, HeldKey, QualifiedName, RoutineKind, Schema, Table,
};

fn q(name: &str) -> QualifiedName {
    QualifiedName::new("public", name)
}

fn table<'s>(schema: &'s Schema, name: &str) -> &'s Table {
    schema
        .tables
        .get(&q(name))
        .unwrap_or_else(|| panic!("no table {name}"))
}

fn names<V>(map: &std::collections::BTreeMap<String, V>) -> BTreeSet<&str> {
    map.keys().map(String::as_str).collect()
}

fn set<'a>(items: &[&'a str]) -> BTreeSet<&'a str> {
    items.iter().copied().collect()
}

/// A grant as a tuple, since `Grant` can't be built outside the crate:
/// kind, schema, name, column, arguments, grantee, privilege, grantable.
type G = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Grantee,
    String,
    bool,
);

/// A grant on the object `parts` names: schema, then name, column and
/// arguments, each left out when empty or missing, but a routine's
/// arguments, which are empty for none.
fn g(kind: &str, parts: &[&str], grantee: Grantee, privilege: &str, grantable: bool) -> G {
    let part = |i: usize| {
        parts
            .get(i)
            .filter(|p| !p.is_empty())
            .map(|p| (*p).to_owned())
    };
    let arguments = if kind == "function" || kind == "procedure" {
        Some(parts.get(3).copied().unwrap_or_default().to_owned())
    } else {
        part(3)
    };
    (
        kind.to_owned(),
        parts[0].to_owned(),
        part(1),
        part(2),
        arguments,
        grantee,
        privilege.to_owned(),
        grantable,
    )
}

fn grant_set(s: &Schema) -> BTreeSet<G> {
    s.grants
        .iter()
        .map(|g| {
            (
                g.kind.clone(),
                g.schema.clone(),
                g.name.clone(),
                g.column.clone(),
                g.arguments.clone(),
                g.grantee.clone(),
                g.privilege.clone(),
                g.grantable,
            )
        })
        .collect()
}

const fn int(name: &'static str, nullable: bool) -> ColumnMeta {
    ColumnMeta {
        name,
        field: name,
        sql_type: "integer",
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

const fn model(
    table: &'static str,
    columns: &'static [ColumnMeta],
    primary_key: &'static [&'static str],
    indexes: &'static [IndexMeta],
) -> ModelMeta {
    ModelMeta {
        rust_name: table,
        schema: None,
        table,
        columns,
        primary_key,
        indexes,
        constraints: &[],
        was: &[],
        comment: None,
        extensions: &[],
        storage: None,
    }
}

/// The table scratch builds from `meta`, read back.
async fn from_model(meta: &'static ModelMeta) -> Table {
    let manifest = Manifest::new("/m", &[meta], &[]);
    let schema = common::scratch().models_schema(&manifest).await.unwrap();
    schema.tables.get(&q(meta.table)).unwrap().clone()
}

const TREES: &str = "
CREATE TABLE ref (id int PRIMARY KEY);
CREATE TABLE gp (id int NOT NULL, a int, r int,
  CONSTRAINT gp_pkey PRIMARY KEY (id),
  CONSTRAINT gp_a_check CHECK (a > 0),
  CONSTRAINT gp_ni CHECK (a < 100) NO INHERIT,
  CONSTRAINT gp_r_fkey FOREIGN KEY (r) REFERENCES ref (id),
  CONSTRAINT gp_a_key UNIQUE (a));
CREATE INDEX gp_r_ix ON gp (r);
CREATE TABLE other (b int CONSTRAINT other_b_check CHECK (b > 0));
CREATE TABLE ch (c int CONSTRAINT ch_c_check CHECK (c > 0)) INHERITS (gp, other);
CREATE INDEX ch_c_ix ON ch (c);
ALTER TABLE ch ADD CONSTRAINT ch_pkey PRIMARY KEY (id);
CREATE TABLE gc () INHERITS (ch);
CREATE TABLE pt (id int NOT NULL, k int NOT NULL, v int, r int,
  CONSTRAINT pt_pkey PRIMARY KEY (id, k),
  CONSTRAINT pt_v_check CHECK (v > 0),
  CONSTRAINT pt_r_fkey FOREIGN KEY (r) REFERENCES ref (id),
  CONSTRAINT pt_v_key UNIQUE (v, k)) PARTITION BY LIST (k);
CREATE INDEX pt_v_ix ON pt (v);
CREATE TABLE p1 PARTITION OF pt FOR VALUES IN (1);
CREATE TABLE p2 (id int NOT NULL, k int NOT NULL, v int, r int,
  CONSTRAINT p2_pkey PRIMARY KEY (id, k),
  CONSTRAINT pt_v_check CHECK (v > 0),
  CONSTRAINT p2_r_fkey FOREIGN KEY (r) REFERENCES ref (id),
  CONSTRAINT p2_own CHECK (id > 0));
CREATE INDEX p2_v_ix ON p2 (v);
CREATE INDEX p2_own_ix ON p2 (id);
ALTER TABLE pt ATTACH PARTITION p2 FOR VALUES IN (2);
CREATE TABLE p3 PARTITION OF pt FOR VALUES IN (3) PARTITION BY LIST (k);
CREATE TABLE p3a PARTITION OF p3 FOR VALUES IN (3);
CREATE TABLE refr (x int, k int,
  CONSTRAINT refr_x_fkey FOREIGN KEY (x, k) REFERENCES pt (id, k));
";

fn held(name: &str, parent: &str, parent_key: &str) -> Option<HeldKey> {
    Some(HeldKey::new(name, &["id", "k"], q(parent), parent_key))
}

// covers: T-0259, R-1174, R-1183
#[tokio::test]
async fn what_a_child_or_a_partition_holds_reads_once_on_its_parent() {
    let mut db = database(TREES).await;
    let s = db.read().await.unwrap();
    let pg = major(db.session().client()).await;

    // The inheritance tree: each object once, on the table it was made on.
    let gp = table(&s, "gp");
    assert_eq!(gp.primary_key.as_ref().unwrap().name, "gp_pkey");
    assert_eq!(
        names(&gp.constraints),
        set(&["gp_a_check", "gp_ni", "gp_r_fkey", "gp_a_key"])
    );
    assert_eq!(names(&gp.indexes), set(&["gp_r_ix"]));
    let ch = table(&s, "ch");
    assert_eq!(names(&ch.constraints), set(&["ch_c_check"]), "{ch:#?}");
    assert_eq!(names(&ch.indexes), set(&["ch_c_ix"]));
    // An inheritance child's key is its own.
    assert_eq!(ch.primary_key.as_ref().unwrap().name, "ch_pkey");
    assert_eq!(ch.held_key, None);
    let gc = table(&s, "gc");
    assert!(gc.constraints.is_empty(), "{gc:#?}");
    assert!(gc.indexes.is_empty() && gc.primary_key.is_none() && gc.held_key.is_none());
    assert!(table(&s, "other").constraints.contains_key("other_b_check"));
    // Every column a child has, inherited or not, with the same nullability
    // on every version, and no NOT NULL object anywhere.
    assert_eq!(names(&gc.columns), set(&["id", "a", "r", "b", "c"]));
    for t in ["gp", "ch", "gc", "pt", "p1", "p2", "p3", "p3a"] {
        let t = table(&s, t);
        assert!(t.columns["id"].not_null);
        assert!(
            t.constraints.keys().all(|n| !n.ends_with("_not_null")),
            "{t:#?}"
        );
    }
    assert!(!gc.columns["a"].not_null);

    // The partitioned table: its objects once, on it.
    let pt = table(&s, "pt");
    assert_eq!(pt.primary_key.as_ref().unwrap().columns, ["id", "k"]);
    assert_eq!(
        names(&pt.constraints),
        set(&["pt_v_check", "pt_r_fkey", "pt_v_key"])
    );
    assert_eq!(names(&pt.indexes), set(&["pt_v_ix"]));
    assert_eq!(
        pt.indexes["pt_v_ix"].definition,
        "CREATE INDEX pt_v_ix ON public.pt USING btree (v)"
    );
    // Partitions: none of the parent's, each one's own, and the key held.
    let p1 = table(&s, "p1");
    assert!(
        p1.constraints.is_empty() && p1.indexes.is_empty(),
        "{p1:#?}"
    );
    assert_eq!(p1.primary_key, None);
    assert_eq!(p1.held_key, held("p1_pkey", "pt", "pt_pkey"));
    let p2 = table(&s, "p2");
    assert_eq!(names(&p2.constraints), set(&["p2_own"]), "{p2:#?}");
    assert_eq!(names(&p2.indexes), set(&["p2_own_ix"]));
    assert_eq!(p2.held_key, held("p2_pkey", "pt", "pt_pkey"));
    let p3 = table(&s, "p3");
    assert!(p3.constraints.is_empty() && p3.indexes.is_empty());
    assert_eq!(p3.held_key, held("p3_pkey", "pt", "pt_pkey"));
    // A partition of a partition holds its own parent's key.
    assert_eq!(table(&s, "p3a").held_key, held("p3a_pkey", "p3", "p3_pkey"));
    // The referencing table has one foreign key.
    assert_eq!(names(&table(&s, "refr").constraints), set(&["refr_x_fkey"]));
    if pg >= 18 {
        // Postgres 18 keeps NOT NULL rows, which the reader never reads.
        let n: i64 = db
            .session()
            .client()
            .query_one(
                "SELECT count(*) FROM pg_constraint WHERE contype = 'n'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert!(n > 0);
    }

    // Each index on the partitioned table reads as scratch builds it from
    // its model, on a plain table.
    static PT_COLUMNS: [ColumnMeta; 4] = [
        int("id", false),
        int("k", false),
        int("v", true),
        int("r", true),
    ];
    static PT_INDEX: [IndexMeta; 1] = [IndexMeta {
        name: "pt_v_ix",
        key: "v",
        unique: false,
        method: "btree",
        predicate: None,
        include: None,
        nulls_not_distinct: false,
    }];
    static PT: ModelMeta = model("pt", &PT_COLUMNS, &[], &PT_INDEX);
    assert_eq!(from_model(&PT).await.indexes, pt.indexes);

    // A partition's model with pk on the parent's key columns under
    // <partition>_pkey matches, and so does one with no pk; one whose pk
    // names other columns doesn't.
    static P1_KEY: ModelMeta = model("p1", &PT_COLUMNS, &["id", "k"], &[]);
    static P1_NONE: ModelMeta = model("p1", &PT_COLUMNS, &[], &[]);
    static P1_OTHER: ModelMeta = model("p1", &PT_COLUMNS, &["id"], &[]);
    static P1_ORDER: ModelMeta = model("p1", &PT_COLUMNS, &["k", "id"], &[]);
    assert!(p1.matches(&from_model(&P1_KEY).await));
    assert!(p1.matches(&from_model(&P1_NONE).await));
    assert!(!p1.matches(&from_model(&P1_OTHER).await));
    assert!(!p1.matches(&from_model(&P1_ORDER).await));
    // An inheritance child's key is compared as its own.
    static CH_COLUMNS: [ColumnMeta; 5] = [
        int("id", false),
        int("a", true),
        int("r", true),
        int("b", true),
        int("c", true),
    ];
    static CH_NONE: ModelMeta = model("ch", &CH_COLUMNS, &[], &[]);
    assert!(!ch.key_matches(from_model(&CH_NONE).await.primary_key.as_ref()));

    // After DETACH PARTITION and NO INHERIT, what each table held is its own.
    run(
        db.session().client(),
        "ALTER TABLE pt DETACH PARTITION p2; ALTER TABLE ch NO INHERIT gp;",
    )
    .await;
    let s = db.read().await.unwrap();
    let p2 = table(&s, "p2");
    assert_eq!(p2.held_key, None);
    assert_eq!(p2.primary_key.as_ref().unwrap().name, "p2_pkey");
    let kinds: Vec<ConstraintKind> = p2.constraints.values().map(|c| c.kind).collect();
    assert!(p2.constraints.contains_key("pt_v_check") && p2.constraints.contains_key("p2_own"));
    assert!(p2.constraints.contains_key("p2_r_fkey"), "{p2:#?}");
    assert_eq!(
        kinds
            .iter()
            .filter(|k| **k == ConstraintKind::Unique)
            .count(),
        1
    );
    assert_eq!(names(&p2.indexes), set(&["p2_own_ix", "p2_v_ix"]));
    let ch = table(&s, "ch");
    assert_eq!(
        names(&ch.constraints),
        set(&["ch_c_check", "gp_a_check"]),
        "{ch:#?}"
    );
    db.drop().await.unwrap();
}

const IDENTITY: &str = "
CREATE TABLE it (id int GENERATED BY DEFAULT AS IDENTITY, k int NOT NULL,
  PRIMARY KEY (id, k)) PARTITION BY LIST (k);
CREATE TABLE i1 PARTITION OF it FOR VALUES IN (1);
CREATE TABLE i2 (id int NOT NULL, k int NOT NULL);
ALTER TABLE it ATTACH PARTITION i2 FOR VALUES IN (2);
CREATE TABLE i3 PARTITION OF it FOR VALUES IN (3) PARTITION BY LIST (id);
CREATE TABLE i3a PARTITION OF i3 FOR VALUES IN (1);
CREATE TABLE jt (id int NOT NULL, k int NOT NULL) PARTITION BY LIST (k);
CREATE TABLE j1 PARTITION OF jt FOR VALUES IN (1);
CREATE TABLE j2 PARTITION OF jt FOR VALUES IN (2);
ALTER TABLE jt ALTER COLUMN id ADD GENERATED BY DEFAULT AS IDENTITY;
";

// covers: T-0265, R-1187
#[tokio::test]
async fn a_partitions_identity_is_its_parents() {
    let mut db = database(IDENTITY).await;
    let s = db.read().await.unwrap();
    for parent in ["it", "jt"] {
        let identity = table(&s, parent).columns["id"].identity.as_ref();
        assert!(identity.is_some_and(|i| !i.always), "{parent}");
    }
    for partition in ["i1", "i2", "i3", "i3a", "j1", "j2"] {
        assert_eq!(
            table(&s, partition).columns["id"].identity,
            None,
            "{partition}"
        );
    }
    // A partition's model on base = "bare", pk on the parent's key columns,
    // and no identity matches what the reader reads.
    static I_COLUMNS: [ColumnMeta; 2] = [int("id", false), int("k", false)];
    static I1: ModelMeta = model("i1", &I_COLUMNS, &["id", "k"], &[]);
    assert!(table(&s, "i1").matches(&from_model(&I1).await));
    // After DETACH PARTITION the detached table's column has no identity.
    run(db.session().client(), "ALTER TABLE it DETACH PARTITION i1").await;
    let s = db.read().await.unwrap();
    assert_eq!(table(&s, "i1").columns["id"].identity, None);
    assert!(table(&s, "it").columns["id"].identity.is_some());
    db.drop().await.unwrap();
}

// covers: R-0986
#[tokio::test]
async fn enum_labels_read_inside_a_transaction_after_add_value_and_a_swap_shows_no_drift() {
    let mut db = database(
        "CREATE TYPE st AS ENUM ('a', 'b');
         CREATE TABLE t (s st NOT NULL DEFAULT 'a');",
    )
    .await;
    let before = db.read().await.unwrap();
    assert_eq!(before.enums[&q("st")].labels, ["a", "b"]);
    {
        let client = db.session_mut().client_mut();
        let mut tx = client.transaction().await.unwrap();
        tx.batch_execute("ALTER TYPE st ADD VALUE 'c'")
            .await
            .unwrap();
        // enum_range fails here, so the reader can't use it.
        let sp = tx.savepoint("s").await.unwrap();
        let e = sp
            .query("SELECT enum_range(NULL::st)", &[])
            .await
            .unwrap_err();
        assert!(
            e.as_db_error().unwrap().message().contains("unsafe use"),
            "{e:?}"
        );
        sp.rollback().await.unwrap();
        let inside = morm_migrate::catalog::read_in(&tx).await.unwrap();
        assert_eq!(inside.enums[&q("st")].labels, ["a", "b", "c"]);
        // The transaction's search_path is as it was.
        let path: String = tx.query_one("SHOW search_path", &[]).await.unwrap().get(0);
        assert_eq!(path, "public");
        tx.rollback().await.unwrap();
    }
    // A swap to the same labels: the old type kept under a retired name, a
    // new type with the same labels, the column moved to it.
    run(
        db.session().client(),
        "ALTER TYPE st RENAME TO _morm_retired_st;
         CREATE TYPE st AS ENUM ('a', 'b');
         ALTER TABLE t ALTER COLUMN s DROP DEFAULT,
           ALTER COLUMN s TYPE st USING s::text::st,
           ALTER COLUMN s SET DEFAULT 'a';
         DROP TYPE _morm_retired_st;",
    )
    .await;
    let after = db.read().await.unwrap();
    assert_eq!(after, before, "no drift");
    db.drop().await.unwrap();
}

const EVERYTHING: &str = r#"
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'morm_s29_reader') THEN
    CREATE ROLE morm_s29_reader;
  END IF;
END $$;
CREATE EXTENSION pg_trgm;
CREATE SCHEMA app;
COMMENT ON SCHEMA app IS 'the app';
CREATE TYPE app.mood AS ENUM ('sad', 'ok', 'happy');
COMMENT ON TYPE app.mood IS 'how it feels';
CREATE DOMAIN app.posint AS integer NOT NULL DEFAULT 1 CONSTRAINT posint_check CHECK (VALUE > 0);
CREATE DOMAIN app.code AS text COLLATE "C";
CREATE TYPE app.pair AS (x integer, y text COLLATE "C");
CREATE SEQUENCE app.counter AS integer START 10 INCREMENT 5 MINVALUE 10 MAXVALUE 1000 CACHE 2 CYCLE;
CREATE TABLE app.item (
  id bigint GENERATED ALWAYS AS IDENTITY (START WITH 100 INCREMENT BY 2),
  name text COLLATE "C" NOT NULL DEFAULT 'x',
  qty app.posint,
  mood app.mood,
  pair app.pair,
  twice integer GENERATED ALWAYS AS (qty * 2) STORED,
  seq integer DEFAULT nextval('app.counter'),
  parent bigint,
  CONSTRAINT item_pkey PRIMARY KEY (id),
  CONSTRAINT item_name_key UNIQUE (name) DEFERRABLE INITIALLY DEFERRED,
  CONSTRAINT item_parent_fkey FOREIGN KEY (parent) REFERENCES app.item (id) DEFERRABLE
) WITH (fillfactor = 90);
ALTER SEQUENCE app.counter OWNED BY app.item.seq;
ALTER TABLE app.item ADD CONSTRAINT item_qty_check CHECK (qty < 1000) NOT VALID;
ALTER TABLE app.item ADD CONSTRAINT item_ex EXCLUDE USING btree (seq WITH =);
CREATE INDEX item_name_trgm ON app.item USING gin (name gin_trgm_ops) WHERE qty > 1;
COMMENT ON TABLE app.item IS 'an item';
COMMENT ON COLUMN app.item.name IS 'its name';
COMMENT ON CONSTRAINT item_qty_check ON app.item IS 'small';
COMMENT ON INDEX app.item_name_trgm IS 'search';
ALTER TABLE app.item ENABLE ROW LEVEL SECURITY;
ALTER TABLE app.item FORCE ROW LEVEL SECURITY;
CREATE POLICY item_read ON app.item AS RESTRICTIVE FOR SELECT TO morm_s29_reader USING (qty > 0);
CREATE POLICY item_all ON app.item USING (true) WITH CHECK (qty > 0);
CREATE VIEW app.big WITH (security_barrier = true) AS SELECT id, name FROM app.item WHERE qty > 10;
COMMENT ON VIEW app.big IS 'big ones';
CREATE MATERIALIZED VIEW app.totals AS SELECT mood, count(*) AS n FROM app.item GROUP BY mood;
CREATE UNIQUE INDEX totals_mood ON app.totals (mood);
CREATE FUNCTION app.double(a integer) RETURNS integer LANGUAGE sql IMMUTABLE AS 'SELECT a * 2';
CREATE FUNCTION app.double(a bigint) RETURNS bigint LANGUAGE sql IMMUTABLE AS 'SELECT a * 2';
CREATE PROCEDURE app.reset() LANGUAGE sql AS 'DELETE FROM app.item';
CREATE FUNCTION app.touch() RETURNS trigger LANGUAGE plpgsql AS $f$ BEGIN RETURN NEW; END $f$;
CREATE TRIGGER item_touch BEFORE UPDATE ON app.item FOR EACH ROW EXECUTE FUNCTION app.touch();
ALTER TABLE app.item DISABLE TRIGGER item_touch;
COMMENT ON TRIGGER item_touch ON app.item IS 'touches';
GRANT USAGE ON SCHEMA app TO morm_s29_reader;
GRANT SELECT ON app.item TO morm_s29_reader WITH GRANT OPTION;
GRANT UPDATE (name) ON app.item TO morm_s29_reader;
GRANT SELECT ON app.big TO PUBLIC;
GRANT USAGE ON SEQUENCE app.counter TO morm_s29_reader;
REVOKE EXECUTE ON FUNCTION app.double(integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.double(integer) TO morm_s29_reader;
GRANT USAGE ON TYPE app.mood TO morm_s29_reader;
"#;

// covers: R-0528, R-0546
#[tokio::test]
async fn everything_the_plan_manages_reads_into_the_ir() {
    let mut db = database(EVERYTHING).await;
    let s = db.read().await.unwrap();
    let app = |n: &str| QualifiedName::new("app", n);

    assert_eq!(s.schemas["app"].comment.as_deref(), Some("the app"));
    assert!(s.schemas.contains_key("public"));
    assert_eq!(s.extensions["pg_trgm"].schema, "public");
    // An extension's own objects aren't read as the app's.
    assert!(s.routines.keys().all(|r| r.name != "similarity"));
    let mood = &s.enums[&app("mood")];
    assert_eq!(mood.labels, ["sad", "ok", "happy"]);
    assert_eq!(mood.comment.as_deref(), Some("how it feels"));
    let posint = &s.domains[&app("posint")];
    assert_eq!(posint.base_type, "integer");
    assert!(posint.not_null);
    assert_eq!(posint.default.as_deref(), Some("1"));
    assert_eq!(
        posint.checks["posint_check"], "CHECK ((VALUE > 0))",
        "{posint:#?}"
    );
    assert_eq!(
        s.domains[&app("code")].collation.as_deref(),
        Some("pg_catalog.\"C\"")
    );
    let pair = &s.composites[&app("pair")];
    assert_eq!(pair.attributes.len(), 2);
    assert_eq!(pair.attributes[0].name, "x");
    assert_eq!(
        pair.attributes[1].collation.as_deref(),
        Some("pg_catalog.\"C\"")
    );
    let counter = &s.sequences[&app("counter")];
    assert_eq!(counter.options.type_name, "integer");
    assert_eq!(
        (
            counter.options.start,
            counter.options.increment,
            counter.options.max
        ),
        (10, 5, 1000)
    );
    assert!(counter.options.cycle);
    assert_eq!(counter.owned_by, Some((app("item"), "seq".to_owned())));
    // The identity column's sequence is part of the column.
    assert_eq!(s.sequences.len(), 1, "{:#?}", s.sequences);

    let item = &s.tables[&app("item")];
    let id = &item.columns["id"];
    let identity = id.identity.as_ref().unwrap();
    assert!(identity.always);
    assert_eq!(
        (identity.options.start, identity.options.increment),
        (100, 2)
    );
    assert_eq!(identity.options.type_name, "bigint");
    let name = &item.columns["name"];
    assert_eq!(name.collation.as_deref(), Some("pg_catalog.\"C\""));
    assert!(name.not_null);
    assert_eq!(name.default.as_deref(), Some("'x'::text"));
    assert_eq!(name.comment.as_deref(), Some("its name"));
    assert_eq!(item.columns["qty"].type_name, "app.posint");
    assert_eq!(item.columns["mood"].type_name, "app.mood");
    let twice = item.columns["twice"].generated.as_ref().unwrap();
    assert!(twice.stored);
    assert_eq!(twice.expression, "((qty)::integer * 2)");
    assert_eq!(item.columns["twice"].default, None);
    assert_eq!(
        item.columns["seq"].default.as_deref(),
        Some("nextval('app.counter'::regclass)")
    );
    let pk = item.primary_key.as_ref().unwrap();
    assert_eq!(
        (pk.name.as_str(), pk.columns.as_slice()),
        ("item_pkey", &["id".to_owned()][..])
    );
    let unique = &item.constraints["item_name_key"];
    assert_eq!(unique.kind, ConstraintKind::Unique);
    assert!(unique.deferrable && unique.deferred);
    let fk = &item.constraints["item_parent_fkey"];
    assert_eq!(fk.kind, ConstraintKind::ForeignKey);
    assert!(fk.deferrable && !fk.deferred);
    assert!(
        fk.definition.contains("REFERENCES app.item(id)"),
        "{}",
        fk.definition
    );
    let check = &item.constraints["item_qty_check"];
    assert_eq!(check.kind, ConstraintKind::Check);
    assert!(!check.validated);
    assert_eq!(check.comment.as_deref(), Some("small"));
    assert_eq!(item.constraints["item_ex"].kind, ConstraintKind::Exclude);
    // Indexes backing constraints are the constraints'.
    assert_eq!(names(&item.indexes), set(&["item_name_trgm"]));
    let trgm = &item.indexes["item_name_trgm"];
    assert!(
        trgm.definition.starts_with(
            "CREATE INDEX item_name_trgm ON app.item USING gin (name public.gin_trgm_ops)"
        ),
        "{}",
        trgm.definition
    );
    assert_eq!(trgm.comment.as_deref(), Some("search"));
    assert_eq!(item.options, ["fillfactor=90"]);
    assert!(item.row_security && item.force_row_security);
    assert_eq!(item.comment.as_deref(), Some("an item"));

    let big = &s.views[&app("big")];
    assert!(
        big.definition.contains("FROM app.item"),
        "{}",
        big.definition
    );
    assert_eq!(big.options, ["security_barrier=true"]);
    assert_eq!(big.comment.as_deref(), Some("big ones"));
    let totals = &s.materialized_views[&app("totals")];
    assert!(totals.definition.contains("count(*)"));
    assert_eq!(names(&totals.indexes), set(&["totals_mood"]));

    let doubles: Vec<_> = s.routines.keys().filter(|r| r.name == "double").collect();
    assert_eq!(doubles.len(), 2);
    assert_eq!(doubles[0].arguments, "a bigint");
    let reset = s
        .routines
        .iter()
        .find(|(r, _)| r.name == "reset")
        .unwrap()
        .1;
    assert_eq!(reset.kind, RoutineKind::Procedure);
    assert!(
        reset
            .definition
            .starts_with("CREATE OR REPLACE PROCEDURE app.reset()")
    );

    let (on, touch) = s.triggers.iter().next().unwrap();
    assert_eq!(
        (on.relation.clone(), on.name.as_str()),
        (app("item"), "item_touch")
    );
    assert!(touch.definition.contains("EXECUTE FUNCTION app.touch()"));
    assert_eq!(touch.enabled, 'D');
    assert_eq!(touch.comment.as_deref(), Some("touches"));
    assert_eq!(s.triggers.len(), 1);

    let read = s
        .policies
        .iter()
        .find(|(k, _)| k.name == "item_read")
        .unwrap()
        .1;
    assert!(!read.permissive);
    assert_eq!(read.command, "SELECT");
    assert_eq!(read.roles, ["morm_s29_reader"]);
    assert_eq!(read.using.as_deref(), Some("((qty)::integer > 0)"));
    let all = s
        .policies
        .iter()
        .find(|(k, _)| k.name == "item_all")
        .unwrap()
        .1;
    assert_eq!(
        (all.command.as_str(), all.roles.as_slice()),
        ("ALL", &["public".to_owned()][..])
    );
    assert_eq!(all.with_check.as_deref(), Some("((qty)::integer > 0)"));

    let grants = grant_set(&s);
    let reader = || Grantee::Role("morm_s29_reader".to_owned());
    for expected in [
        g("schema", &["app"], reader(), "USAGE", false),
        g("table", &["app", "item"], reader(), "SELECT", true),
        g(
            "column",
            &["app", "item", "name"],
            reader(),
            "UPDATE",
            false,
        ),
        g("view", &["app", "big"], Grantee::Public, "SELECT", false),
        g("sequence", &["app", "counter"], reader(), "USAGE", false),
        g(
            "function",
            &["app", "double", "", "a integer"],
            reader(),
            "EXECUTE",
            false,
        ),
        g("type", &["app", "mood"], reader(), "USAGE", false),
        // The default ACL, filled in: PUBLIC runs a function and uses a type
        // no one granted or revoked anything on.
        g(
            "function",
            &["app", "double", "", "a bigint"],
            Grantee::Public,
            "EXECUTE",
            false,
        ),
        g("type", &["app", "posint"], Grantee::Public, "USAGE", false),
        // The owner's own entries, by no name.
        g("table", &["app", "item"], Grantee::Owner, "DELETE", false),
        g("schema", &["app"], Grantee::Owner, "CREATE", false),
    ] {
        assert!(grants.contains(&expected), "{expected:?} in {grants:#?}");
    }
    // The owner is never named; the revoked PUBLIC one is gone.
    let owner: String = db
        .session()
        .client()
        .query_one("SELECT current_user::text", &[])
        .await
        .unwrap()
        .get(0);
    assert!(
        s.grants
            .iter()
            .all(|g| g.grantee != Grantee::Role(owner.clone())),
        "{grants:#?}"
    );
    assert!(!grants.contains(&g(
        "function",
        &["app", "double", "", "a integer"],
        Grantee::Public,
        "EXECUTE",
        false
    )));
    let item = s
        .grants
        .iter()
        .find(|g| g.kind == "column")
        .unwrap()
        .object_sql();
    assert_eq!(item, "\"app\".\"item\"");

    // Read twice, it reads the same; and the connection's search_path is
    // as it was.
    assert_eq!(db.read().await.unwrap(), s);
    db.drop().await.unwrap();
}

/// What `sql` reads as, in a fresh database.
async fn read(sql: &str) -> Schema {
    let mut db = database(sql).await;
    let s = db.read().await.unwrap();
    db.drop().await.unwrap();
    s
}

// covers: R-0528, R-0546
#[tokio::test]
async fn a_revoke_from_public_or_from_the_owner_reads_differently_from_the_default_acl() {
    const BASE: &str = "CREATE FUNCTION f() RETURNS int LANGUAGE sql AS 'SELECT 1';
         CREATE TYPE e AS ENUM ('a');
         CREATE TABLE t (a int);";
    let default = read(BASE).await;
    // The default ACL reads as what it holds.
    let grants = grant_set(&default);
    assert!(grants.contains(&g(
        "function",
        &["public", "f", "", ""],
        Grantee::Public,
        "EXECUTE",
        false
    )));
    assert!(grants.contains(&g(
        "type",
        &["public", "e"],
        Grantee::Public,
        "USAGE",
        false
    )));
    assert!(grants.contains(&g(
        "function",
        &["public", "f", "", ""],
        Grantee::Owner,
        "EXECUTE",
        false
    )));
    assert!(grants.contains(&g(
        "table",
        &["public", "t"],
        Grantee::Owner,
        "SELECT",
        false
    )));
    // Each revoke alone reads differently from the default.
    for revoke in [
        "REVOKE EXECUTE ON FUNCTION f() FROM PUBLIC",
        "REVOKE USAGE ON TYPE e FROM PUBLIC",
        "REVOKE SELECT ON t FROM CURRENT_USER",
        "REVOKE ALL ON t FROM CURRENT_USER",
    ] {
        let revoked = read(&format!("{BASE} {revoke};")).await;
        assert_ne!(revoked, default, "{revoke}");
        assert!(!revoked.matches(&default), "{revoke}");
        assert_ne!(revoked.grants, default.grants, "{revoke}");
    }
    // A grant and its revoke read as the default again, though the ACL is
    // no longer null.
    let back = read(&format!(
        "{BASE} REVOKE EXECUTE ON FUNCTION f() FROM PUBLIC;
         GRANT EXECUTE ON FUNCTION f() TO PUBLIC;"
    ))
    .await;
    assert_eq!(back, default);
}

/// Names that hold a `.`, a `"`, a space and capitals.
const ODD: &str = r#"
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'morm_s29_odd') THEN
    CREATE ROLE morm_s29_odd;
  END IF;
END $$;
CREATE SCHEMA a;
CREATE SCHEMA "a.b";
CREATE SCHEMA "Odd ""S"".x";
CREATE TABLE a."b.c" (x int);
CREATE TABLE "a.b".c (x int);
CREATE TABLE a.t ("a.b" int, b int);
CREATE TABLE a."t.a" (b int, "a.b" int);
CREATE TABLE "Odd ""S"".x"."P ""T"".1" (id int NOT NULL, "K.k" int NOT NULL,
  PRIMARY KEY (id, "K.k")) PARTITION BY LIST ("K.k");
CREATE TABLE "Odd ""S"".x"."p.1" PARTITION OF "Odd ""S"".x"."P ""T"".1" FOR VALUES IN (1);
CREATE INDEX "Ix ""1"".v" ON "Odd ""S"".x"."P ""T"".1" (id);
CREATE FUNCTION "Odd ""S"".x"."F.n"() RETURNS trigger LANGUAGE plpgsql
  AS $f$ BEGIN RETURN NEW; END $f$;
CREATE TRIGGER "Tr ""g"".x" BEFORE UPDATE ON "Odd ""S"".x"."p.1"
  FOR EACH ROW EXECUTE FUNCTION "Odd ""S"".x"."F.n"();
"#;

// covers: R-0546
#[tokio::test]
async fn quoted_and_odd_names_read_apart_and_whole() {
    // Two schemas that grant on different tables never read the same.
    let one = read(&format!("{ODD} GRANT SELECT ON a.\"b.c\" TO morm_s29_odd;")).await;
    let other = read(&format!("{ODD} GRANT SELECT ON \"a.b\".c TO morm_s29_odd;")).await;
    assert_ne!(one, other);
    assert_ne!(one.grants, other.grants);
    let odd = || Grantee::Role("morm_s29_odd".to_owned());
    assert!(grant_set(&one).contains(&g("table", &["a", "b.c"], odd(), "SELECT", false)));
    assert!(grant_set(&other).contains(&g("table", &["a.b", "c"], odd(), "SELECT", false)));
    // Nor do two column grants: t's column "a.b", and "t.a"'s column b.
    let one = read(&format!(
        "{ODD} GRANT UPDATE (\"a.b\") ON a.t TO morm_s29_odd;"
    ))
    .await;
    let other = read(&format!(
        "{ODD} GRANT UPDATE (b) ON a.\"t.a\" TO morm_s29_odd;"
    ))
    .await;
    assert_ne!(one.grants, other.grants);
    let column = grant_set(&one);
    assert!(column.contains(&g("column", &["a", "t", "a.b"], odd(), "UPDATE", false)));
    let granted = one.grants.iter().find(|g| g.kind == "column").unwrap();
    assert_eq!(granted.object_sql(), "\"a\".\"t\"");

    // Across the reader: a partitioned table, its partition, its index read
    // as on a plain table, a trigger, a function and their grants.
    let s = read(&format!(
        "{ODD} GRANT SELECT ON \"Odd \"\"S\"\".x\".\"P \"\"T\"\".1\" TO morm_s29_odd;
         GRANT EXECUTE ON FUNCTION \"Odd \"\"S\"\".x\".\"F.n\"() TO morm_s29_odd;"
    ))
    .await;
    let schema = "Odd \"S\".x";
    assert!(s.schemas.contains_key(schema) && s.schemas.contains_key("a.b"));
    let pt = &s.tables[&QualifiedName::new(schema, "P \"T\".1")];
    assert_eq!(pt.primary_key.as_ref().unwrap().columns, ["id", "K.k"]);
    assert_eq!(
        pt.indexes["Ix \"1\".v"].definition,
        "CREATE INDEX \"Ix \"\"1\"\".v\" ON \"Odd \"\"S\"\".x\".\"P \"\"T\"\".1\" USING btree (id)"
    );
    let p1 = &s.tables[&QualifiedName::new(schema, "p.1")];
    assert!(p1.indexes.is_empty());
    assert_eq!(
        p1.held_key,
        Some(HeldKey::new(
            "p.1_pkey",
            &["id", "K.k"],
            QualifiedName::new(schema, "P \"T\".1"),
            "P \"T\".1_pkey"
        ))
    );
    let (on, trigger) = s.triggers.iter().next().unwrap();
    assert_eq!(on.relation, QualifiedName::new(schema, "p.1"));
    assert_eq!(on.name, "Tr \"g\".x");
    assert!(
        trigger
            .definition
            .contains("EXECUTE FUNCTION \"Odd \"\"S\"\".x\".\"F.n\"()"),
        "{}",
        trigger.definition
    );
    assert!(
        s.routines
            .keys()
            .any(|r| r.schema == schema && r.name == "F.n")
    );
    let grants = grant_set(&s);
    assert!(
        grants.contains(&g("table", &[schema, "P \"T\".1"], odd(), "SELECT", false)),
        "{grants:#?}"
    );
    assert!(grants.contains(&g(
        "function",
        &[schema, "F.n", "", ""],
        odd(),
        "EXECUTE",
        false
    )));
    let function = s
        .grants
        .iter()
        .find(|g| g.kind == "function" && g.grantee == odd())
        .unwrap();
    assert_eq!(function.object_sql(), "\"Odd \"\"S\"\".x\".\"F.n\"()");
    // The index scratch builds from its model, on a plain table, reads the
    // same, quoted names and all.
    static ODD_COLUMNS: [ColumnMeta; 2] = [int("id", false), int("K.k", false)];
    static ODD_INDEX: [IndexMeta; 1] = [IndexMeta {
        name: "Ix \"1\".v",
        key: "\"id\"",
        unique: false,
        method: "btree",
        predicate: None,
        include: None,
        nulls_not_distinct: false,
    }];
    static ODD_MODEL: ModelMeta = ModelMeta {
        schema: Some("Odd \"S\".x"),
        ..model("P \"T\".1", &ODD_COLUMNS, &["id", "K.k"], &ODD_INDEX)
    };
    let manifest = Manifest::new("/m", &[&ODD_MODEL], &[]);
    let built = common::scratch().models_schema(&manifest).await.unwrap();
    let built = &built.tables[&QualifiedName::new(schema, "P \"T\".1")];
    assert_eq!(built.indexes, pt.indexes);
    assert_eq!(built.primary_key, pt.primary_key);
}

// covers: R-1174, R-0528
#[tokio::test]
async fn a_not_null_not_valid_reads_apart_from_a_validated_one() {
    let mut db = database("CREATE TABLE nn (a int, b int, c int);").await;
    let pg = major(db.session().client()).await;
    run(
        db.session().client(),
        "ALTER TABLE nn ALTER COLUMN b SET NOT NULL;",
    )
    .await;
    let s = db.read().await.unwrap();
    let nn = table(&s, "nn");
    assert!(!nn.columns["a"].not_null && nn.columns["a"].not_null_validated);
    assert!(nn.columns["b"].not_null && nn.columns["b"].not_null_validated);
    if pg >= 18 {
        // NOT VALID sets attnotnull while NULLs may remain.
        run(
            db.session().client(),
            "INSERT INTO nn (b) VALUES (1);
             ALTER TABLE nn ADD CONSTRAINT nn_c_not_null NOT NULL c NOT VALID;",
        )
        .await;
        let not_valid = db.read().await.unwrap();
        let c = &table(&not_valid, "nn").columns["c"];
        assert!(c.not_null && !c.not_null_validated, "{c:#?}");
        // It reads apart from the same column validated, and from a
        // validated one built from a model.
        let validated = read("CREATE TABLE nn (a int, b int NOT NULL, c int NOT NULL);").await;
        assert_ne!(table(&not_valid, "nn"), table(&validated, "nn"));
        static NN_COLUMNS: [ColumnMeta; 3] = [int("a", true), int("b", false), int("c", false)];
        static NN: ModelMeta = model("nn", &NN_COLUMNS, &[], &[]);
        let built = from_model(&NN).await;
        assert!(!table(&not_valid, "nn").matches(&built));
        assert!(table(&validated, "nn").matches(&built));
        // Validated, it reads the same as one made NOT NULL outright.
        run(
            db.session().client(),
            "DELETE FROM nn; ALTER TABLE nn VALIDATE CONSTRAINT nn_c_not_null;",
        )
        .await;
        let now = db.read().await.unwrap();
        assert!(table(&now, "nn").matches(&built));
        assert_eq!(table(&now, "nn").columns, table(&validated, "nn").columns);
    }
    db.drop().await.unwrap();
}

// covers: R-0546
#[tokio::test]
async fn the_schema_filter_reads_the_same_with_standard_conforming_strings_off() {
    // A role whose sessions start with the setting off.
    const ROLE: &str = "morm_s29_scs_off_reader";
    common::role(ROLE, "LOGIN CREATEDB").await;
    run(
        &common::admin().await,
        &format!("ALTER ROLE {ROLE} SET standard_conforming_strings = off"),
    )
    .await;
    let mut db = common::scratch_as(ROLE).create().await.unwrap();
    let off: String = db
        .session()
        .client()
        .query_one("SHOW standard_conforming_strings", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(off, "off");
    run(
        db.session().client(),
        "CREATE SCHEMA pgxtempxfoo; CREATE TABLE pgxtempxfoo.t (a int);
         CREATE SCHEMA pg1temp2x; CREATE SCHEMA pgxtoastxtempxy;",
    )
    .await;
    let s = db.read().await.unwrap();
    for schema in ["pgxtempxfoo", "pg1temp2x", "pgxtoastxtempxy"] {
        assert!(
            s.schemas.contains_key(schema),
            "{schema}: {:?}",
            s.schemas.keys()
        );
    }
    assert!(
        s.tables
            .contains_key(&QualifiedName::new("pgxtempxfoo", "t"))
    );
    // A temporary schema is still left out.
    run(db.session().client(), "CREATE TEMP TABLE tt (a int);").await;
    let s = db.read().await.unwrap();
    assert!(
        s.schemas
            .keys()
            .all(|n| !n.starts_with("pg_temp_") && !n.starts_with("pg_toast_temp_")),
        "{:?}",
        s.schemas.keys()
    );
    assert!(s.tables.keys().all(|t| t.name != "tt"));
    db.drop().await.unwrap();
}

const HELD: &str = "
CREATE TABLE pt (id int NOT NULL, k int NOT NULL,
  CONSTRAINT pt_pkey PRIMARY KEY (id, k)) PARTITION BY LIST (k);
CREATE TABLE p4 (id int NOT NULL, k int NOT NULL,
  CONSTRAINT p4_other PRIMARY KEY (id, k));
ALTER TABLE pt ATTACH PARTITION p4 FOR VALUES IN (4);
CREATE TABLE p5_pkey (x int);
CREATE TABLE p5 PARTITION OF pt FOR VALUES IN (5);
";

// covers: T-0259, R-1183
#[tokio::test]
async fn a_held_key_under_another_name_doesnt_match_a_declared_pk() {
    let mut db = database(HELD).await;
    let s = db.read().await.unwrap();
    // ATTACH PARTITION took p4's own key over under its own name; p5's
    // name was taken, so Postgres named it p5_pkey1.
    let p4 = table(&s, "p4");
    assert_eq!(p4.held_key, held("p4_other", "pt", "pt_pkey"));
    let p5 = table(&s, "p5");
    assert_eq!(p5.held_key, held("p5_pkey1", "pt", "pt_pkey"));
    static COLUMNS: [ColumnMeta; 2] = [int("id", false), int("k", false)];
    static P4: ModelMeta = model("p4", &COLUMNS, &["id", "k"], &[]);
    static P4_NONE: ModelMeta = model("p4", &COLUMNS, &[], &[]);
    static P5: ModelMeta = model("p5", &COLUMNS, &["id", "k"], &[]);
    let p4_model = from_model(&P4).await;
    // Scratch names the declared key p4_pkey.
    assert_eq!(p4_model.primary_key.as_ref().unwrap().name, "p4_pkey");
    assert!(
        !p4.matches(&p4_model),
        "a declared pk under another name is drift"
    );
    assert!(p4.matches(&from_model(&P4_NONE).await), "no pk matches");
    let p5_model = from_model(&P5).await;
    assert!(!p5.matches(&p5_model));
    // Renamed to <partition>_pkey, it matches.
    run(
        db.session().client(),
        "ALTER TABLE p4 RENAME CONSTRAINT p4_other TO p4_pkey;
         ALTER TABLE p5_pkey RENAME TO p5_x;
         ALTER TABLE p5 RENAME CONSTRAINT p5_pkey1 TO p5_pkey;",
    )
    .await;
    let s = db.read().await.unwrap();
    assert_eq!(table(&s, "p4").held_key, held("p4_pkey", "pt", "pt_pkey"));
    assert!(table(&s, "p4").matches(&p4_model));
    assert!(table(&s, "p5").matches(&p5_model));
    db.drop().await.unwrap();
}

/// Constants of every type whose printed form a setting changes, in
/// defaults, CHECKs, a view, a materialized view and an index predicate.
const PRINTED: &str = r"
CREATE TABLE printed (
  d date DEFAULT '2020-01-02',
  ts timestamp DEFAULT '2020-01-02 03:04:05',
  tz timestamptz DEFAULT '2020-01-02 03:04:05+00',
  i interval DEFAULT '1 day 02:03:04',
  s text DEFAULT E'a\\b',
  f float8 DEFAULT '0.1234567890123456789',
  r real DEFAULT 1.1,
  b bytea DEFAULT '\x0102ff',
  m money DEFAULT '1234.56',
  e text DEFAULT 'Ã©',
  CONSTRAINT printed_d CHECK (d > '2000-01-01'::date AND i < '10 days'::interval),
  CONSTRAINT printed_s CHECK (s <> E'x\\y' AND m > '0.50'::money)
);
CREATE INDEX printed_partial ON printed (d)
  WHERE tz > '2001-02-03 04:05:06+00' AND f <> '0.30000000000000004'::float8 AND b <> '\x00';
CREATE VIEW printed_view AS
  SELECT d, '2020-01-02'::date AS d2, '1 year 2 mons'::interval AS i2,
         E'p\\q'::text AS s2, '\xdeadbeef'::bytea AS b2, '2.5'::money AS m2,
         '2020-01-02 03:04:05+00'::timestamptz AS tz2, '1e-7'::float8 AS f2
  FROM printed WHERE ts < '2030-01-01 00:00:00';
CREATE MATERIALIZED VIEW printed_mat AS SELECT d, '3 hours'::interval AS h FROM printed;
";

/// Every setting the reader pins, set otherwise. The locale is one whose
/// `money` prints otherwise than `C`'s; ci.yml builds it in the server's
/// container. `LATIN9` has the locale's `€`, and sends `Ã©` as the bytes of
/// `é`.
const OTHERWISE: &[(&str, &str)] = &[
    ("search_path", "public"),
    ("quote_all_identifiers", "on"),
    ("standard_conforming_strings", "off"),
    ("DateStyle", "SQL, DMY"),
    ("IntervalStyle", "iso_8601"),
    ("TimeZone", "Asia/Kathmandu"),
    ("extra_float_digits", "-3"),
    ("bytea_output", "escape"),
    ("lc_monetary", "de_DE.UTF-8"),
    ("client_encoding", "LATIN9"),
];

/// The settings `client` has now, in `OTHERWISE`'s order.
async fn shown(client: &tokio_postgres::Client) -> Vec<String> {
    let mut out = Vec::new();
    for (name, _) in OTHERWISE {
        let row = client
            .query_one("SELECT pg_catalog.current_setting($1)", &[name])
            .await
            .unwrap();
        out.push(row.get(0));
    }
    out
}

/// `sql`'s value as text, printed under `client`'s settings.
async fn printed(client: &tokio_postgres::Client, sql: &str) -> String {
    client
        .query_one(&format!("SELECT ({sql})::text"), &[])
        .await
        .unwrap()
        .get(0)
}

// covers: R-0546
#[tokio::test]
async fn every_printing_setting_set_otherwise_reads_the_same() {
    let pinned: Vec<&str> = morm_migrate::catalog::PINNED
        .iter()
        .map(|(n, _)| *n)
        .collect();
    let tested: Vec<&str> = OTHERWISE.iter().map(|(n, _)| *n).collect();
    assert_eq!(pinned, tested, "every pinned setting is tested");

    let mut db = database(PRINTED).await;
    let expected = db.read().await.unwrap();
    // The tests' session reads Postgres's default forms.
    let t = table(&expected, "printed");
    let default = |c: &str| t.columns[c].default.clone().unwrap();
    assert_eq!(default("d"), "'2020-01-02'::date");
    assert_eq!(default("i"), "'1 day 02:03:04'::interval");
    assert_eq!(default("s"), r"'a\b'::text");
    assert_eq!(default("b"), r"'\x0102ff'::bytea");
    assert_eq!(
        default("tz"),
        "'2020-01-02 03:04:05+00'::timestamp with time zone"
    );
    assert!(
        default("f").contains("0.12345678901234568"),
        "{}",
        default("f")
    );
    assert!(default("m").contains("$1,234.56"), "{}", default("m"));
    assert_eq!(default("e"), "'Ã©'::text");

    // A role whose sessions start with every one set otherwise, but
    // TimeZone and client_encoding, which the connector sets at startup.
    const ROLE: &str = "morm_s29_printing_reader";
    common::role(ROLE, "LOGIN").await;
    let admin = common::admin().await;
    let locale = OTHERWISE[8].1;
    let has_locale = admin
        .batch_execute(&format!("SET lc_monetary = '{locale}'"))
        .await;
    assert!(
        has_locale.is_ok(),
        "the server finds no {locale} locale: build it where the server runs, as ci.yml \
         does (localedef --no-archive -i de_DE -f UTF-8 de_DE.UTF-8): {has_locale:?}"
    );
    for (name, value) in OTHERWISE {
        run(&admin, &format!("ALTER ROLE {ROLE} SET {name} = '{value}'")).await;
    }
    let url = common::socket_url(ROLE).replace("/postgres", &format!("/{}", db.name()));
    let connector = morm_migrate::connect::Connector::new(
        morm_core::config::Connection::from_url(&url, "MORM_SCRATCH_URL").unwrap(),
    )
    .unwrap();
    let mut session = connector.open().await.unwrap();
    // The session sets TimeZone itself, as a session can set anything, and
    // as a pooler that drops the startup option leaves it to the role.
    run(session.client(), "SET TimeZone = 'Asia/Kathmandu'").await;
    let shown_now = shown(session.client()).await;
    for ((name, value), now) in OTHERWISE.iter().zip(&shown_now) {
        if *name != "lc_monetary" && *name != "client_encoding" {
            assert_eq!(now, value, "{name}");
        }
    }
    // Under this session's settings each constant prints otherwise, so the
    // pins are what makes the reads equal.
    let c = session.client();
    let ddef = "SELECT pg_get_expr(adbin, adrelid) FROM pg_attrdef \
                WHERE adrelid = 'public.printed'::regclass AND adnum = 1";
    let d: String = c.query_one(ddef, &[]).await.unwrap().get(0);
    assert!(d.starts_with("'02/01/2020'"), "{d}");
    for (sql, unpinned) in [
        ("'1 day 02:03:04'::interval", "P1DT2H3M4S"),
        (r"E'a\\b'::text", r"a\b"),
        (r"E'\\x0102ff'::bytea", r"\001\002\377"),
        ("1234.56::money", "1.234,56"),
        ("0.1234567890123456789::float8", "0.123456789012"),
        (
            "'2020-01-02 03:04:05+00'::timestamptz",
            "02/01/2020 08:49:05",
        ),
    ] {
        let p = printed(c, sql).await;
        assert!(p.contains(unpinned), "{sql}: {p}");
    }
    let s: String = c
        .query_one(
            "SELECT pg_get_expr(adbin, adrelid) FROM pg_attrdef \
                    WHERE adrelid = 'public.printed'::regclass AND adnum = 5",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(s.contains(r"a\\b"), "{s}");
    // client_encoding last, since the test's own reads of `€` above need
    // UTF8: under LATIN9, `Ã©` arrives as the bytes of `é`, with no error.
    run(c, "SET client_encoding = 'LATIN9'").await;
    let e: String = c
        .query_one(
            "SELECT pg_get_expr(adbin, adrelid) FROM pg_attrdef \
                    WHERE adrelid = 'public.printed'::regclass AND adnum = 10",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(e.starts_with("'é'::"), "{e}");
    let before = shown(session.client()).await;
    for ((name, value), now) in OTHERWISE.iter().zip(&before) {
        if *name != "lc_monetary" {
            assert_eq!(now, value, "{name}");
        }
    }

    // read, in a transaction of its own.
    let read = morm_migrate::catalog::read(session.client_mut())
        .await
        .unwrap();
    assert_eq!(read, expected);
    assert_eq!(shown(session.client()).await, before);
    // read_in, in the caller's transaction, which has its settings as they
    // were afterwards, a SET LOCAL among them, and can still run.
    let tx = session.client_mut().transaction().await.unwrap();
    tx.batch_execute("SET LOCAL extra_float_digits = 2")
        .await
        .unwrap();
    let inside = morm_migrate::catalog::read_in(&tx).await.unwrap();
    assert_eq!(inside, expected);
    for ((name, _), value) in OTHERWISE.iter().zip(&before) {
        let now: String = tx
            .query_one("SELECT pg_catalog.current_setting($1)", &[name])
            .await
            .unwrap()
            .get(0);
        let want = if *name == "extra_float_digits" {
            "2"
        } else {
            value
        };
        assert_eq!(now, want, "{name}");
    }
    tx.commit().await.unwrap();
    assert_eq!(shown(session.client()).await, before);
    session.close().await;

    // A database that sets them reads the same too.
    run(&admin, &format!("ALTER ROLE {ROLE} RESET ALL")).await;
    for (name, value) in OTHERWISE {
        run(
            &admin,
            &format!("ALTER DATABASE \"{}\" SET {name} = '{value}'", db.name()),
        )
        .await;
    }
    let mut session = connector.open().await.unwrap();
    run(session.client(), "SET client_encoding = 'LATIN9'").await;
    let ds: String = session
        .client()
        .query_one("SHOW DateStyle", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(ds, "SQL, DMY");
    let read = morm_migrate::catalog::read(session.client_mut())
        .await
        .unwrap();
    assert_eq!(read, expected);
    session.close().await;
    db.drop().await.unwrap();
}

// covers: R-0546
#[tokio::test]
async fn a_session_in_another_client_encoding_reads_every_name_right() {
    // In LATIN1, `café`'s bytes aren't UTF-8, and `Ã©`'s are UTF-8 for `é`.
    let mut db = database(
        "CREATE SCHEMA \"café\"; CREATE TABLE \"café\".t (a int); \
         CREATE SCHEMA \"Ã©\"; CREATE TABLE \"Ã©\".t (a int);",
    )
    .await;
    let expected = db.read().await.unwrap();
    assert!(expected.schemas.contains_key("café"));
    assert!(expected.schemas.contains_key("Ã©"));
    run(db.session().client(), "SET client_encoding = 'LATIN1'").await;
    let read = morm_migrate::catalog::read(db.session_mut().client_mut())
        .await
        .unwrap();
    assert_eq!(read, expected);
    assert_eq!(shown_encoding(db.session().client()).await, "LATIN1");
    // read_in, in the caller's transaction, puts it back for the rest of it.
    let tx = db.session_mut().client_mut().transaction().await.unwrap();
    let inside = morm_migrate::catalog::read_in(&tx).await.unwrap();
    assert_eq!(inside, expected);
    let now: String = tx
        .query_one("SHOW client_encoding", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(now, "LATIN1");
    tx.commit().await.unwrap();
    assert_eq!(shown_encoding(db.session().client()).await, "LATIN1");
    run(db.session().client(), "SET client_encoding = 'UTF8'").await;
    db.drop().await.unwrap();
}

/// `client`'s `client_encoding` now.
async fn shown_encoding(client: &tokio_postgres::Client) -> String {
    client
        .query_one("SHOW client_encoding", &[])
        .await
        .unwrap()
        .get(0)
}
