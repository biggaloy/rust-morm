//! Unnamed runs (R-0716, T-0349, T-0350): a `.custom_plan()` read, a shape's
//! first use on a connection, a stale statement's fresh run and raw SQL, in
//! each of morm's three modes, when a result column's type isn't one the
//! driver knows. None ever hangs, however many rows there are.
//!
//! Every mode runs here on Postgres itself, `pooler = "transaction"` too,
//! which is morm's own side of it; `pooler_reads.rs` runs them through
//! PgBouncer.

use morm::{Cache, Conn, Db, Error, model};
use morm_tests::binary::{BOUND, Mood};
use morm_tests::proxy::Proxy;
use morm_tests::scene::{Scene, scene};
use morm_tests::{endpoints, session, simple_rows};

/// A `String` on a column each test makes `text`, `citext` or an enum.
#[model(table = "tagged")]
pub struct Tagged {
    #[col(pk)]
    pub id: i64,
    pub tag: String,
}

/// The same column through an expression, so no cast is written.
#[model(table = "tagged")]
pub struct Shown {
    #[col(pk)]
    pub id: i64,
    #[col(expr = "tag")]
    pub shown: String,
}

/// A type read in binary, with no text form.
#[model(table = "big")]
pub struct Big {
    #[col(pk)]
    pub id: i64,
    pub mood: Mood,
}

/// How morm reaches the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Straight to Postgres.
    Direct,
    /// Behind a pooler, the caches on.
    Pooled,
    /// Behind a pooler, the caches off.
    Off,
}

const MODES: [Mode; 3] = [Mode::Direct, Mode::Pooled, Mode::Off];

impl Mode {
    /// A pool of one connection on `s`'s database, as `user` when given,
    /// through `proxy` when given.
    async fn db(self, s: &Scene, user: Option<&str>, proxy: Option<&Proxy>) -> Db {
        let pool = match self {
            Mode::Off => "max = 1\nstatement_cache = 0\nshape_cache = 0\n",
            _ => "max = 1\n",
        };
        let mut text = s.config(pool);
        if self != Mode::Direct {
            text = text.replace("\n\n[pool]", "\npooler = \"transaction\"\n\n[pool]");
        }
        let e = endpoints();
        if let Some(user) = user {
            text = text.replace(
                &format!("user = \"{}\"", e.user),
                &format!("user = \"{user}\""),
            );
        }
        if let Some(proxy) = proxy {
            text = text
                .replace(
                    &format!("host = \"{}\"", e.socket.0.display()),
                    "host = \"127.0.0.1\"",
                )
                .replace(
                    &format!("port = {}\n", e.socket.1),
                    &format!("port = {}\n", proxy.port),
                );
        }
        s.file(&text);
        Db::connect().await.unwrap()
    }
}

/// `call` within the bound, or the test fails: it hung.
async fn bounded<T>(what: &str, call: impl Future<Output = T>) -> T {
    tokio::time::timeout(BOUND, call)
        .await
        .unwrap_or_else(|_| panic!("{what}: hung"))
}

async fn tagged(s: &Scene, rows: u32, ty: &str) {
    s.sql(&format!(
        "DROP TABLE IF EXISTS tagged; DROP TYPE IF EXISTS label;
         CREATE EXTENSION IF NOT EXISTS citext;
         CREATE TYPE label AS ENUM ('new', 'old');
         CREATE TABLE tagged (id int8 PRIMARY KEY, tag {ty} NOT NULL);
         INSERT INTO tagged SELECT i, (CASE i % 2 WHEN 0 THEN 'new' ELSE 'old' END)::{ty}
             FROM generate_series(1, {rows}) i;"
    ))
    .await;
}

/// The one column an error names, of `table`.
fn mismatch(what: &str, e: &Error, table: &str) -> String {
    let Error::SchemaMismatch(findings) = e else {
        panic!("{what}: {e:?}");
    };
    assert_eq!(findings.len(), 1, "{what}: {e}");
    assert!(findings[0].table.contains(table), "{what}: {e}");
    // What to do about it.
    for way in ["build with the", "cast the `expr` to text", "caches on"] {
        assert!(findings[0].problem.contains(way), "{what}: {e}");
    }
    findings[0].column.clone().expect("the column")
}

// An app's old build during a migration: a `text` column becomes `citext`,
// which a `String` reads, or an enum, which it doesn't. Straight to Postgres
// and behind a pooler with the caches on, a read whose statement is already
// cached and one that runs unnamed both return, right or with the decoder's
// error, over 100 rows and 20,000. With the caches off each is an error that
// names the column, whatever the number of rows, and the next call gets a
// new connection. Before S15-19's fix the unnamed ones, and every one behind
// a pooler, hung over 20,000 rows.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_column_whose_type_changed_under_a_running_build_never_hangs_a_read() {
    let s = scene("unnamed_changed", None).await;
    for mode in MODES {
        for rows in [100, 20_000] {
            for to in ["citext", "label"] {
                for cached in [true, false] {
                    let what = format!("{mode:?}, {rows} rows, to {to}, cached: {cached}");
                    tagged(&s, rows, "text").await;
                    let db = mode.db(&s, None, None).await;
                    let read = async || {
                        let q = db.select::<Tagged>().filter();
                        if cached {
                            q.order().all().fetch().await
                        } else {
                            q.custom_plan().order().all().fetch().await
                        }
                    };
                    if cached {
                        for _ in 0..3 {
                            assert_eq!(read().await.unwrap().len(), rows as usize);
                        }
                    }
                    s.sql(&format!(
                        "ALTER TABLE tagged ALTER tag TYPE {to} USING tag::{to}"
                    ))
                    .await;
                    let got = bounded(&what, read()).await;
                    match (mode, to) {
                        (Mode::Off, _) => {
                            let e = got.expect_err(&what);
                            assert_eq!(mismatch(&what, &e, "tagged"), "tag", "{e}");
                        }
                        (_, "citext") => {
                            let got = got.unwrap_or_else(|e| panic!("{what}: {e}"));
                            assert_eq!(got.len(), rows as usize, "{what}");
                            assert_eq!(got[1].tag, "new", "{what}");
                        }
                        _ => {
                            let e = got.expect_err(&what).to_string();
                            assert!(e.contains("column"), "{what}: {e}");
                        }
                    }
                    // The pool still works.
                    let n = bounded(&what, db.select::<Tagged>().filter().count()).await;
                    assert_eq!(n.unwrap(), u64::from(rows), "{what}");
                    db.close().await;
                }
            }
        }
    }
}

// An expression column over a `citext` column, with no schema change at all:
// its type isn't the field's, and morm writes no cast on it.
// covers: T-0350, R-0716
#[tokio::test]
async fn an_expression_over_a_type_not_built_in_never_hangs_a_read() {
    let s = scene("unnamed_expr", None).await;
    for mode in MODES {
        for rows in [100, 20_000] {
            let what = format!("{mode:?}, {rows} rows");
            tagged(&s, rows, "citext").await;
            let db = mode.db(&s, None, None).await;
            let read = db.select::<Shown>().filter().order().all().fetch();
            let got = bounded(&what, read).await;
            if mode == Mode::Off {
                assert_eq!(mismatch(&what, &got.unwrap_err(), "tagged"), "shown");
            } else {
                let got = got.unwrap();
                assert_eq!((got.len(), &*got[1].shown), (rows as usize, "new"));
            }
            db.close().await;
        }
    }
}

// A type dropped and made again under its name has a new OID, which the
// connection that read the old one has never looked up.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_type_made_again_never_hangs_a_read() {
    let s = scene("unnamed_again", None).await;
    for mode in MODES {
        for rows in [100, 20_000] {
            let what = format!("{mode:?}, {rows} rows");
            let make = format!(
                "DROP TABLE IF EXISTS big; DROP TYPE IF EXISTS mood, never; {}",
                morm_tests::binary::big_table(rows)
            );
            s.sql(&make).await;
            let db = mode.db(&s, None, None).await;
            for _ in 0..2 {
                let raw = session::rows(&db, "SELECT id, mood FROM big ORDER BY id");
                let raw = bounded(&what, raw).await.unwrap();
                assert_eq!(raw.len(), rows as usize, "{what}");
                let read = db.select::<Big>().filter().custom_plan().order().all();
                let read = bounded(&what, read.fetch()).await;
                if mode == Mode::Off {
                    // Refused before anything is sent, as R-1314 says.
                    assert!(matches!(read, Err(Error::Config { .. })), "{what}");
                } else {
                    assert_eq!(read.unwrap()[0].mood.0, "glad", "{what}");
                }
                s.sql(&make).await;
            }
            db.close().await;
        }
    }
}

// Raw SQL whose first word isn't `SELECT`'s kind but which returns a type
// the driver doesn't know: a cursor's rows, a prepared statement's, and a
// statement after a nested comment.
// covers: T-0350, R-0716
#[tokio::test]
async fn fetch_execute_and_a_nested_comment_never_hang() {
    let s = scene("unnamed_raw", None).await;
    s.sql(&morm_tests::binary::big_table(20_000)).await;
    // No pooler stands between, so a pool of one connection keeps the
    // cursor's session in every mode.
    for mode in MODES {
        let db = mode.db(&s, None, None).await;
        for sql in [
            "DECLARE c CURSOR WITH HOLD FOR SELECT never FROM big",
            "PREPARE p AS SELECT never FROM big",
        ] {
            session::rows(&db, sql).await.unwrap();
        }
        for sql in [
            "FETCH 20000 FROM c",
            "EXECUTE p",
            "/* a /* b */ c */ SELECT never FROM big",
            "-- a\n(SELECT never FROM big)",
            ";; SELECT never FROM big",
        ] {
            let what = format!("{mode:?}: {sql}");
            let rows = bounded(&what, session::rows(&db, sql)).await.unwrap();
            assert_eq!(rows.len(), 20_000, "{what}");
            assert_eq!(rows[0].columns()[0].type_().name(), "never", "{what}");
        }
        db.close().await;
    }
    // On a held connection, inside its own transaction.
    let db = Mode::Direct.db(&s, None, None).await;
    let held = db.hold().await.unwrap();
    for sql in ["BEGIN", "DECLARE c CURSOR FOR SELECT never FROM big"] {
        session::rows(&held, sql).await.unwrap();
    }
    let rows = bounded("held", session::rows(&held, "FETCH 20000 FROM c")).await;
    assert_eq!(rows.unwrap().len(), 20_000);
    session::rows(&held, "COMMIT").await.unwrap();
    held.release().await;
}

// A read needs no privilege on a column type's schema, and no name for it:
// a role with `SELECT` on the table alone reads, counts and tests for rows,
// and so does everyone after the type is renamed, on a connection's first
// run and its later ones.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_read_needs_no_usage_on_a_types_schema_nor_its_name() {
    let s = scene("unnamed_usage", None).await;
    s.sql(
        "DO $$ BEGIN
           IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'morm_unnamed') THEN
             CREATE ROLE morm_unnamed LOGIN;
           END IF;
         END $$;
         CREATE SCHEMA hidden;
         CREATE TYPE hidden.mood AS ENUM ('calm', 'glad', 'cross');
         CREATE TABLE big (id int8 PRIMARY KEY, mood hidden.mood NOT NULL);
         INSERT INTO big SELECT i, 'glad' FROM generate_series(1, 300) i;
         GRANT SELECT ON big TO morm_unnamed;",
    )
    .await;
    for renamed in [false, true] {
        if renamed {
            s.sql("ALTER TYPE hidden.mood RENAME TO mood2").await;
        }
        for mode in MODES {
            // Each on a pool of its own, so each is a connection's first run.
            for call in ["raw", "model", "count", "exists", "cols"] {
                let what = format!("{mode:?}, renamed: {renamed}, {call}");
                let db = mode.db(&s, Some("morm_unnamed"), None).await;
                for _ in 0..3 {
                    let q = db.select::<Big>().filter().custom_plan();
                    let got = match call {
                        "raw" => session::rows(&db, "SELECT mood FROM big")
                            .await
                            .map(|r| r.len() as u64),
                        "model" => q.all().fetch().await.map(|r| r.len() as u64),
                        "count" => q.count().await,
                        "exists" => q.exists().await.map(|b| u64::from(b) * 300),
                        _ => db
                            .select::<Big>()
                            .filter_cols((Big::F.id,))
                            .all()
                            .fetch()
                            .await
                            .map(|r| r.len() as u64),
                    };
                    match (mode, call, renamed) {
                        // Refused for the model's type, whatever it reads.
                        (Mode::Off, "model" | "count" | "exists" | "cols", _) => {
                            assert!(matches!(got, Err(Error::Config { .. })), "{what}: {got:?}");
                        }
                        // The type's own decoder takes only its old name.
                        (_, "model", true) => {
                            let e = got.expect_err(&what).to_string();
                            assert!(e.contains("column"), "{what}: {e}");
                        }
                        _ => assert_eq!(got.unwrap_or_else(|e| panic!("{what}: {e}")), 300),
                    }
                }
                db.close().await;
            }
        }
    }
    s.sql("DROP OWNED BY morm_unnamed; DROP ROLE morm_unnamed")
        .await;
}

/// The server's error: its SQLSTATE and its position in the text.
fn server_error(what: &str, e: &Error) -> (String, Option<u32>) {
    let Error::Postgres(e) = e else {
        panic!("{what}: {e:?}")
    };
    let db = e.as_db_error().unwrap_or_else(|| panic!("{what}: {e}"));
    let at = match db.position() {
        Some(tokio_postgres::error::ErrorPosition::Original(n)) => Some(*n),
        _ => None,
    };
    (db.code().code().to_owned(), at)
}

// A wrong statement's error is the server's own, with its position counted
// in the caller's text, in every mode, and inside a transaction on a held
// connection too, where a check that ran before it would have failed the
// transaction first and hidden it.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_wrong_statement_keeps_its_own_error_and_position() {
    let s = scene("unnamed_errors", None).await;
    s.sql("CREATE TABLE t (id int8 PRIMARY KEY, a int8)").await;
    let wrong = [
        ("SELECT nosuch FROM t", "42703", Some(8)),
        // Its comment ends the text.
        ("SELECT nosuch FROM t -- and no more", "42703", Some(8)),
        ("SELECT 1 UNION SELECT 1, 2", "42601", Some(23)),
        ("INSERT INTO t(id) VALUES (1, 2)", "42601", Some(30)),
        ("SELEC 1", "42601", Some(1)),
        ("SELECT 1; SELECT 2", "42601", None),
    ];
    for mode in MODES {
        let db = mode.db(&s, None, None).await;
        for (sql, code, at) in wrong {
            let what = format!("{mode:?}: {sql}");
            let e = session::rows(&db, sql).await.expect_err(&what);
            assert_eq!(server_error(&what, &e), (code.to_owned(), at), "{what}");
        }
        // The session's next statement runs, in no transaction left open.
        assert_eq!(session::one(&db, "SELECT 1").await, "1", "{mode:?}");
        db.close().await;
    }
    let db = Mode::Direct.db(&s, None, None).await;
    let held = db.hold().await.unwrap();
    for (sql, code, at) in wrong {
        session::rows(&held, "BEGIN").await.unwrap();
        let e = session::rows(&held, sql).await.expect_err(sql);
        assert_eq!(server_error(sql, &e), (code.to_owned(), at), "held: {sql}");
        let after = session::rows(&held, "SELECT 1").await;
        assert!(matches!(after, Err(Error::TransactionAborted)), "{after:?}");
        session::rows(&held, "ROLLBACK").await.unwrap();
    }
    held.release().await;
}

// What each run costs, as the README says: counted by a proxy, each request
// the server answers, on a connection already open.
// covers: T-0350, R-0716
#[tokio::test]
async fn each_mode_takes_the_round_trips_the_readme_says() {
    let s = scene("unnamed_trips", None).await;
    tagged(&s, 300, "text").await;
    s.sql(
        "ALTER TABLE tagged ADD kind label NOT NULL DEFAULT 'new';
         CREATE PROCEDURE nothing() LANGUAGE plpgsql AS $$ BEGIN END $$",
    )
    .await;
    let proxy = Proxy::start().await;
    for mode in MODES {
        let db = mode.db(&s, None, Some(&proxy)).await;
        let read = || db.select::<Tagged>().filter().order().all().fetch();
        let custom = || {
            db.select::<Tagged>()
                .filter()
                .custom_plan()
                .order()
                .all()
                .fetch()
        };
        // A shape's first use, its second, which prepares it, then cached.
        let mut trips = Vec::new();
        for _ in 0..4 {
            trips.push(proxy.trips(read()).await.1);
        }
        let want = if mode == Mode::Off {
            [1, 1, 1, 1]
        } else {
            [2, 2, 1, 1]
        };
        assert_eq!(trips, want, "{mode:?}: a list");
        let (r, n) = proxy.trips(custom()).await;
        assert_eq!(r.unwrap().len(), 300);
        assert_eq!(n, want[0], "{mode:?}: a custom plan");
        // A fixed read, and a `CALL`.
        let mut trips = Vec::new();
        for _ in 0..3 {
            trips.push(proxy.trips(db.get::<Tagged>(1)).await.1);
        }
        assert_eq!(trips, [want[0], 1, 1], "{mode:?}: a get");
        let (r, n) = proxy.trips(session::rows(&db, "CALL nothing()")).await;
        r.unwrap();
        let call = if mode == Mode::Off { 4 } else { 2 };
        assert_eq!(n, call, "{mode:?}: a call");
        // Raw SQL, of built-in types, then of an enum: the first time the
        // driver looks it up, and never again.
        let raw = if mode == Mode::Off { 4 } else { 2 };
        let (r, n) = proxy
            .trips(session::rows(&db, "SELECT id FROM tagged"))
            .await;
        assert_eq!((r.unwrap().len(), n), (300, raw), "{mode:?}: raw");
        let kinds = || session::rows(&db, "SELECT kind FROM tagged");
        let (r, n) = proxy.trips(kinds()).await;
        assert_eq!(r.unwrap().len(), 300);
        assert!(n > raw, "{mode:?}: {n}");
        let (_, n) = proxy.trips(kinds()).await;
        assert_eq!(n, raw, "{mode:?}: raw, its type known");
        // The error for a changed column: nothing more is sent.
        if mode == Mode::Off {
            s.sql("ALTER TABLE tagged ALTER tag TYPE citext").await;
            let (r, n) = proxy.trips(read()).await;
            assert_eq!(mismatch("trips", &r.unwrap_err(), "tagged"), "tag");
            assert!(n <= 1, "{n}");
        }
        db.close().await;
    }
}

/// The one column of a run behind a pooler whose type changed after it was
/// described, to one the connection hadn't met.
fn changed(what: &str, e: &Error) -> String {
    let Error::SchemaMismatch(findings) = e else {
        panic!("{what}: {e:?}");
    };
    assert_eq!(findings.len(), 1, "{what}: {e}");
    for part in ["its type changed while", "a write may have"] {
        assert!(findings[0].problem.contains(part), "{what}: {e}");
    }
    findings[0].column.clone().expect("the column")
}

// A type changed between a run's prepare and the run itself: straight to
// Postgres the run is made once more and reads the new type; behind a pooler
// with the caches on the rows are decoded by the run's own description, and
// a type the connection hasn't met is an error, never a hang, after which
// the same call reads it; with the caches off the transaction's lock makes
// the change wait.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_type_changed_between_the_prepare_and_the_run() {
    let s = scene("unnamed_window", None).await;
    let proxy = Proxy::start().await;
    for mode in MODES {
        tagged(&s, 20_000, "text").await;
        let db = mode.db(&s, None, Some(&proxy)).await;
        let other = s.client().await;
        let sql = "SELECT id, tag FROM tagged ORDER BY id";
        let change = async {
            simple_rows(&other, "SET lock_timeout = '300ms'").await;
            other
                .simple_query("ALTER TABLE tagged ALTER tag TYPE citext")
                .await
                .map(drop)
        };
        let what = format!("{mode:?}");
        let run = session::rows(&db, sql);
        let (mut rows, altered) = bounded(&what, proxy.between(run, change)).await;
        if mode == Mode::Pooled {
            assert_eq!(changed(&what, &rows.unwrap_err()), "tag");
            rows = bounded(&what, session::rows(&db, sql)).await;
        }
        let rows = rows.unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(rows.len(), 20_000, "{what}");
        let ty = rows[0].columns()[1].type_().name().to_owned();
        if mode == Mode::Off {
            let e = altered.expect_err("the read's lock holds it");
            assert_eq!(e.code().unwrap().code(), "55P03", "{what}");
            assert_eq!(ty, "text", "{what}");
        } else {
            altered.unwrap();
            assert_eq!(ty, "citext", "{what}");
        }
        // To a type the driver knows: read by the new one at once, its bytes
        // never taken for the old type's.
        if mode != Mode::Off {
            s.sql("DROP TABLE IF EXISTS num; CREATE TABLE num (a float8); INSERT INTO num VALUES (42)")
                .await;
            let run = session::rows(&db, "SELECT a FROM num");
            let alter = s.sql("ALTER TABLE num ALTER a TYPE int8");
            let (rows, ()) = bounded(&what, proxy.between(run, alter)).await;
            let rows = rows.unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(rows[0].get::<_, i64>(0), 42, "{what}");
        }
        db.close().await;
    }
    // No lock covers a function's result type. Straight to Postgres a run on
    // its own is made once more, and behind a pooler with the caches on it's
    // the error above; one inside a transaction, morm's with the caches off
    // or a held connection's own, keeps what it prepared.
    let make = |ty: &str| {
        format!(
            "DROP FUNCTION IF EXISTS f();
             CREATE FUNCTION f() RETURNS {ty} LANGUAGE sql AS $$ SELECT 'a'::{ty} $$"
        )
    };
    let sql = "SELECT f.* FROM tagged, f() LIMIT 1";
    for mode in MODES {
        s.sql(&make("text")).await;
        let db = mode.db(&s, None, Some(&proxy)).await;
        let run = session::rows(&db, sql);
        let (mut rows, ()) = bounded("f", proxy.between(run, s.sql(&make("citext")))).await;
        if mode == Mode::Pooled {
            assert_eq!(changed("f", &rows.unwrap_err()), "f");
            rows = bounded("f", session::rows(&db, sql)).await;
        }
        let rows = rows.unwrap_or_else(|e| panic!("{mode:?}: {e}"));
        let want = if mode == Mode::Off { "text" } else { "citext" };
        assert_eq!(rows[0].columns()[0].type_().name(), want, "{mode:?}");
        db.close().await;
    }
    s.sql(&make("text")).await;
    let db = Mode::Direct.db(&s, None, Some(&proxy)).await;
    let held = db.hold().await.unwrap();
    session::rows(&held, "BEGIN").await.unwrap();
    let run = session::rows(&held, sql);
    let (rows, ()) = bounded("held", proxy.between(run, s.sql(&make("citext")))).await;
    assert_eq!(rows.unwrap()[0].columns()[0].type_().name(), "text");
    session::rows(&held, "ROLLBACK").await.unwrap();
    held.release().await;
}

// Raw SQL with the caches off runs in a transaction of its own only when
// Postgres takes it there, and leaves nothing behind.
// covers: T-0350, R-0716
#[tokio::test]
async fn with_the_caches_off_raw_sql_runs_as_it_does_alone() {
    let s = scene("unnamed_off", None).await;
    tagged(&s, 300, "label").await;
    s.sql(
        "CREATE TABLE later (id int8 PRIMARY KEY, other int8 REFERENCES later
             DEFERRABLE INITIALLY DEFERRED);
         CREATE PROCEDURE p(INOUT k label) LANGUAGE plpgsql AS
             $$ BEGIN INSERT INTO later VALUES (7); COMMIT; k := 'old'; END $$;",
    )
    .await;
    let db = Mode::Off.db(&s, None, None).await;
    // Postgres refuses it in a transaction block.
    session::rows(&db, "VACUUM tagged").await.unwrap();
    // A procedure that commits, whose result is of a type not built in.
    let rows = session::rows(&db, "CALL p('new')").await.unwrap();
    assert_eq!(rows[0].columns()[0].type_().name(), "label");
    // One that refuses a subtransaction.
    session::rows(&db, "SELECT pg_export_snapshot()")
        .await
        .unwrap();
    // A write's commit is checked before it returns.
    let e = session::rows(&db, "INSERT INTO later VALUES (1, 2) RETURNING id")
        .await
        .unwrap_err();
    assert!(matches!(e, Error::ForeignKey { .. }), "{e:?}");
    let sql = "INSERT INTO later VALUES (1, 1) RETURNING id";
    assert_eq!(session::rows(&db, sql).await.unwrap().len(), 1);
    assert_eq!(session::one(&db, "SELECT count(*) FROM later").await, "2");
    // Names another client left on the session, those the driver would use
    // next, are passed by.
    let taken: i64 = {
        let c = s.client().await;
        let _kept = c.prepare("SELECT 1").await.unwrap();
        let sql = "SELECT name FROM pg_prepared_statements";
        let name = simple_rows(&c, sql).await[0].get(0).unwrap().to_owned();
        name[1..].parse().unwrap()
    };
    session::rows(
        &db,
        &format!(
            "DO $$ BEGIN FOR i IN {} .. {} LOOP
                 EXECUTE format('PREPARE s%s AS SELECT 1', i);
             END LOOP; END $$",
            taken + 1,
            taken + 8
        ),
    )
    .await
    .unwrap();
    s.sql("DROP TYPE IF EXISTS label2; CREATE TYPE label2 AS ENUM ('x')")
        .await;
    for _ in 0..3 {
        let rows = session::rows(&db, "SELECT 'x'::label2").await.unwrap();
        assert_eq!(rows[0].columns()[0].type_().name(), "label2");
    }
    session::rows(&db, "SELECT nosuch").await.unwrap_err();
    // Only the eight are left.
    let left = "SELECT count(*) FROM pg_prepared_statements WHERE statement NOT LIKE '%count%'";
    assert_eq!(session::one(&db, left).await, "8");
    // SQL that drops the session's statements itself, this run's among them,
    // keeps its rows, its error and what it wrote.
    s.sql(
        "CREATE FUNCTION drops(i int8, fail bool) RETURNS label LANGUAGE plpgsql AS
             $$ BEGIN INSERT INTO later VALUES (i); DEALLOCATE ALL;
                IF fail THEN RAISE 'told to'; END IF; RETURN 'old'; END $$;",
    )
    .await;
    for i in 20..23 {
        // Each returns a type the connection hasn't met, so there are lookup
        // statements to remove when it ends, which the SQL has dropped.
        s.sql(&format!(
            "CREATE TYPE met{i} AS ENUM ('x'); CREATE TYPE met{} AS ENUM ('x')",
            i + 10
        ))
        .await;
        let sql = |i, fail| format!("SELECT drops({i}, {fail}), 'x'::met{i}");
        let rows = session::rows(&db, &sql(i, false)).await.unwrap();
        assert_eq!(rows[0].columns()[0].type_().name(), "label");
        assert_eq!(rows[0].columns()[1].type_().name(), format!("met{i}"));
        let e = session::rows(&db, &sql(i + 10, true)).await.unwrap_err();
        assert!(format!("{e:?}").contains("told to"), "{e:?}");
        // No transaction is left open: another client sees the one row.
        let c = s.client().await;
        let n = simple_rows(&c, "SELECT count(*) FROM later WHERE id >= 20").await;
        assert_eq!(n[0].get(0), Some(&*(i - 19).to_string()));
        let open = "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database()
             AND state LIKE 'idle in transaction%'";
        assert_eq!(simple_rows(&c, open).await[0].get(0), Some("0"));
    }
    assert_eq!(session::one(&db, left).await, "0");
    db.close().await;
}

/// A procedure or a `DO` body: a row written and committed, then `fails`.
fn commits_then(row: &str, fails: &str) -> String {
    format!("BEGIN INSERT INTO done VALUES ({row}); COMMIT; {fails} END")
}

// A `CALL` or a `DO` that commits and then fails is never run again, whatever
// its error: the `0A000` of a statement it prepared itself, whose table it
// changed; the error of a relation dropped and made again, which other
// statements are retried after; and a stale session's, after which a call
// straight to Postgres gets a new connection, and the same statement through
// a cache too. A statement that can't commit by itself is still retried.
// covers: T-0352, R-0716, R-0718, R-0983
#[tokio::test]
async fn a_statement_that_committed_before_its_error_runs_once() {
    let s = scene("unnamed_once", None).await;
    s.sql("CREATE TABLE done (what text); CREATE TABLE alt (a int)")
        .await;
    let stale = "EXECUTE 'PREPARE once_q AS SELECT * FROM alt'; ALTER TABLE alt ADD b int;
         BEGIN EXECUTE 'EXECUTE once_q';
         EXCEPTION WHEN feature_not_supported THEN
             DEALLOCATE once_q; ALTER TABLE alt DROP b; RAISE;
         END;";
    let raise = |m: &str| format!("RAISE '{m}' USING ERRCODE = 'XX000';");
    let errors = [
        ("0A000", stale.to_owned()),
        ("XX000", raise("could not open relation with OID 1")),
        ("XX000", raise("cache lookup failed for type 1")),
    ];
    for mode in MODES {
        let db = mode.db(&s, None, None).await;
        for (i, (code, fails)) in errors.iter().enumerate() {
            s.sql(&format!(
                "DROP PROCEDURE IF EXISTS once(text);
                 CREATE PROCEDURE once(w text) LANGUAGE plpgsql AS $$ {} $$",
                commits_then("w", fails)
            ))
            .await;
            let call = format!("CALL once('{mode:?} {i} call')");
            let row = format!("'{mode:?} {i} do'");
            let texts = [call, format!("DO $$ {} $$", commits_then(&row, fails))];
            for sql in texts {
                for cache in [Cache::None, Cache::Statement] {
                    let what = format!("{mode:?}, {cache:?}: {sql}");
                    s.sql("TRUNCATE done").await;
                    let run = session::query(&db, &sql, &(), cache);
                    let e = bounded(&what, run).await.expect_err(&what);
                    assert_eq!(server_error(&what, &e).0, *code, "{what}: {e}");
                    let c = s.client().await;
                    let n = simple_rows(&c, "SELECT count(*) FROM done").await;
                    assert_eq!(n[0].get(0), Some("1"), "{what}");
                    assert_eq!(session::one(&db, "SELECT 1").await, "1", "{what}");
                }
            }
        }
        // `nextval` isn't undone, so it counts the runs.
        s.sql(
            "DROP SEQUENCE IF EXISTS runs; CREATE SEQUENCE runs;
             CREATE OR REPLACE FUNCTION flaky() RETURNS int8 LANGUAGE plpgsql AS $$
             DECLARE n int8 := nextval('runs'); BEGIN
                 IF n = 1 THEN
                     RAISE 'could not open relation with OID 1' USING ERRCODE = 'XX000';
                 END IF;
                 RETURN n;
             END $$",
        )
        .await;
        assert_eq!(session::one(&db, "SELECT flaky()").await, "2", "{mode:?}");
        db.close().await;
    }
}

// Rows keep the statement they came from, so the driver closes it only when
// the last of them drops, which can be while another call on the same
// connection is between its describe and its run: that one's own statement
// stays.
// covers: T-0350, R-0716
#[tokio::test]
async fn rows_dropped_during_another_call_leave_its_statement_alone() {
    let s = scene("unnamed_kept", None).await;
    tagged(&s, 300, "text").await;
    let proxy = Proxy::start().await;
    for mode in MODES {
        let db = mode.db(&s, None, Some(&proxy)).await;
        let sql = "SELECT id FROM tagged";
        let kept = session::rows(&db, sql).await.unwrap();
        let drop_them = async {
            drop(kept);
            // The close reaches the server before the run does.
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        };
        let run = session::rows(&db, "SELECT tag FROM tagged");
        let (rows, ()) = bounded("kept", proxy.preparing(run, drop_them)).await;
        assert_eq!(rows.unwrap().len(), 300, "{mode:?}");
        let rows = session::rows(&db, sql).await.unwrap();
        assert_eq!(rows.len(), 300, "{mode:?}");
        db.close().await;
    }
}

// Statements that end a session's prepared statements run as prepared
// statements themselves.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_statement_that_drops_every_prepared_statement_runs() {
    let s = scene("unnamed_discard", None).await;
    for mode in MODES {
        let db = mode.db(&s, None, None).await;
        for sql in ["DEALLOCATE ALL", "DISCARD ALL", "", "SET work_mem = '5MB'"] {
            session::rows(&db, sql)
                .await
                .unwrap_or_else(|e| panic!("{mode:?}: {sql}: {e}"));
            assert_eq!(session::one(&db, "SELECT 1").await, "1", "{mode:?}: {sql}");
        }
        assert_eq!(session::one(&db, "SHOW work_mem").await, "5MB", "{mode:?}");
        db.close().await;
    }
}
