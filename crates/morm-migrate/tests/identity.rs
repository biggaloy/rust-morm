//! Step 30 on a real Postgres: identity added to a column that already has
//! a default, such as `serial`'s, in one op that carries the old
//! sequence's position, name, privileges and comment, and its inverse
//! (R-1199); the preflight that refuses either while something else uses
//! the sequence (R-1200); a backend killed inside either (T-0274); and the
//! values a dropped identity leaves, which end with their table or column
//! (S30-28).

mod common;

use std::time::Duration;

use common::{database, keep_stored, role, run};
use morm_migrate::ops::{Op, OpKind, StoredValue};
use morm_migrate::plan::{Plan, plan};
use morm_migrate::scratch::ScratchDb;
use morm_migrate::{Error, Schema, diff};
use tokio_postgres::Client;

const GRANTEE: &str = "morm_t0274";

/// Runs each step of `plan` in one transaction, keeping the values its ops
/// leave for their inverses as `migrate` would.
async fn apply(client: &Client, plan: &Plan) {
    for step in &plan.steps {
        run(client, "BEGIN").await;
        for s in step.statements() {
            run(client, &s).await;
        }
        keep_stored(client, step).await;
        run(client, "COMMIT").await;
    }
}

/// The schema `sql` builds.
async fn schema_of(sql: &str) -> Schema {
    let mut db = database(sql).await;
    let s = db.read().await.unwrap();
    db.drop().await.unwrap();
    s
}

/// The live database, built by `live`, and the plan to the schema `model`
/// builds, which must be the one op of `kind`.
async fn setup(live: &str, model: &str, kind: &str) -> (ScratchDb, Schema, Plan) {
    let after = schema_of(model).await;
    let mut db = database(live).await;
    let before = db.read().await.unwrap();
    let up = plan(diff(&before, &after));
    let names: Vec<&str> = up.ops().map(Op::name).collect();
    assert!(names.contains(&kind), "{names:?}");
    (db, before, up)
}

async fn one<T: for<'a> tokio_postgres::types::FromSql<'a>>(client: &Client, sql: &str) -> T {
    client
        .query_one(sql, &[])
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e:?}"))
        .get(0)
}

async fn insert(client: &Client, table: &str) -> i64 {
    one(
        client,
        &format!("INSERT INTO {table} (v) VALUES (0) RETURNING id::bigint"),
    )
    .await
}

/// The sequences in the database, by name.
async fn sequences(client: &Client) -> Vec<String> {
    client
        .query(
            "SELECT relname::text FROM pg_class WHERE relkind = 'S' ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.get(0))
        .collect()
}

/// The sequence `table`'s `column` depends on with `deptype`.
async fn dependent_sequence(client: &Client, table: &str, deptype: &str) -> Option<String> {
    client
        .query_opt(
            &format!(
                "SELECT d.objid::regclass::text FROM pg_depend d JOIN pg_attribute a \
                 ON a.attrelid = d.refobjid AND a.attnum = d.refobjsubid \
                 WHERE d.classid = 'pg_class'::regclass AND d.refobjid = '{table}'::regclass \
                 AND a.attname = 'id' AND d.deptype = '{deptype}'"
            ),
            &[],
        )
        .await
        .unwrap()
        .map(|r| r.get(0))
}

/// The grant and the comment R-1199 carries, on `sequence`.
async fn carried(client: &Client, sequence: &str) {
    let ok: bool = one(
        client,
        &format!(
            "SELECT has_sequence_privilege('{GRANTEE}', '{sequence}', 'SELECT') \
             AND has_sequence_privilege('{GRANTEE}', '{sequence}', 'UPDATE') \
             AND NOT has_sequence_privilege('{GRANTEE}', '{sequence}', 'USAGE')"
        ),
    )
    .await;
    assert!(ok, "{sequence} lost its grant");
    let note: Option<String> = one(
        client,
        &format!("SELECT obj_description('{sequence}'::regclass, 'pg_class')"),
    )
    .await;
    assert_eq!(note.as_deref(), Some("keys"));
}

// A serial key holding rows whose highest were deleted, with privileges and
// a comment on its sequence: the op, under each kind, runs in one
// transaction and leaves one sequence, the identity's, under the old name,
// with the grant and the comment, which pg_get_serial_sequence returns, and
// the next insert takes the value after the highest the old sequence gave.
// The inverse rebuilds the old sequence under its name with its definition,
// owner, privileges and comment, OWNED BY the column, puts the default back,
// and the next insert again takes a key never given; the op run again
// carries the position once more.
// covers: T-0274, R-1199
#[tokio::test]
async fn a_serial_key_gets_identity_and_back_with_its_sequence() {
    role(GRANTEE, "NOLOGIN").await;
    for kind in ["BY DEFAULT", "ALWAYS"] {
        let live = format!(
            "CREATE TABLE t (id serial PRIMARY KEY, v integer); \
             INSERT INTO t (v) SELECT g FROM generate_series(1, 5) g; \
             DELETE FROM t WHERE id > 3; \
             GRANT SELECT, UPDATE ON SEQUENCE t_id_seq TO {GRANTEE}; \
             COMMENT ON SEQUENCE t_id_seq IS 'keys';"
        );
        let model = format!(
            "CREATE TABLE t (id integer GENERATED {kind} AS IDENTITY PRIMARY KEY, v integer);"
        );
        let (mut db, before, up) = setup(&live, &model, "replace_default_with_identity").await;
        assert_eq!(up.steps.len(), 1, "one transaction");
        assert_eq!(up.ops().count(), 1);
        let client = db.session().client();
        apply(client, &up).await;
        assert_eq!(sequences(client).await, ["t_id_seq"]);
        assert_eq!(
            dependent_sequence(client, "t", "i").await.as_deref(),
            Some("t_id_seq")
        );
        let serial: String = one(client, "SELECT pg_get_serial_sequence('t', 'id')").await;
        assert_eq!(serial, "public.t_id_seq");
        carried(client, "t_id_seq").await;
        assert_eq!(insert(client, "t").await, 6, "{kind}");

        let down = up.inverse();
        assert_eq!(down.steps.len(), 1);
        apply(client, &down).await;
        assert_eq!(
            dependent_sequence(client, "t", "a").await.as_deref(),
            Some("t_id_seq")
        );
        let default: String = one(
            client,
            "SELECT pg_get_expr(adbin, adrelid) FROM pg_attrdef WHERE adrelid = 't'::regclass",
        )
        .await;
        assert_eq!(default, "nextval('t_id_seq'::regclass)");
        carried(client, "t_id_seq").await;
        let owner: bool = one(
            client,
            "SELECT c.relowner = t.relowner FROM pg_class c, pg_class t \
             WHERE c.oid = 't_id_seq'::regclass AND t.oid = 't'::regclass",
        )
        .await;
        assert!(owner);
        assert_eq!(insert(client, "t").await, 7);
        // Its definition, privileges and comment read as before.
        let back = db.read().await.unwrap();
        assert_eq!(back.sequences, before.sequences);
        assert_eq!(back.grants, before.grants);
        assert_eq!(back.tables, before.tables);
        let client = db.session().client();
        apply(client, &up).await;
        assert_eq!(insert(client, "t").await, 8);
        db.drop().await.unwrap();
    }
}

// The same holds for a bigserial key whose sequence kept an old table's
// name, under GENERATED ALWAYS; an unused sequence with its own start on an
// empty table; a constant default, which comes back as it was; and a
// default on a sequence the column doesn't own, which stays, and which the
// inverse only moves forward.
// covers: T-0274, R-1199
#[tokio::test]
async fn renamed_unused_constant_and_shared_sequences() {
    // A bigserial key on a table renamed after its sequence was made.
    let (mut db, before, up) = setup(
        "CREATE TABLE t2old (id bigserial PRIMARY KEY, v integer); \
         INSERT INTO t2old (v) VALUES (1), (2); ALTER TABLE t2old RENAME TO t2;",
        "CREATE TABLE t2 (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, v integer);",
        "replace_default_with_identity",
    )
    .await;
    let client = db.session().client();
    apply(client, &up).await;
    assert_eq!(sequences(client).await, ["t2old_id_seq"]);
    assert_eq!(
        dependent_sequence(client, "t2", "i").await.as_deref(),
        Some("t2old_id_seq")
    );
    assert_eq!(insert(client, "t2").await, 3);
    apply(client, &up.inverse()).await;
    assert_eq!(sequences(client).await, ["t2old_id_seq"]);
    assert_eq!(db.read().await.unwrap().sequences, before.sequences);
    db.drop().await.unwrap();

    // An unused sequence at START 1000 on an empty table.
    let (db, _, up) = setup(
        "CREATE SEQUENCE u_id_seq START 1000; \
         CREATE TABLE u (id bigint NOT NULL DEFAULT nextval('u_id_seq'), v integer); \
         ALTER SEQUENCE u_id_seq OWNED BY u.id;",
        "CREATE TABLE u (id bigint GENERATED BY DEFAULT AS IDENTITY, v integer);",
        "replace_default_with_identity",
    )
    .await;
    let client = db.session().client();
    apply(client, &up).await;
    assert_eq!(insert(client, "u").await, 1000);
    apply(client, &up.inverse()).await;
    assert_eq!(insert(client, "u").await, 1001);
    db.drop().await.unwrap();

    // A constant default, which calls no sequence.
    let (mut db, before, up) = setup(
        "CREATE TABLE z (id bigint NOT NULL DEFAULT 0, v integer); \
         INSERT INTO z VALUES (4, 1);",
        "CREATE TABLE z (id bigint GENERATED BY DEFAULT AS IDENTITY, v integer);",
        "replace_default_with_identity",
    )
    .await;
    let client = db.session().client();
    apply(client, &up).await;
    assert_eq!(insert(client, "z").await, 5);
    apply(client, &up.inverse()).await;
    let default: String = one(
        client,
        "SELECT pg_get_expr(adbin, adrelid) FROM pg_attrdef WHERE adrelid = 'z'::regclass",
    )
    .await;
    assert_eq!(default, "0");
    assert_eq!(db.read().await.unwrap(), before);
    db.drop().await.unwrap();

    // A sequence the column doesn't own: it stays, the identity starts
    // after its last value, and the inverse only moves it forward.
    let (db, _, up) = setup(
        "CREATE SEQUENCE shared_seq; \
         CREATE TABLE n (id bigint NOT NULL DEFAULT nextval('shared_seq'), v integer); \
         SELECT setval('shared_seq', 50); INSERT INTO n (v) VALUES (1);",
        "CREATE SEQUENCE shared_seq; \
         CREATE TABLE n (id bigint GENERATED BY DEFAULT AS IDENTITY, v integer);",
        "replace_default_with_identity",
    )
    .await;
    let client = db.session().client();
    apply(client, &up).await;
    assert_eq!(sequences(client).await, ["n_id_seq", "shared_seq"]);
    assert_eq!(insert(client, "n").await, 52);
    run(client, "SELECT setval('shared_seq', 10)").await;
    apply(client, &up.inverse()).await;
    let next: i64 = one(client, "SELECT nextval('shared_seq')").await;
    assert_eq!(next, 53);
    // Never moved back: ahead of the column, it stays where it is.
    run(client, "SELECT setval('shared_seq', 500)").await;
    apply(client, &up).await;
    apply(client, &up.inverse()).await;
    let next: i64 = one(client, "SELECT nextval('shared_seq')").await;
    assert_eq!(next, 501);
    db.drop().await.unwrap();
}

// A model that goes back from identity to serial gets the inverse as a
// forward op, and it moves the database to exactly the serial schema.
// covers: T-0274, R-1199
#[tokio::test]
async fn a_model_back_to_serial_gets_the_inverse_as_a_forward_op() {
    let after = schema_of("CREATE TABLE b (id serial PRIMARY KEY, v integer);").await;
    let mut db = database(
        "CREATE TABLE b (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, v integer); \
         INSERT INTO b (v) VALUES (1), (2), (3);",
    )
    .await;
    let before = db.read().await.unwrap();
    let up = plan(diff(&before, &after));
    let names: Vec<&str> = up.ops().map(Op::name).collect();
    assert_eq!(names, ["replace_identity_with_default"]);
    apply(db.session().client(), &up).await;
    assert_eq!(db.read().await.unwrap(), after);
    assert_eq!(insert(db.session().client(), "b").await, 4);
    db.drop().await.unwrap();
}

// On Postgres 17 and 18, on a partitioned table with a partition made by
// PARTITION OF and one attached with its own default on the parent's
// sequence, every partition reads the parent's identity after the op,
// inserts through a partition and through the parent get the carried
// values, and the default is back on all three after the inverse. On 15 and
// 16, where the partitions would get no identity, the op, and R-1132's on a
// partitioned table, are refused with exit code 2 before the first step,
// naming the version, the table and its partitions, with nothing changed
// (S30-7); on 17 and 18 R-1132's op gives a partition the identity too.
// covers: T-0274, R-1199, R-1132
#[tokio::test]
async fn a_partitioned_serial_key_gets_identity_on_every_partition() {
    let live = "CREATE TABLE pt (id serial, k integer NOT NULL, v integer) PARTITION BY LIST (k); \
                CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1); \
                CREATE TABLE pb (id integer NOT NULL DEFAULT nextval('pt_id_seq'), \
                k integer NOT NULL, v integer); \
                ALTER TABLE pt ATTACH PARTITION pb FOR VALUES IN (2); \
                INSERT INTO pt (k, v) VALUES (1, 0), (2, 0); INSERT INTO pb (k, v) VALUES (2, 0);";
    let model = "CREATE TABLE pt (id integer GENERATED BY DEFAULT AS IDENTITY, k integer NOT NULL, \
                 v integer) PARTITION BY LIST (k); \
                 CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1); \
                 CREATE TABLE pb (id integer NOT NULL, k integer NOT NULL, v integer); \
                 ALTER TABLE pt ATTACH PARTITION pb FOR VALUES IN (2);";
    let (mut db, before, up) = setup(live, model, "replace_default_with_identity").await;
    let swaps: Vec<&str> = up
        .ops()
        .filter(|op| matches!(op.kind(), OpKind::ReplaceDefaultWithIdentity(_)))
        .map(|op| op.table().unwrap().name.as_str())
        .collect();
    assert_eq!(swaps, ["pt"], "one op, on the parent");
    let client = db.session().client();
    let major = common::major(client).await;
    if major < 17 {
        partitioned_refused(&mut db, &up, major).await;
        db.drop().await.unwrap();
        let live = "CREATE TABLE pt (id integer NOT NULL, k integer NOT NULL, v integer) \
                    PARTITION BY LIST (k); CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1);";
        let (mut db, _, up) = setup(live, model, "add_identity").await;
        partitioned_refused(&mut db, &up, major).await;
        db.drop().await.unwrap();
        return;
    }
    for op in up.ops() {
        for check in op.preflight() {
            check.check(client).await.unwrap();
        }
    }
    apply(client, &up).await;
    let identity: Vec<String> = client
        .query(
            "SELECT c.relname::text || a.attidentity::text FROM pg_attribute a \
             JOIN pg_class c ON c.oid = a.attrelid WHERE c.relname IN ('pt', 'pa', 'pb') \
             AND a.attname = 'id' ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.get(0))
        .collect();
    let defaults: i64 = one(
        client,
        "SELECT count(*) FROM pg_attrdef WHERE adrelid IN ('pt'::regclass, 'pa'::regclass, \
         'pb'::regclass)",
    )
    .await;
    assert_eq!(defaults, 0);
    let mut next = 4;
    assert_eq!(identity, ["pad", "pbd", "ptd"]);
    let through_partition: i64 = one(
        client,
        "INSERT INTO pa (k, v) VALUES (1, 0) RETURNING id::bigint",
    )
    .await;
    assert_eq!(through_partition, next);
    next += 1;
    let through_parent: i64 = one(
        client,
        "INSERT INTO pt (k, v) VALUES (2, 0) RETURNING id::bigint",
    )
    .await;
    assert_eq!(through_parent, next);
    next += 1;
    apply(client, &up.inverse()).await;
    let defaults: i64 = one(
        client,
        "SELECT count(*) FROM pg_attrdef WHERE adrelid IN ('pt'::regclass, 'pa'::regclass, \
         'pb'::regclass)",
    )
    .await;
    assert_eq!(defaults, 3);
    assert_eq!(db.read().await.unwrap(), before);
    let after_inverse: i64 = one(
        client_of(&db),
        "INSERT INTO pb (k, v) VALUES (2, 0) RETURNING id::bigint",
    )
    .await;
    assert_eq!(after_inverse, next);
    db.drop().await.unwrap();

    // R-1132's op on a partitioned table with no default: a row inserted
    // straight into a partition gets the identity's next key.
    let live = "CREATE TABLE pt (id integer NOT NULL, k integer NOT NULL, v integer) \
                PARTITION BY LIST (k); CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1); \
                INSERT INTO pt VALUES (5, 1, 0);";
    let (db, _, up) = setup(live, model, "add_identity").await;
    let client = db.session().client();
    for op in up.ops() {
        for check in op.preflight() {
            check.check(client).await.unwrap();
        }
    }
    apply(client, &up).await;
    let direct: i64 = one(
        client,
        "INSERT INTO pa (k, v) VALUES (1, 0) RETURNING id::bigint",
    )
    .await;
    assert_eq!(direct, 6);
    db.drop().await.unwrap();
}

/// On Postgres 15 and 16: the preflight of `plan`'s identity op on the
/// partitioned table `pt` refuses with exit code 2, naming the version, the
/// column and each partition, with nothing changed.
async fn partitioned_refused(db: &mut ScratchDb, plan: &Plan, major: i32) {
    let before = db.read().await.unwrap();
    let client = db.session().client();
    let mut refusals = 0;
    for op in plan.ops() {
        for check in op.preflight() {
            let Err(e) = check.check(client).await else {
                continue;
            };
            assert_eq!(e.exit_code(), 2, "{e:?}");
            let message = e.to_string();
            assert!(message.contains(&format!("Postgres {major}.")), "{message}");
            assert!(message.contains("\"public\".\"pt\".\"id\""), "{message}");
            assert!(message.contains("pa"), "{message}");
            assert!(message.contains("17 or later"), "{message}");
            refusals += 1;
        }
    }
    assert_eq!(refusals, 1);
    assert_eq!(db.read().await.unwrap(), before, "nothing changed");
}

fn client_of(db: &ScratchDb) -> &Client {
    db.session().client()
}

/// A second connection to `db`.
async fn second(db: &ScratchDb) -> Client {
    morm_tests::connect_to(&format!(
        "{} dbname={}",
        morm_tests::target().dsn,
        db.name()
    ))
    .await
}

/// Runs `plan`'s one step on a connection of its own, holds it inside the
/// step by holding the lock `blocker` takes on another connection, kills
/// the step's backend there, and returns once it's gone.
async fn kill_inside(db: &ScratchDb, plan: &Plan, blocker: &str) {
    let hold = second(db).await;
    run(&hold, "BEGIN").await;
    run(&hold, blocker).await;
    let runner = second(db).await;
    let pid: i32 = one(&runner, "SELECT pg_backend_pid()").await;
    let mut sql = String::from("BEGIN;\n");
    for s in plan.steps[0].statements() {
        sql.push_str(&s);
        sql.push_str(";\n");
    }
    sql.push_str("COMMIT;");
    let task = tokio::spawn(async move { runner.batch_execute(&sql).await });
    let watch = client_of(db);
    loop {
        let waiting: bool = one(
            watch,
            &format!(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE pid = {pid} \
                 AND wait_event_type = 'Lock')"
            ),
        )
        .await;
        if waiting {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let killed: bool = one(watch, &format!("SELECT pg_terminate_backend({pid})")).await;
    assert!(killed);
    assert!(task.await.unwrap().is_err(), "the step was killed");
    run(&hold, "ROLLBACK").await;
}

// A backend killed inside the op, or inside the inverse, leaves the column
// as it was: each is one transaction, and each waits, inside its DO block,
// for a sequence another session holds, until it's killed.
// covers: T-0274, R-1199
#[tokio::test]
async fn a_backend_killed_inside_the_op_or_its_inverse_leaves_the_column() {
    let live = "CREATE TABLE t (id serial PRIMARY KEY, v integer); \
                INSERT INTO t (v) VALUES (1), (2);";
    let model = "CREATE TABLE t (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
                 v integer);";
    let (mut db, before, up) = setup(live, model, "replace_default_with_identity").await;
    kill_inside(&db, &up, "ALTER SEQUENCE t_id_seq INCREMENT BY 1").await;
    assert_eq!(db.read().await.unwrap(), before, "the op left nothing");
    apply(client_of(&db), &up).await;
    let after = db.read().await.unwrap();
    kill_inside(&db, &up.inverse(), "ALTER SEQUENCE t_id_seq INCREMENT BY 1").await;
    assert_eq!(db.read().await.unwrap(), after, "the inverse left nothing");
    apply(client_of(&db), &up.inverse()).await;
    assert_eq!(db.read().await.unwrap(), before);
    assert_eq!(insert(client_of(&db), "t").await, 3);
    db.drop().await.unwrap();
}

/// Checks that one preflight of `plan`'s ops refuses on `client` with exit
/// code 2, naming the sequence, `subject` (the column or the table) and
/// `dependent`, with nothing changed, and that the others pass.
async fn refused(db: &mut ScratchDb, plan: &Plan, sequence: &str, dependent: &str) {
    refused_naming(db, plan, sequence, "\"public\".\"t\".\"id\"", dependent).await;
}

async fn refused_naming(
    db: &mut ScratchDb,
    plan: &Plan,
    sequence: &str,
    subject: &str,
    dependent: &str,
) {
    let before = db.read().await.unwrap();
    let client = db.session().client();
    let mut refusals = 0;
    for op in plan.ops() {
        for check in op.preflight() {
            let Err(e) = check.check(client).await else {
                continue;
            };
            assert!(matches!(e, Error::Refused { .. }), "{e:?}");
            assert_eq!(e.exit_code(), 2);
            let message = e.to_string();
            assert!(message.contains(sequence), "{message}");
            assert!(message.contains(subject), "{message}: {subject}");
            assert!(message.contains(dependent), "{message}: {dependent}");
            refusals += 1;
        }
    }
    assert_eq!(refusals, 1);
    assert_eq!(db.read().await.unwrap(), before, "nothing changed");
}

// The op's preflight refuses it, with exit code 2, naming the sequence, the
// column and each dependent, while anything depends on the sequence the
// column owns other than its default on its table and partitions: another
// table's default, an inheritance child's default, a view, a BEGIN ATOMIC
// function. It reads whatever database it's given, scratch for
// makemigrations and the live one for migrate. The inverse, and any op
// that drops identity, is refused the same way while anything depends on
// the identity's sequence, as rollback's preflight does.
// covers: T-0274, R-1200
#[tokio::test]
async fn a_sequence_something_else_uses_is_refused() {
    let base = "CREATE TABLE t (id serial PRIMARY KEY, v integer);";
    let model = "CREATE TABLE t (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
                 v integer);";
    for (extra, dependent) in [
        (
            "CREATE TABLE other (x integer DEFAULT nextval('t_id_seq'));",
            "default value for column x of table other",
        ),
        (
            "CREATE TABLE child (w integer) INHERITS (t);",
            "default value for column id of table child",
        ),
        (
            "CREATE VIEW peek AS SELECT nextval('t_id_seq') AS n;",
            "rule _RETURN on view peek",
        ),
        (
            "CREATE FUNCTION take() RETURNS bigint LANGUAGE sql \
             BEGIN ATOMIC SELECT nextval('t_id_seq'); END;",
            "function take()",
        ),
    ] {
        let model = if extra.contains("INHERITS") {
            format!("{model} CREATE TABLE child (w integer) INHERITS (t);")
        } else {
            model.to_owned()
        };
        let mut db = database(&format!("{base} {extra}")).await;
        let before = db.read().await.unwrap();
        let after = schema_of(&model).await;
        let up = plan(
            diff(&before, &after)
                .into_iter()
                .filter(|op| matches!(op.kind(), OpKind::ReplaceDefaultWithIdentity(_)))
                .collect(),
        );
        refused(&mut db, &up, "t_id_seq", dependent).await;
        db.drop().await.unwrap();
    }

    // The inverse, on identity's sequence.
    for (extra, dependent) in [
        (
            "CREATE TABLE other (x integer DEFAULT nextval('t_id_seq'));",
            "default value for column x of table other",
        ),
        (
            "CREATE VIEW peek AS SELECT nextval('t_id_seq') AS n;",
            "rule _RETURN on view peek",
        ),
    ] {
        let mut db = database(&format!("{model} {extra}")).await;
        let before = db.read().await.unwrap();
        let after = schema_of(base).await;
        let back = plan(
            diff(&before, &after)
                .into_iter()
                .filter(|op| matches!(op.kind(), OpKind::ReplaceIdentityWithDefault(_)))
                .collect(),
        );
        refused(&mut db, &back, "t_id_seq", dependent).await;
        let plain = schema_of("CREATE TABLE t (id integer NOT NULL PRIMARY KEY, v integer);").await;
        let drop = plan(
            diff(&before, &plain)
                .into_iter()
                .filter(|op| op.name() == "drop_identity")
                .collect(),
        );
        refused(&mut db, &drop, "t_id_seq", dependent).await;
        db.drop().await.unwrap();
    }

    // Any other op that drops identity, or a serial column's sequence, with
    // its column or its table (S30-5): refused the same way before the
    // first step, and let through with nothing else on the sequence.
    for (live, extra, dependent) in [
        (
            model,
            "CREATE VIEW peek AS SELECT nextval('t_id_seq') AS n;",
            "rule _RETURN on view peek",
        ),
        (
            base,
            "CREATE TABLE other (x integer DEFAULT nextval('t_id_seq'));",
            "default value for column x of table other",
        ),
    ] {
        for (to, kind, subject) in [
            (
                "CREATE TABLE t (v integer);",
                "drop_column",
                "column \"public\".\"t\".\"id\"",
            ),
            ("", "drop_table", "table \"public\".\"t\""),
        ] {
            let mut db = database(&format!("{live} {extra}")).await;
            let before = db.read().await.unwrap();
            let after = schema_of(to).await;
            let drop = plan(
                diff(&before, &after)
                    .into_iter()
                    .filter(|op| op.name() == kind && op.table().unwrap().name == "t")
                    .collect(),
            );
            assert_eq!(drop.ops().count(), 1, "{kind}");
            refused_naming(&mut db, &drop, "t_id_seq", subject, dependent).await;
            db.drop().await.unwrap();
            let db = database(live).await;
            for op in drop.ops() {
                for check in op.preflight() {
                    check.check(db.session().client()).await.unwrap();
                }
            }
            db.drop().await.unwrap();
        }
    }
}

/// How the down of a `drop_identity` gets the next value the up read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Given {
    /// Given back from the ledger, as `rollback` does.
    Ledger,
    /// Held by the op, through `Op::with_stored_value`.
    InHand,
    /// This value held by the op instead of the one read.
    Held(&'static str),
    /// Not given.
    Nothing,
}

/// The error code of `result`, or `""`.
fn code(e: &tokio_postgres::Error) -> String {
    e.code().map(|c| c.code().to_owned()).unwrap_or_default()
}

/// Takes identity off `d.id` on the database `live` builds, as the plan
/// to `model` does, after `between` has run there, as a live database moves
/// on after `makemigrations` read it. As `migrate` does, the value the op
/// left is read inside the up's transaction; then, as `rollback` does later,
/// the down runs on a session of its own, given the value as `given` says.
/// Gives the next value the value read holds, and the next key an insert
/// gets after the down, or the down's error code, with the column left
/// without identity.
async fn dropped_and_back(
    live: &str,
    model: &str,
    between: &str,
    given: Given,
) -> (Option<i128>, String) {
    let (next, got, _) = dropped_and_back_with(live, model, between, given, false).await;
    (next, got)
}

/// [`dropped_and_back`], checking, when `grants` is set, that the
/// identity's sequence holds [`GRANTEE`]'s grant and the comment again
/// ([`carried`]) once the down committed, and giving the value read as it
/// is too.
async fn dropped_and_back_with(
    live: &str,
    model: &str,
    between: &str,
    given: Given,
    grants: bool,
) -> (Option<i128>, String, Option<String>) {
    let (db, _, up) = setup(live, model, "drop_identity").await;
    let client = db.session().client();
    run(client, between).await;
    // The identity's sequence's privileges, as text, in order.
    let acl_sql = "SELECT array_agg(x::text ORDER BY x::text)::text FROM pg_class c, \
                   unnest(c.relacl) x WHERE c.oid = pg_get_serial_sequence('d', 'id')::regclass";
    let acl_before: Option<String> = if grants {
        one(client, acl_sql).await
    } else {
        None
    };
    let op = up
        .ops()
        .find(|op| op.name() == "drop_identity")
        .unwrap()
        .clone();
    assert!(
        up.ops()
            .filter(|o| o.name() != "drop_identity")
            .all(|o| o.stored_value().is_none())
    );
    let stored = op.stored_value().unwrap();
    let up = plan(vec![op.clone()]);
    run(client, "BEGIN").await;
    for s in up.steps[0].statements() {
        run(client, &s).await;
    }
    let value = stored.read(client).await.unwrap();
    run(client, "COMMIT").await;
    let next = match &value {
        Some(v) => {
            let text: String = client
                .query_one("SELECT ($1::text::jsonb->>'next')", &[v])
                .await
                .unwrap()
                .get(0);
            Some(text.parse::<i128>().unwrap())
        }
        None => None,
    };
    let identity = "SELECT attidentity::text FROM pg_attribute \
                    WHERE attrelid = 'd'::regclass AND attname = 'id'";
    assert_eq!(one::<String>(client, identity).await, "", "the up left it");
    let down = match given {
        Given::InHand => plan(vec![op.with_stored_value(value.clone().unwrap())]).inverse(),
        Given::Held(held) => plan(vec![op.with_stored_value(held)]).inverse(),
        _ => up.inverse(),
    };
    let later = second(&db).await;
    assert_eq!(stored.read(&later).await.unwrap(), None);
    run(&later, "BEGIN").await;
    if given == Given::Ledger {
        stored
            .give(&later, value.as_deref().unwrap())
            .await
            .unwrap();
    }
    let mut failed = None;
    for s in down.steps[0].statements() {
        if let Err(e) = later.batch_execute(&s).await {
            failed = Some(code(&e));
            break;
        }
    }
    let got = if let Some(failed) = failed {
        run(&later, "ROLLBACK").await;
        assert_eq!(one::<String>(&later, identity).await, "", "nothing changed");
        assert!(sequences(&later).await.is_empty(), "nothing changed");
        failed
    } else {
        run(&later, "COMMIT").await;
        if grants {
            let seq: String = one(&later, "SELECT pg_get_serial_sequence('d', 'id')").await;
            carried(&later, &seq).await;
            if !matches!(given, Given::Held(_)) {
                let acl_after: Option<String> = one(&later, acl_sql).await;
                assert_eq!(acl_after, acl_before, "the same privileges");
            }
        }
        match later
            .query_one("INSERT INTO d (v) VALUES (0) RETURNING id::bigint", &[])
            .await
        {
            Ok(row) => row.get::<_, i64>(0).to_string(),
            Err(e) => code(&e),
        }
    };
    drop(later);
    db.drop().await.unwrap();
    (next, got, value)
}

// drop_identity's undo: the identity's sequence's next value is read on the
// database the op runs on, inside its transaction, under the sequence's
// lock, and the down, given it back, starts the identity from it when it's
// further along than the value after the column's furthest, so a key given
// to a row since deleted isn't given again, even one given after the plan
// was made; a down given nothing refuses with nothing changed. A descending
// identity compares the other way.
// covers: T-0274, R-1132
#[tokio::test]
async fn a_dropped_identity_comes_back_from_the_next_value_read_on_its_database() {
    let model = "CREATE TABLE d (id integer NOT NULL PRIMARY KEY, v integer);";
    let rows = "CREATE TABLE d (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
                v integer); \
                INSERT INTO d (v) SELECT 0 FROM generate_series(1, 5); \
                DELETE FROM d WHERE id > 3;";
    let back = |live: &'static str, between: &'static str, given| async move {
        dropped_and_back(live, model, between, given).await
    };
    assert_eq!(back(rows, "", Given::Ledger).await, (Some(6), "6".into()));
    assert_eq!(back(rows, "", Given::InHand).await, (Some(6), "6".into()));
    // Given nothing, the down refuses and changes nothing.
    assert_eq!(
        back(rows, "", Given::Nothing).await,
        (Some(6), "P0001".into())
    );
    // Keys given and deleted after the plan was made, as on a live database
    // after makemigrations, aren't given again.
    let moved = "INSERT INTO d (v) SELECT 0 FROM generate_series(1, 5); \
                 DELETE FROM d WHERE id > 3;";
    assert_eq!(
        back(rows, moved, Given::Ledger).await,
        (Some(11), "11".into())
    );
    // A sequence set ahead and not yet called, and an unused one with its
    // own start on an empty table.
    let ahead = "SELECT setval(pg_get_serial_sequence('d', 'id'), 40, false);";
    assert_eq!(
        back(rows, ahead, Given::Ledger).await,
        (Some(40), "40".into())
    );
    let unused = "CREATE TABLE d (id integer GENERATED BY DEFAULT AS IDENTITY \
                  (START WITH 1000) PRIMARY KEY, v integer);";
    assert_eq!(
        back(unused, "", Given::Ledger).await,
        (Some(1000), "1000".into())
    );
    // Behind the column's highest, which a row written past the sequence
    // holds, the value after the highest wins.
    let behind = "INSERT INTO d VALUES (9, 0);";
    assert_eq!(
        back(rows, behind, Given::Ledger).await,
        (Some(6), "10".into())
    );
    // A used-up sequence comes back used up: the next insert fails with
    // 2200H, as it would have before the up.
    let used_up = "CREATE TABLE d (id integer GENERATED BY DEFAULT AS IDENTITY \
                   (MAXVALUE 3) PRIMARY KEY, v integer); \
                   INSERT INTO d (v) SELECT 0 FROM generate_series(1, 3); DELETE FROM d;";
    assert_eq!(
        back(used_up, "", Given::Ledger).await,
        (Some(4), "2200H".into())
    );
    // Descending: keys -1 to -5 with -4 and -5 deleted gives -6, where the
    // value after the column's highest, -2, would be a key given before;
    // a row written past the sequence, at -9, gives -10; and a used-up one
    // stays used up.
    let down_rows = "CREATE TABLE d (id integer GENERATED BY DEFAULT AS IDENTITY \
                     (INCREMENT BY -1) PRIMARY KEY, v integer); \
                     INSERT INTO d (v) SELECT 0 FROM generate_series(1, 5); \
                     DELETE FROM d WHERE id < -3;";
    assert_eq!(
        back(down_rows, "", Given::Ledger).await,
        (Some(-6), "-6".into())
    );
    let below = "INSERT INTO d VALUES (-9, 0);";
    assert_eq!(
        back(down_rows, below, Given::Ledger).await,
        (Some(-6), "-10".into())
    );
    let down_used_up = "CREATE TABLE d (id integer GENERATED BY DEFAULT AS IDENTITY \
                        (INCREMENT BY -1 MINVALUE -3) PRIMARY KEY, v integer); \
                        INSERT INTO d (v) SELECT 0 FROM generate_series(1, 3); DELETE FROM d;";
    assert_eq!(
        back(down_used_up, "", Given::Ledger).await,
        (Some(-4), "2200H".into())
    );
}

// drop_identity's undo carries the identity's sequence's privileges and
// comment through the same setting as its next value: with SELECT and
// UPDATE on the sequence granted to a role and a comment on it, the down,
// given the value from the ledger on another session or in hand, leaves the
// identity's new sequence with the same privileges, the role holding both,
// and the comment; a privilege that isn't a sequence's refuses with
// nothing changed.
// covers: T-0274, R-1132
#[tokio::test]
async fn a_dropped_identity_comes_back_with_its_sequences_privileges_and_comment() {
    role(GRANTEE, "NOLOGIN").await;
    let model = "CREATE TABLE d (id integer NOT NULL PRIMARY KEY, v integer);";
    let live = "CREATE TABLE d (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
                v integer); \
                INSERT INTO d (v) SELECT 0 FROM generate_series(1, 5); \
                DELETE FROM d WHERE id > 3; \
                GRANT SELECT, UPDATE ON SEQUENCE d_id_seq TO morm_t0274; \
                COMMENT ON SEQUENCE d_id_seq IS 'keys';";
    for given in [Given::Ledger, Given::InHand] {
        let (next, got, value) = dropped_and_back_with(live, model, "", given, true).await;
        assert_eq!((next, got.as_str()), (Some(6), "6"));
        let value = value.unwrap();
        assert!(value.contains(GRANTEE) && value.contains("keys"), "{value}");
    }
    // Given nothing, the down still refuses and changes nothing.
    let (_, got, _) = dropped_and_back_with(live, model, "", Given::Nothing, false).await;
    assert_eq!(got, "P0001");
    // A privilege that isn't a sequence's, as an edited ledger might hold,
    // refuses with nothing changed.
    let bad = r#"{"next": 6, "grants": [
        {"privilege": "SELECT TO PUBLIC; --", "grantable": false, "grantee": null}]}"#;
    let (_, got, _) = dropped_and_back_with(live, model, "", Given::Held(bad), false).await;
    assert_eq!(got, "P0001");
}

// A role granted on the identity's sequence and dropped between the up and
// the down refuses the down, naming the role, with nothing changed; created
// again, the down runs and gives back every grant and the comment.
// covers: T-0274, R-1132
#[tokio::test]
async fn a_dropped_grantee_refuses_the_down_until_it_is_created_again() {
    const GONE: &str = "morm_t0274_gone";
    role(GRANTEE, "NOLOGIN").await;
    role(GONE, "NOLOGIN").await;
    let model = "CREATE TABLE d (id integer NOT NULL PRIMARY KEY, v integer);";
    let live = format!(
        "CREATE TABLE d (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, v integer); \
         INSERT INTO d (v) SELECT 0 FROM generate_series(1, 5); \
         DELETE FROM d WHERE id > 3; \
         GRANT SELECT, UPDATE ON SEQUENCE d_id_seq TO {GRANTEE}; \
         GRANT SELECT ON SEQUENCE d_id_seq TO {GONE}; \
         COMMENT ON SEQUENCE d_id_seq IS 'keys';"
    );
    let (db, _, up) = setup(&live, model, "drop_identity").await;
    let client = db.session().client();
    let acl_sql = "SELECT array_agg(x::text ORDER BY x::text)::text FROM pg_class c, \
                   unnest(c.relacl) x WHERE c.oid = 'd_id_seq'::regclass";
    let acl_before: Option<String> = one(client, acl_sql).await;
    let op = up
        .ops()
        .find(|op| op.name() == "drop_identity")
        .unwrap()
        .clone();
    let stored = op.stored_value().unwrap();
    let up = plan(vec![op]);
    run(client, "BEGIN").await;
    for s in up.steps[0].statements() {
        run(client, &s).await;
    }
    let value = stored.read(client).await.unwrap().unwrap();
    run(client, "COMMIT").await;
    // The sequence is gone, so its grantee can be dropped.
    run(&common::admin().await, &format!("DROP ROLE {GONE}")).await;

    let down = up.inverse();
    let identity = "SELECT attidentity::text FROM pg_attribute \
                    WHERE attrelid = 'd'::regclass AND attname = 'id'";
    let later = second(&db).await;
    // As rollback runs it: the value given, then the down, in one
    // transaction, rolled back when a statement fails.
    let attempt = async || -> Result<(), tokio_postgres::Error> {
        run(&later, "BEGIN").await;
        stored.give(&later, &value).await.unwrap();
        for s in down.steps[0].statements() {
            if let Err(e) = later.batch_execute(&s).await {
                run(&later, "ROLLBACK").await;
                return Err(e);
            }
        }
        run(&later, "COMMIT").await;
        Ok(())
    };
    let e = attempt().await.expect_err("refused");
    assert_eq!(code(&e), "P0001");
    let message = e.as_db_error().unwrap().message().to_owned();
    assert!(message.contains(GONE), "{message}");
    assert_eq!(one::<String>(&later, identity).await, "", "nothing changed");
    assert!(sequences(&later).await.is_empty(), "nothing changed");

    // Created again, the down runs and gives back every grant.
    role(GONE, "NOLOGIN").await;
    attempt().await.unwrap();
    let acl_after: Option<String> = one(&later, acl_sql).await;
    assert_eq!(acl_after, acl_before, "every grant back");
    carried(&later, "d_id_seq").await;
    let gone_holds: bool = one(
        &later,
        &format!("SELECT has_sequence_privilege('{GONE}', 'd_id_seq', 'SELECT')"),
    )
    .await;
    assert!(gone_holds);
    assert_eq!(insert(&later, "d").await, 6);
    drop(later);
    db.drop().await.unwrap();
}

// A descending identity never gives a key twice: R-1132's op, on a column
// holding -1 to -3, starts after the lowest; R-1199's op, on a default on a
// descending sequence the column owns holding -1 to -3 after -4 and -5 were
// deleted, gives -6, its inverse -7 and the op again -8; and a descending
// sequence the column doesn't own is only moved further along.
// covers: T-0274, R-1132, R-1199
#[tokio::test]
async fn a_descending_identity_never_gives_a_key_twice() {
    let (db, _, up) = setup(
        "CREATE TABLE a (id integer NOT NULL PRIMARY KEY, v integer); \
         INSERT INTO a VALUES (-1, 0), (-2, 0), (-3, 0);",
        "CREATE TABLE a (id integer GENERATED BY DEFAULT AS IDENTITY (INCREMENT BY -1) \
         PRIMARY KEY, v integer);",
        "add_identity",
    )
    .await;
    let client = db.session().client();
    apply(client, &up).await;
    assert_eq!(insert(client, "a").await, -4);
    db.drop().await.unwrap();

    let (db, _, up) = setup(
        "CREATE SEQUENCE t_id_seq AS integer INCREMENT BY -1; \
         CREATE TABLE t (id integer NOT NULL DEFAULT nextval('t_id_seq') PRIMARY KEY, \
         v integer); ALTER SEQUENCE t_id_seq OWNED BY t.id; \
         INSERT INTO t (v) SELECT 0 FROM generate_series(1, 5); \
         DELETE FROM t WHERE id < -3;",
        "CREATE TABLE t (id integer GENERATED BY DEFAULT AS IDENTITY (INCREMENT BY -1) \
         PRIMARY KEY, v integer);",
        "replace_default_with_identity",
    )
    .await;
    let client = db.session().client();
    apply(client, &up).await;
    assert_eq!(insert(client, "t").await, -6);
    apply(client, &up.inverse()).await;
    assert_eq!(insert(client, "t").await, -7);
    apply(client, &up).await;
    assert_eq!(insert(client, "t").await, -8);
    db.drop().await.unwrap();

    let (db, _, up) = setup(
        "CREATE SEQUENCE shared_seq INCREMENT BY -1; \
         CREATE TABLE n (id bigint NOT NULL DEFAULT nextval('shared_seq'), v integer); \
         SELECT setval('shared_seq', -50); INSERT INTO n (v) VALUES (1);",
        "CREATE SEQUENCE shared_seq INCREMENT BY -1; \
         CREATE TABLE n (id bigint GENERATED BY DEFAULT AS IDENTITY (INCREMENT BY -1), \
         v integer);",
        "replace_default_with_identity",
    )
    .await;
    let client = db.session().client();
    apply(client, &up).await;
    assert_eq!(insert(client, "n").await, -52);
    run(client, "SELECT setval('shared_seq', -10)").await;
    apply(client, &up.inverse()).await;
    let next: i64 = one(client, "SELECT nextval('shared_seq')").await;
    assert_eq!(next, -53);
    // Never moved back: further along than the column, it stays.
    run(client, "SELECT setval('shared_seq', -500)").await;
    apply(client, &up).await;
    apply(client, &up.inverse()).await;
    let next: i64 = one(client, "SELECT nextval('shared_seq')").await;
    assert_eq!(next, -501);
    db.drop().await.unwrap();
}

// S30-17: rolling back the diff's add_identity and migrating again gives
// no deleted key: with keys 1 to 5 given and 4 and 5 deleted, the down's
// drop_identity leaves the next value, the grant and the comment, which
// rollback records before its step commits; migrate, on a session of its
// own, gives them to the re-up's add_identity, and the next insert gets 6,
// not 4, with the grant and the comment back. Given in hand it's the same.
// covers: T-0274, R-1132
#[tokio::test]
async fn a_rolled_back_identity_added_again_gives_no_deleted_key() {
    role(GRANTEE, "NOLOGIN").await;
    for in_hand in [false, true] {
        let (db, _, up) = setup(
            "CREATE TABLE t (id bigint PRIMARY KEY, v integer);",
            "CREATE TABLE t (id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
             v integer);",
            "add_identity",
        )
        .await;
        let add = up
            .ops()
            .find(|op| op.name() == "add_identity")
            .unwrap()
            .clone();
        let given = add.given_value().unwrap();
        let client = db.session().client();
        let up = plan(vec![add.clone()]);
        run(client, "BEGIN").await;
        for s in up.steps[0].statements() {
            run(client, &s).await;
        }
        run(client, "COMMIT").await;
        run(
            client,
            &format!(
                "INSERT INTO t (v) SELECT 0 FROM generate_series(1, 5); \
                 DELETE FROM t WHERE id > 3; \
                 GRANT SELECT, UPDATE ON SEQUENCE t_id_seq TO {GRANTEE}; \
                 COMMENT ON SEQUENCE t_id_seq IS 'keys';"
            ),
        )
        .await;
        // The down, as rollback runs it, reading what drop_identity left
        // before its step commits.
        let down = up.inverse();
        let dropping = down.ops().next().unwrap();
        assert_eq!(dropping.name(), "drop_identity");
        assert_eq!(dropping.stored_value().unwrap(), given);
        let rolled = second(&db).await;
        run(&rolled, "BEGIN").await;
        for s in down.steps[0].statements() {
            run(&rolled, &s).await;
        }
        let value = given.read(&rolled).await.unwrap().unwrap();
        run(&rolled, "COMMIT").await;
        drop(rolled);
        // The re-up, as migrate runs it, on a session of its own.
        let again = second(&db).await;
        run(&again, "BEGIN").await;
        let reup = if in_hand {
            plan(vec![add.clone().with_stored_value(value.clone())])
        } else {
            given.give(&again, &value).await.unwrap();
            up.clone()
        };
        for s in reup.steps[0].statements() {
            run(&again, &s).await;
        }
        run(&again, "COMMIT").await;
        assert_eq!(insert(&again, "t").await, 6, "in hand: {in_hand}");
        carried(&again, "t_id_seq").await;
        drop(again);
        db.drop().await.unwrap();
    }
}

/// Runs `plan` on its own connection to `db`, a step per transaction, as
/// `migrate` and `rollback` do under Q6 (a): before each step it gives
/// each op that reads a stored value the latest value `ledger` holds for
/// its setting, from any migration and either command, and before the step
/// commits it records, in op order, the empty value for each setting an op
/// ends that the ledger holds (S30-28) and each value an op leaves.
async fn run_recorded(db: &ScratchDb, plan: &Plan, ledger: &mut Vec<(String, String)>) {
    let client = second(db).await;
    for step in &plan.steps {
        run(&client, "BEGIN").await;
        for op in &step.ops {
            let Some(given) = op.given_value() else {
                continue;
            };
            let latest = ledger.iter().rev().find(|(s, _)| s == given.setting());
            if let Some((_, value)) = latest {
                given.give(&client, value).await.unwrap();
            }
        }
        for s in step.statements() {
            run(&client, &s).await;
        }
        for op in &step.ops {
            for ended in op.ended_values() {
                if ledger.iter().any(|(s, _)| s == ended.setting()) {
                    ledger.push((ended.setting().to_owned(), StoredValue::EMPTY.to_owned()));
                }
            }
            if let Some(stored) = op.stored_value()
                && let Some(value) = stored.read(&client).await.unwrap()
            {
                ledger.push((stored.setting().to_owned(), value));
            }
        }
        run(&client, "COMMIT").await;
    }
}

// Q6 (a): a chain of identity changes on one column under rollback --to.
// Migration 1 takes identity off, 2 adds it, 3 takes it off again; keys
// are given and deleted under each identity. rollback --to before 1 runs
// 3's, 2's and 1's downs, each given the latest value the ledger holds
// for the column's setting: 1's down gets what 2's down recorded, so the
// next insert is past every key given. Given 1's own migrate record
// instead, the down would give a deleted key again, so the rule matters.
// covers: T-0274, R-1132
#[tokio::test]
async fn a_chain_of_identity_changes_rolled_back_gives_no_deleted_key() {
    let on = "CREATE TABLE t (id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
              v integer);";
    let off = "CREATE TABLE t (id bigint PRIMARY KEY, v integer);";
    let (db, on_schema, off_up) = setup(
        &format!("{on} INSERT INTO t (v) SELECT 0 FROM generate_series(1, 3);"),
        off,
        "drop_identity",
    )
    .await;
    let off_schema = schema_of(off).await;
    let on_up = plan(diff(&off_schema, &on_schema));
    assert_eq!(
        on_up.ops().map(Op::name).collect::<Vec<_>>(),
        ["add_identity"]
    );
    let client = client_of(&db);
    let mut ledger = Vec::new();
    // migrate 1, 2 and 3.
    run_recorded(&db, &off_up, &mut ledger).await;
    let first = ledger.last().unwrap().1.clone();
    run_recorded(&db, &on_up, &mut ledger).await;
    run(
        client,
        "INSERT INTO t (v) SELECT 0 FROM generate_series(1, 5)",
    )
    .await;
    assert_eq!(one::<i64>(client, "SELECT max(id) FROM t").await, 8);
    run(client, "DELETE FROM t WHERE id > 5").await;
    run_recorded(&db, &off_up, &mut ledger).await;
    // rollback --to before 1: 3's down, then 2's, then 1's.
    run_recorded(&db, &off_up.inverse(), &mut ledger).await;
    assert_eq!(insert(client, "t").await, 9);
    assert_eq!(insert(client, "t").await, 10);
    run(client, "DELETE FROM t WHERE id > 5").await;
    run_recorded(&db, &on_up.inverse(), &mut ledger).await;
    // What 1's down would give with 1's own record: a deleted key.
    let given = off_up
        .inverse()
        .ops()
        .next()
        .unwrap()
        .given_value()
        .unwrap();
    run(client, "BEGIN").await;
    given.give(client, &first).await.unwrap();
    for s in off_up.inverse().steps[0].statements() {
        run(client, &s).await;
    }
    assert_eq!(insert(client, "t").await, 6);
    run(client, "ROLLBACK").await;
    run_recorded(&db, &off_up.inverse(), &mut ledger).await;
    assert_eq!(insert(client, "t").await, 11);
    assert_eq!(ledger.len(), 3, "{ledger:?}");
    db.drop().await.unwrap();
}

// S30-20: on every version, Postgres 15 and 16 among them, taking identity
// off a partitioned table's column and running the down restores the state
// before the up: each relation's attidentity, the catalog reader's schema
// and the next key through the parent, and an insert straight into a
// partition does what it did before. Neither preflight refuses.
// covers: T-0274, R-1132
#[tokio::test]
async fn a_partitioned_identity_dropped_comes_back_as_it_was() {
    let live = "CREATE TABLE pt (id integer GENERATED BY DEFAULT AS IDENTITY, \
                k integer NOT NULL, v integer) PARTITION BY LIST (k); \
                CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1); \
                CREATE TABLE pb PARTITION OF pt FOR VALUES IN (2); \
                INSERT INTO pt (k, v) VALUES (1, 0), (2, 0), (1, 0); \
                DELETE FROM pt WHERE id = 3;";
    let model = "CREATE TABLE pt (id integer NOT NULL, k integer NOT NULL, v integer) \
                 PARTITION BY LIST (k); \
                 CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1); \
                 CREATE TABLE pb PARTITION OF pt FOR VALUES IN (2);";
    let (mut db, before, up) = setup(live, model, "drop_identity").await;
    let identity = "SELECT string_agg(c.relname::text || ':' || a.attidentity::text, ' ' \
                    ORDER BY c.relname) FROM pg_attribute a JOIN pg_class c \
                    ON c.oid = a.attrelid WHERE c.relname IN ('pt', 'pa', 'pb') \
                    AND a.attname = 'id'";
    let client = db.session().client();
    let major = common::major(client).await;
    let identity_before: String = one(client, identity).await;
    let direct_before = direct_insert(client).await;
    let down = up.inverse();
    for op in up.ops().chain(down.ops()) {
        for check in op.preflight() {
            check.check(client).await.unwrap();
        }
    }
    apply(client, &up).await;
    assert_ne!(one::<String>(client, identity).await, identity_before);
    apply(client, &down).await;
    assert_eq!(
        one::<String>(client, identity).await,
        identity_before,
        "Postgres {major}"
    );
    let direct_after = direct_insert(client).await;
    // A key the rolled-back insert took isn't given again.
    let same = match (
        direct_before.strip_prefix("key "),
        direct_after.strip_prefix("key "),
    ) {
        (Some(a), Some(b)) => b.parse::<i64>().unwrap() > a.parse::<i64>().unwrap(),
        (None, None) => direct_before == direct_after,
        _ => false,
    };
    assert!(
        same,
        "Postgres {major}: {direct_before} before, {direct_after} after"
    );
    assert_eq!(db.read().await.unwrap(), before, "Postgres {major}");
    let through_parent: i64 = one(
        client_of(&db),
        "INSERT INTO pt (k, v) VALUES (2, 0) RETURNING id::bigint",
    )
    .await;
    assert!(through_parent >= 4, "Postgres {major}: {through_parent}");
    println!(
        "Postgres {major}: {identity_before}; a direct insert: {direct_before}, then \
         {direct_after}; through the parent: {through_parent}"
    );
    db.drop().await.unwrap();
}

/// What an insert straight into partition `pa` does, rolled back: the key
/// it got, or its error code.
async fn direct_insert(client: &Client) -> String {
    run(client, "BEGIN").await;
    let got = match client
        .query_one(
            "INSERT INTO pa (k, v) VALUES (1, 0) RETURNING id::bigint",
            &[],
        )
        .await
    {
        Ok(row) => format!("key {}", row.get::<_, i64>(0)),
        Err(e) => code(&e),
    };
    run(client, "ROLLBACK").await;
    got
}

// S30-28 (a): a record ends with its table or column. Migration 1 takes
// identity off t.k, recording its next value, a grant to two roles and its
// comment; 2 drops the table, or the column; 3 makes it again under the
// same name; 4 gives it identity. One of the roles is dropped between 1 and
// 4. Dropping and making the table or column each record the empty value,
// so 4 is given it: it runs, with no refusal over the dropped role, its
// sequence holds no old grant and no comment, and its keys start fresh.
// Given 1's record instead, 4 would refuse, naming the dropped role.
// rollback --to before 1 then runs 4's to 1's downs: 1's down is given the
// empty value 3's and 2's downs recorded, and runs as from nothing on the
// emptied table.
// covers: T-0274, R-1132
#[tokio::test]
async fn a_table_or_column_made_again_starts_its_identity_fresh() {
    const GONE: &str = "morm_s3028_gone";
    role(GRANTEE, "NOLOGIN").await;
    for column in [false, true] {
        role(GONE, "NOLOGIN").await;
        let on = "CREATE TABLE t (v integer, k bigint GENERATED BY DEFAULT AS IDENTITY);";
        let off = "CREATE TABLE t (v integer, k bigint NOT NULL);";
        let gone = if column {
            "CREATE TABLE t (v integer);"
        } else {
            ""
        };
        let live = format!(
            "{on} INSERT INTO t (v) SELECT 0 FROM generate_series(1, 5); \
             GRANT SELECT, UPDATE ON SEQUENCE t_k_seq TO {GRANTEE}; \
             GRANT SELECT ON SEQUENCE t_k_seq TO {GONE}; \
             COMMENT ON SEQUENCE t_k_seq IS 'keys';"
        );
        let (db, on_schema, m1) = setup(&live, off, "drop_identity").await;
        let off_schema = schema_of(off).await;
        let gone_schema = schema_of(gone).await;
        let m2 = plan(diff(&off_schema, &gone_schema));
        let m3 = plan(diff(&gone_schema, &off_schema));
        let m4 = plan(diff(&off_schema, &on_schema));
        let names = |p: &Plan| p.ops().map(Op::name).collect::<Vec<_>>();
        let (drop_op, make_op) = if column {
            ("drop_column", "add_column")
        } else {
            ("drop_table", "create_table")
        };
        assert_eq!(names(&m2), [drop_op]);
        assert_eq!(names(&m3), [make_op]);
        assert_eq!(names(&m4), ["add_identity"]);
        let given = m4.ops().next().unwrap().given_value().unwrap();
        for p in [&m2, &m3] {
            let ended = p.ops().next().unwrap().ended_values();
            assert!(ended.contains(&given), "{column}: {ended:?}");
        }
        let client = client_of(&db);
        let mut ledger = Vec::new();
        run_recorded(&db, &m1, &mut ledger).await;
        let first = ledger.last().unwrap().1.clone();
        assert!(first.contains(GONE), "{first}");
        run_recorded(&db, &m2, &mut ledger).await;
        if column {
            // A NOT NULL column with no default goes on an empty table.
            run(client, "DELETE FROM t").await;
        }
        run_recorded(&db, &m3, &mut ledger).await;
        run(&common::admin().await, &format!("DROP ROLE {GONE}")).await;
        // Given 1's record, 4 refuses over the dropped role.
        let later = second(&db).await;
        run(&later, "BEGIN").await;
        given.give(&later, &first).await.unwrap();
        let mut refused = None;
        for s in m4.steps[0].statements() {
            if let Err(e) = later.batch_execute(&s).await {
                refused = Some(e);
                break;
            }
        }
        run(&later, "ROLLBACK").await;
        let e = refused.expect("refused with the old record");
        let message = e.as_db_error().unwrap().message().to_owned();
        assert!(message.contains(GONE), "{message}");
        drop(later);
        // Given the empty value the drop and the make recorded, 4 runs.
        run_recorded(&db, &m4, &mut ledger).await;
        let kept: Vec<&str> = ledger
            .iter()
            .filter(|(s, _)| s == given.setting())
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(
            kept,
            [first.as_str(), StoredValue::EMPTY, StoredValue::EMPTY]
        );
        let fresh: i64 = one(client, "INSERT INTO t (v) VALUES (0) RETURNING k").await;
        assert_eq!(fresh, 1, "{column}: keys start fresh");
        let acl: Option<String> = one(
            client,
            "SELECT relacl::text FROM pg_class WHERE oid = 't_k_seq'::regclass",
        )
        .await;
        assert_eq!(acl, None, "{column}: no old grant");
        let note: Option<String> = one(
            client,
            "SELECT obj_description('t_k_seq'::regclass, 'pg_class')",
        )
        .await;
        assert_eq!(note, None, "{column}: no old comment");
        // rollback --to before 1: 4's, 3's, 2's and 1's downs.
        for p in [&m4, &m3, &m2, &m1] {
            if column && std::ptr::eq(p, &m2) {
                // 2's down adds the NOT NULL column back to an empty table.
                run(client, "DELETE FROM t").await;
            }
            run_recorded(&db, &p.inverse(), &mut ledger).await;
        }
        assert_eq!(ledger.last().unwrap().1, StoredValue::EMPTY);
        let identity: String = one(
            client,
            "SELECT attidentity::text FROM pg_attribute \
             WHERE attrelid = 't'::regclass AND attname = 'k'",
        )
        .await;
        assert_eq!(identity, "d", "{column}");
        let key: i64 = one(client, "INSERT INTO t (v) VALUES (0) RETURNING k").await;
        assert_eq!(key, 1, "{column}: as from nothing, on an empty table");
        db.drop().await.unwrap();
    }
}

// S30-26, by S30-20's rule: on every version, Postgres 15 and 16 among
// them, taking a partitioned table's identity back to serial and running
// the down restores the state before the up: each relation's attidentity,
// the catalog reader's schema and an insert straight into a partition.
// The down's R-1199 op carries no partitioned check, so neither preflight
// refuses.
// covers: T-0274, R-1199
#[tokio::test]
async fn a_partitioned_identity_taken_back_to_serial_comes_back_as_it_was() {
    let live = "CREATE TABLE pt (id integer GENERATED BY DEFAULT AS IDENTITY, \
                k integer NOT NULL, v integer) PARTITION BY LIST (k); \
                CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1); \
                CREATE TABLE pb PARTITION OF pt FOR VALUES IN (2); \
                INSERT INTO pt (k, v) VALUES (1, 0), (2, 0), (1, 0); \
                DELETE FROM pt WHERE id = 3;";
    let model = "CREATE TABLE pt (id serial, k integer NOT NULL, v integer) \
                 PARTITION BY LIST (k); \
                 CREATE TABLE pa PARTITION OF pt FOR VALUES IN (1); \
                 CREATE TABLE pb PARTITION OF pt FOR VALUES IN (2);";
    let (mut db, before, up) = setup(live, model, "replace_identity_with_default").await;
    let down = up.inverse();
    let restoring = down
        .ops()
        .find(|op| op.name() == "replace_default_with_identity")
        .unwrap();
    assert!(
        restoring
            .preflight()
            .iter()
            .all(|c| !c.to_op_data().contains("\"partitioned\"")),
        "the down carries no partitioned check"
    );
    let identity = "SELECT string_agg(c.relname::text || ':' || a.attidentity::text, ' ' \
                    ORDER BY c.relname) FROM pg_attribute a JOIN pg_class c \
                    ON c.oid = a.attrelid WHERE c.relname IN ('pt', 'pa', 'pb') \
                    AND a.attname = 'id'";
    let client = db.session().client();
    let major = common::major(client).await;
    let identity_before: String = one(client, identity).await;
    let direct_before = direct_insert(client).await;
    for op in up.ops().chain(down.ops()) {
        for check in op.preflight() {
            check.check(client).await.unwrap();
        }
    }
    apply(client, &up).await;
    assert_ne!(one::<String>(client, identity).await, identity_before);
    apply(client, &down).await;
    assert_eq!(
        one::<String>(client, identity).await,
        identity_before,
        "Postgres {major}"
    );
    let direct_after = direct_insert(client).await;
    // A key the rolled-back insert took isn't given again.
    let same = match (
        direct_before.strip_prefix("key "),
        direct_after.strip_prefix("key "),
    ) {
        (Some(a), Some(b)) => b.parse::<i64>().unwrap() > a.parse::<i64>().unwrap(),
        (None, None) => direct_before == direct_after,
        _ => false,
    };
    assert!(
        same,
        "Postgres {major}: {direct_before} before, {direct_after} after"
    );
    assert_eq!(db.read().await.unwrap(), before, "Postgres {major}");
    let through_parent: i64 = one(
        client_of(&db),
        "INSERT INTO pt (k, v) VALUES (2, 0) RETURNING id::bigint",
    )
    .await;
    assert!(through_parent >= 4, "Postgres {major}: {through_parent}");
    println!(
        "Postgres {major}: {identity_before}; a direct insert: {direct_before}, then \
         {direct_after}; through the parent: {through_parent}"
    );
    db.drop().await.unwrap();
}
