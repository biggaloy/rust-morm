//! Step 30 on a real Postgres: the end-to-end check, for a set of schema
//! pairs the diff gives ops whose forward and inverse SQL move a database
//! between both states exactly, with rows and without (T-0119). Each op's
//! declared locks, rewrite and scan are checked against what Postgres took
//! and did (R-0554), its precondition before and after it runs (R-0557),
//! and the plan's order against what each op needs (R-0558). What a child
//! or a partition holds from its parent yields one op, on the parent
//! (R-1175).

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{admin, database, keep_stored, run};
use morm_migrate::ops::{DataEffect, KINDS, LockLevel, Op, OpKind, TxMode};
use morm_migrate::plan::{Plan, plan};
use morm_migrate::schema::QualifiedName;
use morm_migrate::scratch::ScratchDb;
use morm_migrate::{Schema, diff};
use tokio_postgres::Client;

/// One schema pair: the SQL that builds each side, rows for the first, and
/// the op kinds the diff must give.
struct Case {
    name: &'static str,
    before: &'static str,
    after: &'static str,
    rows: &'static str,
    kinds: &'static [&'static str],
}

const CASES: &[Case] = &[
    Case {
        name: "schemas and extensions",
        before: "CREATE SCHEMA a; COMMENT ON SCHEMA a IS 'one'; CREATE SCHEMA b; \
                 CREATE EXTENSION pg_trgm SCHEMA a; CREATE EXTENSION citext SCHEMA b;",
        after: "CREATE SCHEMA a; COMMENT ON SCHEMA a IS 'uno'; CREATE SCHEMA c; \
                COMMENT ON SCHEMA c IS 'new'; CREATE EXTENSION pg_trgm SCHEMA c; \
                CREATE EXTENSION hstore SCHEMA a;",
        rows: "",
        kinds: &[
            "set_comment",
            "drop_schema",
            "create_schema",
            "set_extension_schema",
            "drop_extension",
            "create_extension",
        ],
    },
    Case {
        name: "columns",
        before: "CREATE TABLE c (id bigint NOT NULL, a integer, b varchar(10) DEFAULT 'x', \
                 d text NOT NULL DEFAULT 'q', g integer GENERATED ALWAYS AS (id * 2) STORED, \
                 old text, e integer DEFAULT 1, w varchar(5)); \
                 COMMENT ON COLUMN c.a IS 'a1'; CREATE INDEX c_g_idx ON c (g);",
        after: "CREATE TABLE c (id bigint NOT NULL, a bigint NOT NULL DEFAULT 0, \
                b text DEFAULT 'y', d text, g integer GENERATED ALWAYS AS (id * 3) STORED, \
                e integer DEFAULT 2, w varchar(8), fresh text DEFAULT 'f'); \
                COMMENT ON COLUMN c.a IS 'a2'; CREATE INDEX c_g_idx ON c (g);",
        rows: "INSERT INTO c (id, a, b, d, old, e, w) VALUES (1, 1, 'x', 'q', 'o', 1, 'w'), \
               (2, 2, 'z', 'r', 'p', 1, 'ww');",
        kinds: &[
            "set_type",
            "set_not_null",
            "set_default",
            "drop_column",
            "add_column",
            "set_comment",
            "drop_index",
            "create_index",
        ],
    },
    Case {
        name: "keys, constraints and indexes",
        before: "CREATE TABLE p (id integer NOT NULL, code text NOT NULL, v integer, \
                 CONSTRAINT p_pkey PRIMARY KEY (id), CONSTRAINT p_v_check CHECK (v > 0), \
                 CONSTRAINT p_code_key UNIQUE (code)); \
                 CREATE TABLE q (id integer NOT NULL, p_id integer, w integer, \
                 CONSTRAINT q_id_pos CHECK (id > 0)); \
                 ALTER TABLE q ADD CONSTRAINT q_w_check CHECK (w > 0) NOT VALID; \
                 ALTER TABLE q ADD CONSTRAINT q_p_fk FOREIGN KEY (p_id) REFERENCES p (id); \
                 CREATE TABLE r (id integer NOT NULL, CONSTRAINT r_pkey PRIMARY KEY (id)); \
                 CREATE INDEX p_v_idx ON p (v); CREATE INDEX p_code_idx ON p (code); \
                 COMMENT ON INDEX p_code_idx IS 'c1'; \
                 COMMENT ON CONSTRAINT q_id_pos ON q IS 'k1';",
        after: "CREATE TABLE p (id integer NOT NULL, code text NOT NULL, v integer, \
                CONSTRAINT p_pkey PRIMARY KEY (id, code), CONSTRAINT p_v_check CHECK (v > 1), \
                CONSTRAINT p_v_pos CHECK (v >= 0)); \
                CREATE TABLE q (id integer NOT NULL, p_id integer, p_code text, w integer, \
                CONSTRAINT q_pkey PRIMARY KEY (id), CONSTRAINT q_id_pos CHECK (id > 0), \
                CONSTRAINT q_w_check CHECK (w > 0)); \
                ALTER TABLE q ADD CONSTRAINT q_p_fk FOREIGN KEY (p_id, p_code) \
                REFERENCES p (id, code) DEFERRABLE; \
                CREATE TABLE r (id integer NOT NULL); \
                CREATE INDEX p_v_idx ON p (v DESC); CREATE INDEX p_code_idx ON p (code); \
                COMMENT ON INDEX p_code_idx IS 'c2'; CREATE UNIQUE INDEX p_new ON p (code, v); \
                COMMENT ON CONSTRAINT q_id_pos ON q IS 'k2'; \
                COMMENT ON CONSTRAINT p_pkey ON p IS 'pk';",
        rows: "INSERT INTO p VALUES (1, 'a', 5), (2, 'b', 6); \
               INSERT INTO q VALUES (1, 1, 3), (2, 2, 4); INSERT INTO r VALUES (1);",
        kinds: &[
            "drop_primary_key",
            "add_primary_key",
            "add_constraint",
            "drop_constraint",
            "validate_constraint",
            "create_index",
            "drop_index",
            "set_comment",
            "add_column",
        ],
    },
    Case {
        name: "tables and a cycle of foreign keys",
        before: "CREATE TABLE gone (id integer PRIMARY KEY); \
                 CREATE TABLE keep (id integer PRIMARY KEY, gone_id integer REFERENCES gone (id));",
        after: "CREATE TABLE keep (id integer PRIMARY KEY); CREATE SCHEMA app; \
                CREATE TABLE app.a (id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
                b_id bigint, note text COLLATE \"C\" NOT NULL DEFAULT 'n', \
                g bigint GENERATED ALWAYS AS (id + 1) STORED, CHECK (note <> ''), \
                UNIQUE (note, b_id)) WITH (fillfactor=80); \
                CREATE TABLE app.b (id bigint PRIMARY KEY, a_id bigint REFERENCES app.a (id)); \
                ALTER TABLE app.a ADD FOREIGN KEY (b_id) REFERENCES app.b (id); \
                CREATE INDEX ON app.a (note); COMMENT ON TABLE app.a IS 'A'; \
                COMMENT ON COLUMN app.a.note IS 'N'; ALTER TABLE app.a ENABLE ROW LEVEL SECURITY;",
        rows: "INSERT INTO gone VALUES (1); INSERT INTO keep VALUES (1, 1);",
        kinds: &[
            "create_schema",
            "create_table",
            "add_constraint",
            "drop_constraint",
            "drop_column",
            "drop_table",
        ],
    },
    Case {
        name: "options, row security and comments",
        before: "CREATE TABLE o (id integer); COMMENT ON TABLE o IS 'x'; \
                 ALTER TABLE o SET (fillfactor=70, autovacuum_enabled=false);",
        after: "CREATE TABLE o (id integer) WITH (fillfactor=90); \
                ALTER TABLE o ENABLE ROW LEVEL SECURITY; ALTER TABLE o FORCE ROW LEVEL SECURITY; \
                COMMENT ON TABLE o IS 'y';",
        rows: "INSERT INTO o VALUES (1);",
        kinds: &["set_table_options", "set_row_security", "set_comment"],
    },
    Case {
        name: "identity",
        before: "CREATE TABLE i1 (id bigint NOT NULL, v integer); \
                 CREATE TABLE i2 (id bigint GENERATED BY DEFAULT AS IDENTITY, v integer); \
                 CREATE TABLE i3 (id bigint GENERATED BY DEFAULT AS IDENTITY, v integer); \
                 CREATE TABLE i4 (id integer, v integer);",
        after: "CREATE TABLE i1 (id bigint GENERATED BY DEFAULT AS IDENTITY, v integer); \
                CREATE TABLE i2 (id bigint NOT NULL, v integer); \
                CREATE TABLE i3 (id bigint GENERATED ALWAYS AS IDENTITY \
                (INCREMENT BY 2 START WITH 5), v integer); \
                CREATE TABLE i4 (id integer GENERATED BY DEFAULT AS IDENTITY, v integer);",
        rows: "INSERT INTO i1 VALUES (1, 1), (2, 2); INSERT INTO i2 (v) VALUES (1), (2); \
               INSERT INTO i3 (v) VALUES (1); INSERT INTO i4 VALUES (7, 1);",
        kinds: &[
            "add_identity",
            "drop_identity",
            "set_identity",
            "set_not_null",
        ],
    },
    Case {
        name: "serial to identity and back",
        before: "CREATE TABLE s (id serial PRIMARY KEY, v integer);",
        after: "CREATE TABLE s (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
                v integer);",
        rows: "INSERT INTO s (v) VALUES (1), (2), (3); DELETE FROM s WHERE id = 3;",
        kinds: &["replace_default_with_identity"],
    },
    // S30-1 and S30-2: a column that stops being generated keeps its
    // values; a changed expression keeps the column's grant, statistics
    // target and extended statistics; a generated column is added after the
    // column it reads, dropped before the one it reads, and dropped and
    // added back around a type change of one it reads; a column the old
    // expression reads is dropped after the change.
    Case {
        name: "generated columns",
        before: "CREATE TABLE gc (id integer, a integer, b integer, w integer, src integer, \
                 s integer GENERATED ALWAYS AS (a * 2) STORED, \
                 keep integer GENERATED ALWAYS AS (a + 1) STORED, \
                 gone integer GENERATED ALWAYS AS (b * 2) STORED, \
                 x integer GENERATED ALWAYS AS (w + 1) STORED, \
                 ch integer GENERATED ALWAYS AS (src * 2) STORED, plain integer); \
                 COMMENT ON COLUMN gc.keep IS 'k1'; COMMENT ON COLUMN gc.x IS 'x1'; \
                 GRANT SELECT (keep, x, plain) ON gc TO morm_s30_grantee; \
                 ALTER TABLE gc ALTER COLUMN keep SET STATISTICS 50; \
                 ALTER TABLE gc ALTER COLUMN plain SET STATISTICS 40; \
                 CREATE STATISTICS gc_st ON a, keep FROM gc; \
                 CREATE STATISTICS gc_st2 ON id, plain FROM gc; CREATE INDEX gc_x_idx ON gc (x);",
        after: "CREATE TABLE gc (id integer, a integer, w bigint, s integer, \
                keep integer GENERATED ALWAYS AS (a + 10) STORED, \
                x bigint GENERATED ALWAYS AS (w + 1) STORED, \
                ch integer GENERATED ALWAYS AS (id * 2) STORED, \
                plain integer GENERATED ALWAYS AS (id * 5) STORED, width integer, \
                area integer GENERATED ALWAYS AS (width * 2) STORED); \
                COMMENT ON COLUMN gc.keep IS 'k2'; COMMENT ON COLUMN gc.x IS 'x1'; \
                GRANT SELECT (keep, x, plain) ON gc TO morm_s30_grantee; \
                ALTER TABLE gc ALTER COLUMN keep SET STATISTICS 50; \
                ALTER TABLE gc ALTER COLUMN plain SET STATISTICS 40; \
                CREATE STATISTICS gc_st ON a, keep FROM gc; \
                CREATE STATISTICS gc_st2 ON id, plain FROM gc; CREATE INDEX gc_x_idx ON gc (x);",
        rows: "INSERT INTO gc (id, a, b, w, src, plain) VALUES (1, 1, 1, 1, 1, 7), \
               (2, 2, 2, 2, 2, 8);",
        kinds: &[
            "drop_expression",
            "set_expression",
            "set_type",
            "drop_column",
            "add_column",
            "drop_index",
            "create_index",
        ],
    },
    // S30-3: an extension is dropped after the type and default changes
    // that stop using it.
    Case {
        name: "extensions in use",
        before: "CREATE EXTENSION citext; CREATE EXTENSION \"uuid-ossp\"; \
                 CREATE TABLE ex (id uuid DEFAULT uuid_generate_v4(), name citext);",
        after: "CREATE TABLE ex (id uuid DEFAULT gen_random_uuid(), name text);",
        rows: "INSERT INTO ex (name) VALUES ('Aa'), ('bB');",
        kinds: &["drop_extension", "set_type", "set_default"],
    },
    // S30-4: a type change on a foreign key's column, on either side,
    // declares the other table's lock; S30-16: an identity column's type
    // change gives no set_identity of its own, and one that also changes
    // the identity sets it on the type it fits.
    Case {
        name: "keys and identity under a type change",
        before: "CREATE TABLE fp (id integer PRIMARY KEY); \
                 CREATE TABLE fc (id integer PRIMARY KEY, p_id integer REFERENCES fp (id)); \
                 CREATE TABLE it (id integer GENERATED BY DEFAULT AS IDENTITY, v integer); \
                 CREATE TABLE it2 (id integer GENERATED BY DEFAULT AS IDENTITY, v integer);",
        after: "CREATE TABLE fp (id bigint PRIMARY KEY); \
                CREATE TABLE fc (id integer PRIMARY KEY, p_id bigint REFERENCES fp (id)); \
                CREATE TABLE it (id bigint GENERATED BY DEFAULT AS IDENTITY, v integer); \
                CREATE TABLE it2 (id bigint GENERATED BY DEFAULT AS IDENTITY \
                (INCREMENT BY 3), v integer);",
        rows: "INSERT INTO fp VALUES (1), (2); INSERT INTO fc VALUES (1, 1), (2, 2); \
               INSERT INTO it (v) VALUES (1); INSERT INTO it2 (v) VALUES (1);",
        kinds: &["set_type", "set_identity"],
    },
    // S30-18: a generated column rebuilt by a type change on the column it
    // reads, and one rebuilt by a new expression, each with a unique key
    // another table's foreign key references: that key is dropped first and
    // added back last, under both tables' locks.
    Case {
        name: "a rebuilt column another table references",
        before: "CREATE TABLE rk (b integer, \
                 g integer GENERATED ALWAYS AS (b * 2) STORED UNIQUE); \
                 CREATE TABLE rr (r integer REFERENCES rk (g)); \
                 CREATE TABLE rk2 (b integer, \
                 g integer GENERATED ALWAYS AS (b * 2) STORED UNIQUE); \
                 CREATE TABLE rr2 (r integer REFERENCES rk2 (g));",
        after: "CREATE TABLE rk (b bigint, \
                g integer GENERATED ALWAYS AS (b * 2) STORED UNIQUE); \
                CREATE TABLE rr (r integer REFERENCES rk (g)); \
                CREATE TABLE rk2 (b integer, \
                g integer GENERATED ALWAYS AS (b + b) STORED UNIQUE); \
                CREATE TABLE rr2 (r integer REFERENCES rk2 (g));",
        rows: "INSERT INTO rk (b) VALUES (1), (2); INSERT INTO rr VALUES (2), (4); \
               INSERT INTO rk2 (b) VALUES (1), (2); INSERT INTO rr2 VALUES (2), (4);",
        kinds: &[
            "set_type",
            "set_expression",
            "drop_constraint",
            "add_constraint",
        ],
    },
    // S30-14: type changes that keep every value, most of them relabelled.
    Case {
        name: "widening types",
        before: "CREATE TABLE wt (n numeric(10,2), u numeric(10,2), \
                 ts timestamp(3) without time zone, tz timestamp(3) with time zone, r real);",
        after: "CREATE TABLE wt (n numeric(12,2), u numeric, ts timestamp without time zone, \
                tz timestamp(5) with time zone, r double precision);",
        rows: "INSERT INTO wt VALUES (1.25, 2.5, '2024-01-02 03:04:05.678', \
               '2024-01-02 03:04:05.678+00', 1.5);",
        kinds: &["set_type"],
    },
];

/// The tables in `schema`.
fn tables(schema: &Schema) -> BTreeSet<QualifiedName> {
    schema.tables.keys().cloned().collect()
}

/// Runs each step of `plan` as its mode says: a `tx` step in one
/// transaction, keeping the values its ops leave for their inverses as
/// `migrate` would.
async fn apply(client: &Client, plan: &Plan) {
    for step in &plan.steps {
        assert_eq!(step.mode, TxMode::Tx, "every op here runs in a transaction");
        run(client, "BEGIN").await;
        for s in step.statements() {
            run(client, &s).await;
        }
        keep_stored(client, step).await;
        run(client, "COMMIT").await;
    }
}

/// Creates the role the cases' column grants name, which tests running
/// at once may each try to create.
async fn grantee() {
    run(
        &admin().await,
        "DO $$ BEGIN CREATE ROLE morm_s30_grantee; \
         EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END $$",
    )
    .await;
}

/// The columns a `lossy` op of `plan` touches, whose values a down may not
/// bring back.
fn lossy(plan: &Plan) -> BTreeSet<(QualifiedName, String)> {
    plan.ops()
        .filter(|op| op.data_effect() == DataEffect::Lossy)
        .filter_map(|op| match op.kind() {
            OpKind::SetType { table, column, .. } => Some((table.clone(), column.clone())),
            OpKind::SetExpression { table, name, .. } | OpKind::DropColumn { table, name, .. } => {
                Some((table.clone(), name.clone()))
            }
            _ => None,
        })
        .collect()
}

/// Which columns of each table both schemas have to compare by value
/// (S30-8): those on both sides that no `lossy` op of `up` or `down`
/// touches, except a column generated on both sides whose generation
/// changes, whose values Postgres computes anew.
fn kept(
    before: &Schema,
    after: &Schema,
    up: &Plan,
    down: &Plan,
) -> BTreeMap<QualifiedName, Vec<String>> {
    let lost: BTreeSet<_> = lossy(up).union(&lossy(down)).cloned().collect();
    tables(before)
        .intersection(&tables(after))
        .map(|t| {
            let (a, b) = (&before.tables[t], &after.tables[t]);
            let columns = a
                .columns
                .iter()
                .filter(|(c, col)| {
                    // A generated column that stops being generated keeps
                    // its values, and they're compared.
                    b.columns.get(*c).is_some_and(|other| {
                        col.generated.is_none()
                            || other.generated.is_none()
                            || col.generated == other.generated
                    }) && !lost.contains(&(t.clone(), (*c).clone()))
                })
                .map(|(c, _)| c.clone())
                .collect();
            (t.clone(), columns)
        })
        .collect()
}

/// Every row of each table in `columns`, those columns' values as text,
/// sorted, so a value lost or changed shows, not only a row.
async fn values(
    client: &Client,
    columns: &BTreeMap<QualifiedName, Vec<String>>,
) -> BTreeMap<QualifiedName, Vec<String>> {
    let mut out = BTreeMap::new();
    for (t, cols) in columns {
        let list = cols
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT ROW({list})::text FROM \"{}\".\"{}\" ORDER BY 1",
            t.schema, t.name
        );
        let rows = client.query(&sql, &[]).await.unwrap();
        out.insert(t.clone(), rows.into_iter().map(|r| r.get(0)).collect());
    }
    out
}

/// What the backend holds and did while one op ran in its own transaction.
struct Observed {
    locks: BTreeMap<QualifiedName, String>,
    rewritten: BTreeSet<QualifiedName>,
    scanned: BTreeSet<QualifiedName>,
}

const LEVELS: &[LockLevel] = &[
    LockLevel::AccessShare,
    LockLevel::RowShare,
    LockLevel::RowExclusive,
    LockLevel::ShareUpdateExclusive,
    LockLevel::Share,
    LockLevel::ShareRowExclusive,
    LockLevel::Exclusive,
    LockLevel::AccessExclusive,
];

fn level(mode: &str) -> LockLevel {
    *LEVELS.iter().find(|l| l.pg_locks_mode() == mode).unwrap()
}

/// Each table's sequential scans as this backend counts them. A backend's
/// counts can hold earlier transactions' not yet flushed, so what an op did
/// is the difference across it, in its own transaction.
async fn scans(client: &Client) -> BTreeMap<QualifiedName, i64> {
    client
        .query(
            "SELECT schemaname::text, relname::text, seq_scan FROM pg_stat_xact_user_tables",
            &[],
        )
        .await
        .unwrap()
        .into_iter()
        .map(|r| {
            (
                QualifiedName::new(r.get::<_, String>(0), r.get::<_, String>(1)),
                r.get(2),
            )
        })
        .collect()
}

/// Runs `op` alone in a transaction on `client` and reads, before it
/// commits, the strongest lock it holds on each table that existed before
/// it, which of them got new storage and which were read in full.
async fn observe(client: &Client, op: &Op) -> Observed {
    let files = "SELECT n.nspname::text, c.relname::text, c.relfilenode::bigint, \
                 c.oid::bigint FROM pg_class c \
                 JOIN pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.relkind IN ('r', 'p') AND n.nspname NOT IN ('pg_catalog', \
                 'information_schema') AND n.nspname NOT LIKE 'pg_toast%'";
    let read = |rows: Vec<tokio_postgres::Row>| {
        rows.into_iter()
            .map(|r| {
                (
                    QualifiedName::new(r.get::<_, String>(0), r.get::<_, String>(1)),
                    (r.get::<_, i64>(2), r.get::<_, i64>(3)),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    run(client, "BEGIN").await;
    let before = read(client.query(files, &[]).await.unwrap());
    let scans_before = scans(client).await;
    for s in op.sql() {
        run(client, &s).await;
    }
    let after = read(client.query(files, &[]).await.unwrap());
    // By OID, so a table the op dropped still shows its lock.
    let names: BTreeMap<i64, &QualifiedName> =
        before.iter().map(|(n, (_, oid))| (*oid, n)).collect();
    let mut locks = BTreeMap::new();
    for r in client
        .query(
            "SELECT l.relation::bigint, l.mode FROM pg_locks l \
             WHERE l.pid = pg_backend_pid() AND l.locktype = 'relation' \
             AND l.database = (SELECT oid FROM pg_database WHERE datname = current_database())",
            &[],
        )
        .await
        .unwrap()
    {
        let Some(name) = names.get(&r.get::<_, i64>(0)) else {
            continue;
        };
        let mode: String = r.get(1);
        let e = locks.entry((*name).clone()).or_insert_with(|| mode.clone());
        if level(&mode) > level(e) {
            *e = mode;
        }
    }
    let scans_after = scans(client).await;
    let scanned = scans_after
        .into_iter()
        .filter(|(n, count)| {
            before.contains_key(n) && scans_before.get(n).is_none_or(|b| b < count)
        })
        .map(|(n, _)| n)
        .collect();
    run(client, "COMMIT").await;
    let rewritten = before
        .iter()
        .filter(|(n, (file, _))| after.get(*n).is_some_and(|(f, _)| f != file))
        .map(|(n, _)| n.clone())
        .collect();
    Observed {
        locks,
        rewritten,
        scanned,
    }
}

/// Checks each op of `plan` against what Postgres did when it ran alone, in
/// the plan's order, on `client`'s database (R-0554), and its precondition
/// before and after (R-0557).
async fn check_ops(client: &Client, plan: &Plan, case: &str) {
    for op in plan.ops() {
        let pre = op.precondition();
        assert!(
            !pre.holds(client).await.unwrap(),
            "{case}: {} reads as in place before it ran: {:?}",
            op.name(),
            op.kind()
        );
        for check in op.preflight() {
            check.check(client).await.unwrap();
        }
        let seen = observe(client, op).await;
        assert!(
            pre.holds(client).await.unwrap(),
            "{case}: {} doesn't read as in place after it ran: {}",
            op.name(),
            pre.sql()
        );
        let declared = op.locks();
        let want: BTreeMap<QualifiedName, String> = declared
            .tables
            .iter()
            .map(|(t, l)| (t.clone(), l.pg_locks_mode().to_owned()))
            .collect();
        // AccessShareLock is what reading the catalog for a name takes.
        let got: BTreeMap<QualifiedName, String> = seen
            .locks
            .into_iter()
            .filter(|(t, m)| m != "AccessShareLock" || want.contains_key(t))
            .collect();
        assert_eq!(got, want, "{case}: {}'s locks: {:?}", op.name(), op.kind());
        if !declared.rewrite {
            assert!(
                seen.rewritten.is_empty(),
                "{case}: {} rewrote {:?} but declares no rewrite",
                op.name(),
                seen.rewritten
            );
        }
        if !declared.scan {
            assert!(
                seen.scanned.is_empty(),
                "{case}: {} scanned {:?} but declares no scan",
                op.name(),
                seen.scanned
            );
        }
    }
}

/// The schemas both sides read as.
async fn sides(case: &Case) -> (ScratchDb, Schema, Schema) {
    let mut a = database(case.before).await;
    let mut b = database(case.after).await;
    let before = a.read().await.unwrap();
    let after = b.read().await.unwrap();
    b.drop().await.unwrap();
    a.drop().await.unwrap();
    let db = database(case.before).await;
    (db, before, after)
}

// The end-to-end check: for each schema pair, forward and inverse SQL move
// a real database between both states exactly, and the forward plan run
// again moves it forward again. Every op kind is exercised, forward or as
// an inverse.
// covers: T-0119, R-0551, R-0552, R-0553, R-0547
#[tokio::test]
async fn every_op_and_its_inverse_move_a_database_between_both_states() {
    grantee().await;
    let mut exercised = BTreeSet::new();
    for case in CASES {
        let (mut db, before, after) = sides(case).await;
        let ops = diff(&before, &after);
        let names: BTreeSet<&str> = ops.iter().map(Op::name).collect();
        for kind in case.kinds {
            assert!(
                names.contains(kind),
                "{}: no {kind} in {names:?}",
                case.name
            );
        }
        let up = plan(ops);
        let down = up.inverse();
        exercised.extend(up.ops().map(Op::name));
        exercised.extend(down.ops().map(Op::name));
        assert!(diff(&before, &before).is_empty(), "{}", case.name);

        // Without rows.
        apply(db.session().client(), &up).await;
        assert_eq!(db.read().await.unwrap(), after, "{}: up", case.name);
        assert!(diff(&db.read().await.unwrap(), &after).is_empty());
        apply(db.session().client(), &down).await;
        assert_eq!(db.read().await.unwrap(), before, "{}: down", case.name);
        apply(db.session().client(), &up).await;
        assert_eq!(db.read().await.unwrap(), after, "{}: up again", case.name);
        db.drop().await.unwrap();

        // With rows: every row, and every value of each column no lossy op
        // touches, is kept up and down (S30-8).
        let db = database(case.before).await;
        let client = db.session().client();
        run(client, case.rows).await;
        let columns = kept(&before, &after, &up, &down);
        let rows = values(client, &columns).await;
        apply(client, &up).await;
        let mut db = db;
        assert_eq!(
            db.read().await.unwrap(),
            after,
            "{}: up with rows",
            case.name
        );
        assert_eq!(
            values(db.session().client(), &columns).await,
            rows,
            "{}: up",
            case.name
        );
        apply(db.session().client(), &down).await;
        assert_eq!(
            db.read().await.unwrap(),
            before,
            "{}: down with rows",
            case.name
        );
        assert_eq!(
            values(db.session().client(), &columns).await,
            rows,
            "{}: down",
            case.name
        );
        db.drop().await.unwrap();
    }
    let missing: Vec<&str> = KINDS
        .iter()
        .copied()
        .filter(|k| {
            !exercised.contains(k)
                && !matches!(
                    *k,
                    // Exercised by the tests below: a partition's held key,
                    // and Postgres 18's NOT NULL ... NOT VALID.
                    "change_primary_key" | "validate_not_null" | "invalidate_not_null"
                    // Never the diff's: a rename decision gives them, and
                    // makemigrations' tests run them up and down.
                    | "rename_table" | "rename_constraint" | "rename_index"
                    | "rename_sequence" | "rename_column"
                )
        })
        .collect();
    assert!(missing.is_empty(), "no case exercises {missing:?}");
}

// Each op declares the locks it takes, and whether it may rewrite or scan:
// run alone, in the plan's order, on a database with rows, it holds exactly
// the declared mode on each table that existed before it, and an op that
// declares no rewrite or no scan gave no table new storage and read none
// in full. Its precondition is false before it runs and true after.
// covers: R-0554, R-0557
#[tokio::test]
async fn each_op_takes_the_locks_it_declares_and_reads_as_done_after() {
    grantee().await;
    for case in CASES {
        for direction in ["up", "down"] {
            let (db, before, after) = sides(case).await;
            let client = db.session().client();
            run(client, case.rows).await;
            let up = plan(diff(&before, &after));
            if direction == "down" {
                apply(client, &up).await;
                check_ops(client, &up.inverse(), case.name).await;
            } else {
                check_ops(client, &up, case.name).await;
            }
            db.drop().await.unwrap();
        }
    }
}

// A type change that rewrites, such as integer to bigint, declares it, and
// one Postgres only relabels, varchar(5) to varchar(8), declares none; a
// NOT NULL set reads the table, and one dropped doesn't.
// covers: R-0554
#[tokio::test]
async fn a_rewrite_and_a_scan_are_declared_where_postgres_does_them() {
    let case = &CASES[1];
    let (db, before, after) = sides(case).await;
    let client = db.session().client();
    run(client, case.rows).await;
    let up = plan(diff(&before, &after));
    let table = QualifiedName::new("public", "c");
    for op in up.ops() {
        let declared = op.locks();
        let seen = observe(client, op).await;
        match op.kind() {
            morm_migrate::ops::OpKind::SetType { column, .. } if column == "a" => {
                assert!(declared.rewrite && seen.rewritten.contains(&table));
            }
            morm_migrate::ops::OpKind::SetType { column, .. } if column == "w" => {
                assert!(!declared.rewrite && !seen.rewritten.contains(&table));
            }
            morm_migrate::ops::OpKind::SetNotNull { to: true, .. } => {
                assert!(declared.scan && seen.scanned.contains(&table));
            }
            morm_migrate::ops::OpKind::SetNotNull { to: false, .. } => {
                assert!(
                    !declared.scan && seen.scanned.is_empty(),
                    "{:?}",
                    seen.scanned
                );
            }
            _ => {}
        }
    }
    db.drop().await.unwrap();
}

// Column position isn't compared: a table whose columns were made in
// another order, one added later and one dropped and added back, reads the
// same and gives no op.
// covers: R-0548
#[tokio::test]
async fn column_position_is_not_compared() {
    let mut a = database("CREATE TABLE t (a integer, b text, c bigint);").await;
    let mut b = database(
        "CREATE TABLE t (c bigint, x integer, b text); ALTER TABLE t DROP COLUMN x; \
         ALTER TABLE t ADD COLUMN a integer;",
    )
    .await;
    let (sa, sb) = (a.read().await.unwrap(), b.read().await.unwrap());
    assert!(diff(&sa, &sb).is_empty());
    a.drop().await.unwrap();
    b.drop().await.unwrap();
}

// The plan's steps take their table locks first, in one order: a step
// locks each existing table it touches, sorted by name, at the strongest
// mode its ops take there, and leaves out a table it creates. Two plans
// touching the same tables in opposite diff orders lock them in the same
// order.
// covers: R-0558
#[tokio::test]
async fn a_step_locks_its_tables_first_in_one_order() {
    let case = &CASES[2];
    let (db, before, after) = sides(case).await;
    let up = plan(diff(&before, &after));
    assert_eq!(up.steps.len(), 1);
    let step = &up.steps[0];
    let names: Vec<&str> = step.locks.iter().map(|(t, _)| t.name.as_str()).collect();
    assert_eq!(names, ["p", "q", "r"]);
    assert!(
        step.locks
            .iter()
            .all(|(_, l)| *l == LockLevel::AccessExclusive)
    );
    let statements = step.statements();
    assert_eq!(
        statements[0],
        "LOCK TABLE \"public\".\"p\" IN ACCESS EXCLUSIVE MODE"
    );
    assert_eq!(
        statements[1],
        "LOCK TABLE \"public\".\"q\" IN ACCESS EXCLUSIVE MODE"
    );
    let mut reversed = diff(&before, &after);
    reversed.reverse();
    assert_eq!(plan(reversed), up);
    db.drop().await.unwrap();
    let case = &CASES[3];
    let (db, before, after) = sides(case).await;
    let up = plan(diff(&before, &after));
    let locked: Vec<&str> = up.steps[0]
        .locks
        .iter()
        .map(|(t, _)| t.name.as_str())
        .collect();
    assert_eq!(
        locked,
        ["gone", "keep"],
        "app.a and app.b are created by the step"
    );
    db.drop().await.unwrap();
}

// Adding identity to a column with rows sets its sequence past the
// column's highest value in the same transaction, so the next insert gets
// the value after it; on an empty table it stays at its start.
// covers: R-1132
#[tokio::test]
async fn identity_added_to_a_column_with_rows_continues_after_its_highest() {
    let case = &CASES[5];
    for rows in [true, false] {
        let (db, before, after) = sides(case).await;
        let client = db.session().client();
        if rows {
            run(client, case.rows).await;
        }
        let up = plan(diff(&before, &after));
        let add = up.ops().filter(|op| op.name() == "add_identity").count();
        assert_eq!(add, 2);
        apply(client, &up).await;
        let next = |t: &'static str| async move {
            client
                .query_one(
                    &format!("INSERT INTO {t} (v) VALUES (0) RETURNING id::bigint"),
                    &[],
                )
                .await
                .unwrap()
                .get::<_, i64>(0)
        };
        assert_eq!(next("i1").await, if rows { 3 } else { 1 });
        assert_eq!(next("i4").await, if rows { 8 } else { 1 });
        db.drop().await.unwrap();
    }
}

// What a child or a partition holds from its parent is the parent's: a
// CHECK, a foreign key, a unique key and an index added to an inheritance
// parent and to a partitioned table, and identity added to the partitioned
// table's column, each yield one op, on the parent, and Postgres carries
// them; a partition whose model declares its held key, or leaves pk out,
// gives no op, and one whose key it holds under another name gives one op
// on that partition, which renames it.
// covers: R-1175
#[tokio::test]
async fn what_a_child_or_a_partition_holds_yields_one_op_on_the_parent() {
    let tree = "CREATE TABLE ref (id integer PRIMARY KEY); \
                CREATE TABLE ip (id integer NOT NULL, v integer); \
                CREATE TABLE ic () INHERITS (ip); \
                CREATE TABLE pt (id integer NOT NULL, k integer NOT NULL, v integer, \
                CONSTRAINT pt_pkey PRIMARY KEY (id, k)) PARTITION BY LIST (k); \
                CREATE TABLE p1 PARTITION OF pt FOR VALUES IN (1); \
                CREATE TABLE p3 (id integer NOT NULL, k integer NOT NULL, v integer, \
                CONSTRAINT p3_other PRIMARY KEY (id, k)); \
                ALTER TABLE pt ATTACH PARTITION p3 FOR VALUES IN (3);";
    let change = "ALTER TABLE ip ADD CONSTRAINT ip_v_check CHECK (v > 0); \
                  ALTER TABLE pt ADD CONSTRAINT pt_v_check CHECK (v > 0); \
                  ALTER TABLE pt ADD CONSTRAINT pt_v_fk FOREIGN KEY (v) REFERENCES ref (id); \
                  ALTER TABLE pt ADD CONSTRAINT pt_v_key UNIQUE (v, k); \
                  CREATE INDEX pt_v_idx ON pt (v);";
    // Identity on a partitioned table: on Postgres 15 and 16 its preflight
    // refuses it (S30-7), as identity.rs checks.
    let probe = database("").await;
    let major = common::major(probe.session().client()).await;
    probe.drop().await.unwrap();
    let identity = if major >= 17 {
        "ALTER TABLE pt ALTER COLUMN id ADD GENERATED BY DEFAULT AS IDENTITY;"
    } else {
        ""
    };
    let mut a = database(tree).await;
    let mut b = database(&format!("{tree} {change} {identity}")).await;
    let (before, after) = (a.read().await.unwrap(), b.read().await.unwrap());
    let ops = diff(&before, &after);
    let on: BTreeSet<(&str, &str)> = ops
        .iter()
        .map(|op| (op.table().unwrap().name.as_str(), op.name()))
        .collect();
    assert_eq!(ops.len(), if major >= 17 { 6 } else { 5 }, "{on:?}");
    assert!(on.iter().all(|(t, _)| *t == "ip" || *t == "pt"), "{on:?}");
    let up = plan(ops);
    apply(a.session().client(), &up).await;
    assert_eq!(a.read().await.unwrap(), after);
    apply(a.session().client(), &up.inverse()).await;
    assert_eq!(a.read().await.unwrap(), before);
    b.drop().await.unwrap();

    // The models: plain tables, p1 declaring the key it holds, a partition
    // made with no pk, and p3 declaring p3_pkey where it holds p3_other.
    let models = "CREATE TABLE ref (id integer PRIMARY KEY); \
                  CREATE TABLE ip (id integer NOT NULL, v integer); \
                  CREATE TABLE ic (id integer NOT NULL, v integer); \
                  CREATE TABLE pt (id integer NOT NULL, k integer NOT NULL, v integer, \
                  CONSTRAINT pt_pkey PRIMARY KEY (id, k)); \
                  CREATE TABLE p1 (id integer NOT NULL, k integer NOT NULL, v integer, \
                  CONSTRAINT p1_pkey PRIMARY KEY (id, k)); \
                  CREATE TABLE p2 (id integer NOT NULL, k integer NOT NULL, v integer); \
                  CREATE TABLE p3 (id integer NOT NULL, k integer NOT NULL, v integer, \
                  CONSTRAINT p3_pkey PRIMARY KEY (id, k));";
    run(
        a.session().client(),
        "CREATE TABLE p2 PARTITION OF pt FOR VALUES IN (2);",
    )
    .await;
    let mut m = database(models).await;
    let declared = m.read().await.unwrap();
    let live = a.read().await.unwrap();
    let ops = diff(&live, &declared);
    assert_eq!(ops.len(), 1, "{ops:?}");
    assert_eq!(ops[0].name(), "change_primary_key");
    assert_eq!(ops[0].table().unwrap().name, "p3");
    assert_eq!(
        ops[0].sql(),
        ["ALTER TABLE \"public\".\"p3\" RENAME CONSTRAINT \"p3_other\" TO \"p3_pkey\""]
    );
    let up = plan(ops);
    apply(a.session().client(), &up).await;
    let renamed = a.read().await.unwrap();
    assert!(renamed.matches(&declared));
    assert!(diff(&renamed, &declared).is_empty());
    apply(a.session().client(), &up.inverse()).await;
    assert_eq!(a.read().await.unwrap(), live);

    // A comment on a partition's held key is compared (S30-15): one the
    // model doesn't declare gives one op, on that partition, which takes it
    // off, and its inverse puts it back.
    run(
        a.session().client(),
        "COMMENT ON CONSTRAINT p1_pkey ON p1 IS 'held';",
    )
    .await;
    let commented = a.read().await.unwrap();
    assert!(
        !commented.tables[&QualifiedName::new("public", "p1")]
            .matches(&declared.tables[&QualifiedName::new("public", "p1")])
    );
    let on_p1 = |ops: Vec<Op>| -> Vec<Op> {
        ops.into_iter()
            .filter(|op| op.table().unwrap().name == "p1")
            .collect()
    };
    let ops = on_p1(diff(&commented, &declared));
    assert_eq!(ops.len(), 1, "{ops:?}");
    assert_eq!(ops[0].name(), "change_primary_key");
    let up = plan(ops);
    check_ops(a.session().client(), &up, "held key comment").await;
    assert!(on_p1(diff(&a.read().await.unwrap(), &declared)).is_empty());
    check_ops(a.session().client(), &up.inverse(), "held key comment").await;
    assert_eq!(a.read().await.unwrap(), commented);
    m.drop().await.unwrap();
    a.drop().await.unwrap();
}

/// `gc`'s statistics targets on `keep` and `plain`, and the extended
/// statistics in the database.
async fn carried(client: &Client) -> (Vec<String>, Vec<String>) {
    let r = client
        .query_one(
            "SELECT (SELECT array_agg(a.attname::text || '=' || a.attstattarget::text \
             ORDER BY a.attname) FROM pg_attribute a WHERE a.attrelid = 'gc'::regclass \
             AND a.attname IN ('keep', 'plain')), \
             (SELECT array_agg(stxname::text ORDER BY stxname) FROM pg_statistic_ext)",
            &[],
        )
        .await
        .unwrap();
    (r.get(0), r.get(1))
}

// What a column dropped and added back carries (S30-1): its statistics
// target and the extended statistics that name it, with the grant and the
// comment the schema compares, up and down; on Postgres 15 and 16 that
// includes a changed expression, which 17 and 18 change in place.
// covers: R-0553, T-0119
#[tokio::test]
async fn a_rebuilt_column_keeps_what_it_carries() {
    grantee().await;
    let case = CASES
        .iter()
        .find(|c| c.name == "generated columns")
        .unwrap();
    let (mut db, before, after) = sides(case).await;
    let up = plan(diff(&before, &after));
    let want = (
        vec!["keep=50".to_owned(), "plain=40".to_owned()],
        vec!["gc_st".to_owned(), "gc_st2".to_owned()],
    );
    assert_eq!(carried(db.session().client()).await, want);
    apply(db.session().client(), &up).await;
    assert_eq!(carried(db.session().client()).await, want, "up");
    assert_eq!(db.read().await.unwrap(), after);
    apply(db.session().client(), &up.inverse()).await;
    assert_eq!(carried(db.session().client()).await, want, "down");
    assert_eq!(db.read().await.unwrap(), before);
    db.drop().await.unwrap();
}

// Postgres 18's virtual generated column, which has no DROP EXPRESSION:
// one that stops being generated is copied into a plain column of its
// name, keeping its values, its grant and its comment, and a CHECK on it
// is rebuilt; its inverse makes it virtual again. Before 18 the server
// refuses VIRTUAL, so the state can't arise there.
// covers: T-0119, R-0553, R-0556
#[tokio::test]
async fn a_virtual_column_that_stops_being_generated_keeps_its_values() {
    grantee().await;
    let probe = database("").await;
    let major = common::major(probe.session().client()).await;
    let refused = probe
        .session()
        .client()
        .batch_execute("CREATE TABLE x (a integer, v integer GENERATED ALWAYS AS (a) VIRTUAL);")
        .await
        .is_err();
    probe.drop().await.unwrap();
    if major < 18 {
        assert!(refused, "Postgres {major} took VIRTUAL");
        return;
    }
    let case = Case {
        name: "virtual",
        before: "CREATE TABLE vt (a integer, v integer GENERATED ALWAYS AS (a * 3) VIRTUAL, \
                 CONSTRAINT vt_v_check CHECK (v < 100)); COMMENT ON COLUMN vt.v IS 'v'; \
                 GRANT SELECT (v) ON vt TO morm_s30_grantee;",
        after: "CREATE TABLE vt (a integer, v integer, CONSTRAINT vt_v_check CHECK (v < 100)); \
                COMMENT ON COLUMN vt.v IS 'v'; GRANT SELECT (v) ON vt TO morm_s30_grantee;",
        rows: "INSERT INTO vt (a) VALUES (1), (2);",
        kinds: &["drop_expression"],
    };
    let (mut db, before, after) = sides(&case).await;
    let up = plan(diff(&before, &after));
    let names: Vec<&str> = up.ops().map(Op::name).collect();
    assert_eq!(
        names,
        ["drop_constraint", "drop_expression", "add_constraint"]
    );
    run(db.session().client(), case.rows).await;
    check_ops(db.session().client(), &up, case.name).await;
    assert_eq!(db.read().await.unwrap(), after);
    let rows: Vec<String> = db
        .session()
        .client()
        .query("SELECT ROW(a, v)::text FROM vt ORDER BY 1", &[])
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(rows, ["(1,3)", "(2,6)"]);
    check_ops(db.session().client(), &up.inverse(), case.name).await;
    assert_eq!(db.read().await.unwrap(), before);
    db.drop().await.unwrap();
}

// Postgres 18's NOT NULL ... NOT VALID: a column whose NOT NULL isn't
// validated gives one op that validates it, and its inverse puts it back
// NOT VALID, each moving the database between both states exactly. Before
// 18 the server refuses the form, so the state can't arise there.
// covers: T-0119, R-0553
#[tokio::test]
async fn a_not_valid_not_null_is_validated_and_back() {
    let probe = database("").await;
    let major = common::major(probe.session().client()).await;
    let refused = probe
        .session()
        .client()
        .batch_execute("CREATE TABLE x (v integer); ALTER TABLE x ADD CONSTRAINT x_v_not_null NOT NULL v NOT VALID;")
        .await
        .is_err();
    probe.drop().await.unwrap();
    if major < 18 {
        assert!(refused, "Postgres {major} took NOT NULL ... NOT VALID");
        return;
    }
    let case = Case {
        name: "not valid",
        before: "CREATE TABLE nv (id integer, v integer); INSERT INTO nv VALUES (1, 1); \
                 ALTER TABLE nv ADD CONSTRAINT nv_v_not_null NOT NULL v NOT VALID;",
        after: "CREATE TABLE nv (id integer, v integer NOT NULL);",
        rows: "INSERT INTO nv VALUES (2, 2);",
        kinds: &["validate_not_null"],
    };
    let (mut db, before, after) = sides(&case).await;
    let up = plan(diff(&before, &after));
    let names: Vec<&str> = up.ops().map(Op::name).collect();
    assert_eq!(names, ["validate_not_null"]);
    run(db.session().client(), case.rows).await;
    check_ops(db.session().client(), &up, case.name).await;
    assert_eq!(db.read().await.unwrap(), after);
    check_ops(db.session().client(), &up.inverse(), case.name).await;
    assert_eq!(db.read().await.unwrap(), before);
    apply(db.session().client(), &up).await;
    assert_eq!(db.read().await.unwrap(), after);
    db.drop().await.unwrap();
}

// Step 32's renames, which a rename decision or a `was` gives, and the
// names a table's rename carries (question 4): each takes the locks it
// declares and reads as done after, up and down, and the down puts every
// name back.
// covers: R-0554, R-0557, R-0587
#[tokio::test]
async fn renames_take_the_locks_they_declare_and_read_as_done_after() {
    use morm_migrate::ops::Renamed;
    let mut db = database(
        "CREATE TABLE t (id serial PRIMARY KEY, a integer CONSTRAINT \"__CHK_t_a__\" CHECK (a > 0));
         CREATE INDEX \"__IDX_t_a_btree__\" ON t (a);
         INSERT INTO t (a) VALUES (1), (2);",
    )
    .await;
    let before = db.read().await.unwrap();
    let t = QualifiedName::new("public", "t");
    let u = QualifiedName::new("public", "u");
    let carried = |what, from: &str, to: &str| {
        Op::new(OpKind::RenameObject {
            table: u.clone(),
            what,
            from: from.into(),
            to: to.into(),
            restores: false,
        })
    };
    let up = plan(vec![
        carried(Renamed::Constraint, "t_pkey", "u_pkey"),
        carried(Renamed::Constraint, "__CHK_t_a__", "__CHK_u_a__"),
        carried(Renamed::Index, "__IDX_t_a_btree__", "__IDX_u_a_btree__"),
        carried(Renamed::Sequence, "t_id_seq", "u_id_seq"),
        Op::new(OpKind::RenameColumn {
            table: u.clone(),
            from: "a".into(),
            to: "b".into(),
            restores: false,
        }),
        Op::new(OpKind::RenameTable {
            from: t,
            to: "u".into(),
            restores: false,
        }),
    ]);
    // The table's first, then the names it carries, then its columns'.
    let names: Vec<&str> = up.ops().map(Op::name).collect();
    assert_eq!(names.first(), Some(&"rename_table"));
    assert_eq!(names.last(), Some(&"rename_column"));
    let mut carried: Vec<&str> = names[1..5].to_vec();
    carried.sort();
    assert_eq!(
        carried,
        [
            "rename_constraint",
            "rename_constraint",
            "rename_index",
            "rename_sequence"
        ]
    );
    // The down: the column's back first, the table's last.
    let down: Vec<&str> = up.inverse().ops().map(Op::name).collect();
    assert_eq!(down.first(), Some(&"rename_column"));
    assert_eq!(down.last(), Some(&"rename_table"));
    let client = db.session().client();
    check_ops(client, &up, "renames").await;
    check_ops(client, &up.inverse(), "renames: down").await;
    assert_eq!(db.read().await.unwrap(), before);
    db.drop().await.unwrap();
}
