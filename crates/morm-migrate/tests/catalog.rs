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
use morm_migrate::schema::{ConstraintKind, HeldKey, QualifiedName, RoutineKind, Schema, Table};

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

    let grants: BTreeSet<(String, String, String, String, bool)> = s
        .grants
        .iter()
        .map(|g| {
            (
                g.kind.clone(),
                g.object.clone(),
                g.grantee.clone(),
                g.privilege.clone(),
                g.grantable,
            )
        })
        .collect();
    let g = |k: &str, o: &str, who: &str, p: &str, with: bool| {
        (
            k.to_owned(),
            o.to_owned(),
            who.to_owned(),
            p.to_owned(),
            with,
        )
    };
    for expected in [
        g("schema", "app", "morm_s29_reader", "USAGE", false),
        g("table", "app.item", "morm_s29_reader", "SELECT", true),
        g(
            "column",
            "app.item.name",
            "morm_s29_reader",
            "UPDATE",
            false,
        ),
        g("view", "app.big", "PUBLIC", "SELECT", false),
        g("sequence", "app.counter", "morm_s29_reader", "USAGE", false),
        g(
            "function",
            "app.double(a integer)",
            "morm_s29_reader",
            "EXECUTE",
            false,
        ),
        g("type", "app.mood", "morm_s29_reader", "USAGE", false),
    ] {
        assert!(grants.contains(&expected), "{expected:?} in {grants:#?}");
    }
    // The owner's own privileges aren't grants; the revoked PUBLIC one is
    // gone.
    let owner: String = db
        .session()
        .client()
        .query_one("SELECT current_user::text", &[])
        .await
        .unwrap()
        .get(0);
    assert!(s.grants.iter().all(|g| g.grantee != owner), "{grants:#?}");
    assert!(!grants.contains(&g(
        "function",
        "app.double(a integer)",
        "PUBLIC",
        "EXECUTE",
        false
    )));

    // Read twice, it reads the same; and the connection's search_path is
    // as it was.
    assert_eq!(db.read().await.unwrap(), s);
    db.drop().await.unwrap();
}
