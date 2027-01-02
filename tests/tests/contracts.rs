//! Step 03's end-to-end check: the frozen contracts, implemented by hand in
//! `morm_tests::contracts`, run against Postgres.

use std::borrow::Cow;
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Duration;

use morm::convert::{Field, Free};
use morm::{
    Bits, Cache, Change, Changes, Column, Committed, Condition, Conn, ConnectOptions, Db, Error,
    FieldError, Fits, Held, HoldOptions, HoldStat, Hook, Hooks, Isolation, List, Mask, MaskBits,
    Model, Overrides, Param, Params, PkValue, PoolStats, Query, Sql, SqlType, Target, Timestamp,
    Tx, UniqueKey, Upserted,
};
use morm_tests::connect;
use morm_tests::contracts::*;
use tokio_postgres::types::Type;

async fn conn() -> PgConn {
    let client = connect().await;
    client
        .batch_execute(
            "create temp table \"order\" (id int8 primary key, code text unique, note text);
             create temp table line (\"order\" int8, line int8, code text,
                                     primary key (\"order\", line));
             create unique index on line (code) where line > 0;
             create temp table event (\"order\" int8, code text);",
        )
        .await
        .unwrap();
    PgConn { client }
}

#[tokio::test]
async fn a_hand_written_model_with_one_key_runs_end_to_end() {
    let conn = Arc::new(conn().await);

    // Hooks run where the impl overrides them, in a spawned task, so the
    // hook's future is Send with `&impl Conn` borrowed across its await.
    let mut rows = vec![Order {
        id: Id(1),
        code: Code("  a1 ".into()),
        note: None,
    }];
    let rows = tokio::spawn({
        let conn = conn.clone();
        async move {
            before_insert(&*conn, &mut rows).await.unwrap();
            rows
        }
    })
    .await
    .unwrap();
    assert_eq!(
        rows[0].code,
        Code("a1".into()),
        "pre_insert changed the row"
    );

    // Values bound through their fields: an i32 into the int8 column, a str,
    // and an Option through morm's Option impl.
    let id = 1_i32;
    let note = Some(Code("first".into()));
    let q = insert_order(&id, &rows[0].code.0, &note);
    assert_eq!(count(&*conn, &q).await.unwrap(), 1);
    let id = 2_i32;
    assert_eq!(
        count(&*conn, &insert_order(&id, "b2", &None))
            .await
            .unwrap(),
        1
    );
    // A query is a value: stored, then run again elsewhere, by reference.
    let stored = insert_order(&id, "b2", &None);
    let again = run(&*conn, &stored, Count(None)).await;
    assert!(
        matches!(again, Err(Error::Postgres(_))),
        "the second insert breaks the key"
    );
    assert_eq!(stored.site().unwrap().file, file_for_site());

    // Read back three ways: by position, by name, and through decoders the
    // statement chose from `id`, now int4.
    let one = Id(1);
    let by_pos = run(&*conn, &order_by_id(&one), Collect::<Order>(Vec::new()))
        .await
        .unwrap();
    assert_eq!(
        by_pos,
        [Order {
            id: Id(1),
            code: Code("a1".into()),
            note: Some(Code("first".into()))
        }]
    );
    let by_name = run(
        &*conn,
        &order_by_id(&one),
        CollectNamed::<Order>(Vec::new()),
    )
    .await
    .unwrap();
    assert_eq!(by_name, by_pos);
    let narrowed = select("select id::int4 as id, code, note from \"order\" order by id");
    let (as_read, decoders) = run(
        &*conn,
        &narrowed,
        CollectAs::<Order> {
            decoders: None,
            rows: Vec::new(),
        },
    )
    .await
    .unwrap();
    assert_eq!(as_read.len(), 2);
    assert_eq!(
        as_read[1],
        Order {
            id: Id(2),
            code: Code("b2".into()),
            note: None
        }
    );
    let decoders = decoders.unwrap();
    assert_eq!(decoders.slot(0).ty, Type::INT4);
    assert_eq!(decoders.slots().len(), 3);

    // The unique column is an upsert's conflict target, accepted by Postgres.
    let target = conflict(Order::F.code);
    assert_eq!(target, "(\"code\")");
    let upsert = format!(
        "insert into \"order\" (id, code) values (9, 'a1') on conflict {target} \
         do update set note = 'upserted'"
    );
    assert_eq!(conn.client.execute(&upsert, &[]).await.unwrap(), 1);

    // validate refuses an empty code.
    let mut bad = vec![Order {
        id: Id(3),
        code: Code(String::new()),
        note: None,
    }];
    match before_insert(&*conn, &mut bad).await {
        Err(Error::Validation(errors)) => {
            assert_eq!(
                errors.errors()[0],
                FieldError::new(Some("code"), "required", "a code is required")
            );
            assert_eq!(
                Error::Validation(errors).to_string(),
                "validation failed: `code`: a code is required"
            );
        }
        other => panic!("expected a validation error, got {other:?}"),
    }

    // after_commit and post_update, with Changes and Target.
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.note, Some(Code("second".into())));
    changes.set(Order::F.code, Code("a1".into()));
    let target = Target::Filter(Condition::new().by(Order::F.id, 1_i32));
    Order::post_update(&changes, &target, 1, &*conn)
        .await
        .unwrap();
    Order::after_commit(Committed::Updated { changes, target })
        .await
        .unwrap();
    Order::after_commit(Committed::Inserted(rows.clone()))
        .await
        .unwrap();
    let log = ORDER_LOG.lock().unwrap().clone();
    assert_eq!(
        log,
        [
            "pre_insert 1 rows, 0 taken",
            "post_update Filter([(\"id\", \"=\")]) 1 note Some(Code(\"second\"))",
            "committed update [(\"note\", \"value\"), (\"code\", \"value\")]",
            "committed 1 inserted",
        ]
    );
}

fn file_for_site() -> &'static str {
    // SITE is recorded in the fixtures' file.
    "tests/src/contracts.rs"
}

fn select(text: &'static str) -> Sql<'static, ()> {
    Sql {
        text: Cow::Borrowed(text),
        site: None,
        params: (),
        borrows: PhantomData,
    }
}

#[tokio::test]
async fn a_composite_key_and_no_key_run_end_to_end() {
    let conn = conn().await;
    conn.client
        .batch_execute(
            "insert into line values (1, 1, 'x'), (1, 2, 'y'), (1, 3, 'z'), (2, 1, 'w');
             insert into event values (1, 'shipped'), (1, 'paid');",
        )
        .await
        .unwrap();

    // The by/any builder, rendered and bound as the reads step will: an i32
    // list widened element by element into the int8 column.
    let condition = Condition::<Line>::new()
        .by(Line::F.order, Id(1))
        .any(Line::F.line, vec![1_i32, 3]);
    assert!(!condition.is_empty());
    let mut lines = select_where(&conn.client, &condition).await.unwrap();
    lines.sort_by_key(|l| l.line.0);
    assert_eq!(
        lines,
        [
            Line {
                order: Id(1),
                line: Id(1),
                code: Code("x".into())
            },
            Line {
                order: Id(1),
                line: Id(3),
                code: Code("z".into())
            },
        ]
    );

    // The composite key and the unit key are PkValues; a Target holds them.
    fn pk<M: Model>(pk: M::Pk) -> Target<M> {
        Target::Id(pk)
    }
    let t = pk::<Line>((Id(1), Id(2)));
    assert!(matches!(t, Target::Id((Id(1), Id(2)))));
    let ids: Target<Line> = Target::Ids(vec![(Id(1), Id(1)), (Id(2), Id(1))]);
    assert_eq!(format!("{ids:?}"), "Ids(2 keys)");
    let all = pk::<Event>(());
    assert_eq!(format!("{all:?}"), "Id(..)");
    assert!(matches!(Target::<Event>::All, Target::All));

    // A key that isn't one column is a conflict target Postgres accepts.
    let target = conflict(Line::UK.code_on_open_lines);
    let upsert = format!(
        "insert into line values (3, 1, 'x') on conflict {target} do update set \"order\" = 7"
    );
    assert_eq!(conn.client.execute(&upsert, &[]).await.unwrap(), 1);
    let moved = run(
        &conn,
        &select("select \"order\", line, code from line where \"order\" = 7"),
        Collect::<Line>(Vec::new()),
    )
    .await
    .unwrap();
    assert_eq!(
        moved,
        [Line {
            order: Id(7),
            line: Id(1),
            code: Code("x".into())
        }]
    );

    // The model with no primary key reads like any other.
    let mut events = run(
        &conn,
        &select("select \"order\", code from event"),
        Collect::<Event>(Vec::new()),
    )
    .await
    .unwrap();
    events.sort_by(|a, b| a.code.0.cmp(&b.code.0));
    assert_eq!(
        events[0],
        Event {
            order: Id(1),
            code: Code("paid".into())
        }
    );
    // Decoders map each field to its column, wherever the statement put it.
    let rows = conn
        .client
        .query("select code, \"order\" from event order by code", &[])
        .await
        .unwrap();
    let slots = ["order", "code"]
        .iter()
        .map(|name| {
            let column = rows[0]
                .columns()
                .iter()
                .position(|c| c.name() == *name)
                .unwrap();
            morm::DecodeSlot {
                column,
                ty: rows[0].columns()[column].type_().clone(),
            }
        })
        .collect();
    let decoders = morm::Decoders::<Event>::from_slots(slots);
    assert_eq!(decoders.slot(0).column, 1);
    assert_eq!(Event::from_row_as(&rows[0], &decoders).unwrap(), events[0]);
    let by_name = run(
        &conn,
        &select("select code, \"order\" from event"),
        CollectNamed::<Event>(Vec::new()),
    )
    .await
    .unwrap();
    assert_eq!(by_name.len(), 2);

    // Models without hooks override nothing.
    for hook in Hook::ALL {
        assert!(!Line::OVERRIDES.has(hook));
        assert!(!Event::OVERRIDES.has(hook));
    }
    let mut empty: Vec<Line> = Vec::new();
    before_insert(&conn, &mut empty).await.unwrap();
}

#[tokio::test]
async fn free_values_and_a_hand_written_param_bind_by_their_own_types() {
    let conn = conn().await;
    let id = Id(41);
    let shout = Shout("hi");
    let q = free_values(&id, &shout);
    let rows = conn
        .client
        .query_typed(q.text(), &q.params().bind().collect::<Vec<_>>())
        .await
        .unwrap();
    assert_eq!(rows[0].get::<_, String>(0), "41:HI");
    assert_eq!(cast_and_carrier(&shout), ("text", Type::TEXT, false));
    assert_eq!(cast_and_carrier(&id), ("int8", Type::INT8, false));
    assert_eq!(cast_and_carrier(&Some(Id(1))), ("int8", Type::INT8, false));
    assert_eq!(cast_and_carrier(&None::<Id>), ("int8", Type::INT8, true));
    assert_eq!(cast_and_carrier(&&id), ("int8", Type::INT8, false));
    assert_eq!(
        cast_and_carrier(&vec![Id(1)]),
        ("int8[]", Type::INT8_ARRAY, false)
    );
    let slice: &[Id] = &[Id(1)];
    assert_eq!(
        cast_and_carrier(&slice),
        ("int8[]", Type::INT8_ARRAY, false)
    );
    assert_eq!(<Vec<Code> as SqlType>::READ_AS, Code::READ_AS_LIST);
    assert_eq!(<Vec<Code> as SqlType>::CARRIES, Code::CARRIES_LIST);
    const { assert!(<Option<Vec<Code>> as SqlType>::TEXT_FORM) };

    // A list bound free, through Free, reaches Postgres as int8[].
    let list = vec![Id(1), Id(2)];
    let q = Sql {
        text: Cow::Borrowed("select array_length(($1::int8[]), 1)::int8"),
        site: None,
        params: (Free(&list),),
        borrows: PhantomData,
    };
    assert_eq!(count(&conn, &q).await.unwrap(), 2);
}

macro_rules! sum_of {
    ($conn:expr, $($n:literal)*) => {{
        let ids = [$(Id($n)),*];
        let text = (1..=ids.len()).map(|i| format!("(${i}::int8)")).collect::<Vec<_>>().join(" + ");
        let mut i = 0;
        let params = ($({ let _ = $n; i += 1; Free(&ids[i - 1]) },)*);
        let q = Sql { text: Cow::Owned(format!("select {text}")), site: None, params, borrows: PhantomData };
        assert_eq!(q.params().bind().len(), ids.len());
        count($conn, &q).await.unwrap()
    }};
}

#[tokio::test]
async fn a_query_binds_sixty_four_values() {
    let conn = conn().await;
    let sum = sum_of!(&conn,
        1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32
        33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64);
    assert_eq!(sum, 64 * 65 / 2);
}

#[test]
fn columns_are_constants_sql_can_join() {
    const CAST: &str = Order::F.note.cast();
    const LIST: &str = Order::F.id.cast_list();
    const NAME: &str = Line::F.code.name();
    const CARRIER: &Type = Order::F.id.carrier();
    assert_eq!((CAST, LIST, NAME), ("text", "int8[]", "code"));
    assert_eq!(*CARRIER, Type::INT8);
    assert_eq!(*Order::F.id.list_carrier(), Type::INT8_ARRAY);
    assert_eq!(<Column<Order, Code, morm_tests::contracts::marker::OrderCode> as UniqueKey<Order>>::CONFLICT, "(\"code\")");
    assert_eq!(
        size_of::<Column<Order, Id, morm_tests::contracts::marker::OrderId>>(),
        64
    );
}

#[test]
fn masks_groups_and_overrides() {
    // The global mask comes from G; Order also has a scoped one, Line neither.
    let mut global = <Order as Model>::Global::EMPTY;
    global.set(G.admin.bit());
    assert!(global.has(1) && !global.has(G.sudo.bit()));
    assert_eq!(size_of::<Mask<Order>>(), 16);
    assert_eq!(size_of::<Mask<Line>>(), 0);
    let mask = Mask::<Order>::EMPTY;
    assert!(!mask.global().has(1) && !mask.scoped().has(0));
    let _: Bits<1> = *mask.scoped();

    let o: Overrides<Order> = Order::OVERRIDES;
    let set: Vec<Hook> = Hook::ALL.into_iter().filter(|h| o.has(*h)).collect();
    assert_eq!(
        set,
        [
            Hook::Validate,
            Hook::PreInsert,
            Hook::PostUpdate,
            Hook::AfterCommit
        ]
    );
    assert_eq!(
        format!("{o:?}"),
        "{Validate, PreInsert, PostUpdate, AfterCommit}"
    );
}

#[test]
fn changes_record_values_and_expressions() {
    let mut changes = Changes::<Order>::new();
    assert!(changes.is_empty());
    changes.set(Order::F.code, Code("c".into()));
    changes.set_expr(Order::F.note);
    assert!(matches!(changes.get(Order::F.code), Some(Change::Value(Code(c))) if c == "c"));
    assert!(matches!(changes.get(Order::F.note), Some(Change::Expr)));
    assert!(changes.get(Order::F.id).is_none());
    changes.set(Order::F.note, Some(Code("n".into())));
    assert!(matches!(
        changes.get(Order::F.note),
        Some(Change::Value(Some(_)))
    ));
    assert_eq!(changes.columns().collect::<Vec<_>>(), ["code", "note"]);
    let items: Vec<_> = changes
        .items()
        .map(|(c, cast, carrier, v)| (c, cast, carrier.clone(), v.is_some()))
        .collect();
    assert_eq!(
        items,
        [
            ("code", "text", Type::TEXT, true),
            ("note", "text", Type::TEXT, true)
        ]
    );
    assert!(changes.contains(Order::F.code));
    assert!(changes.remove(Order::F.code));
    assert!(!changes.remove(Order::F.code));
    assert_eq!(changes.len(), 1);
    // Debug never shows a value.
    assert_eq!(format!("{changes:?}"), "[(\"note\", \"value\")]");
}

#[test]
fn errors_match_with_a_wildcard_and_the_small_types_hold() {
    // Error and its struct variants are non_exhaustive: code outside morm
    // matches with `..` and a `_` arm, so a field or variant can be added.
    fn describe(e: &Error) -> &'static str {
        match e {
            Error::Unique { field: Some(_), .. } => "unique field",
            Error::SchemaChanged | Error::Serialization | Error::Deadlock => "retry",
            Error::UnknownEnumValue { .. } => "enum",
            _ => "other",
        }
    }
    assert_eq!(describe(&Error::SchemaChanged), "retry");
    assert_eq!(describe(&Error::NotFound), "other");
    assert_eq!(
        Error::SchemaChanged.to_string(),
        "the schema changed under a statement or session: try again, but outside a \
         transaction check a write first, which may have taken effect"
    );
    assert!(
        size_of::<Error>() <= 48,
        "Error is {} bytes",
        size_of::<Error>()
    );
    assert_eq!(Upserted::Unchanged, Upserted::Unchanged);
    // Every counter the plan names is a field (review 1's S3-1): the pool's
    // (R-0647), the holds (R-0700), locks' (R-0474) and the stale-session
    // machine's; the outbox's (R-0515), with the outbox feature, are checked
    // in morm's own unit test.
    let stats = PoolStats::default();
    let pool = (
        stats.wait_time,
        stats.busy,
        stats.idle,
        stats.waiting,
        stats.size,
    );
    assert_eq!(pool, (Duration::ZERO, 0, 0, 0, 0));
    let holds: &[HoldStat] = &stats.holds;
    assert!(holds.iter().map(|h| h.age).sum::<Duration>() == Duration::ZERO);
    // Each hold says where it was created (owner decision, "Step 03's
    // question 14"); morm's own unit test checks it's the caller's line.
    let created: Vec<&'static std::panic::Location<'static>> =
        holds.iter().map(|h| h.created_at).collect();
    assert!(created.is_empty());
    let locks = (
        stats.deadlocks,
        stats.retries,
        stats.lock_timeouts,
        stats.nested_connection_errors,
    );
    assert_eq!(locks, (0, 0, 0, 0));
    assert_eq!((stats.stale_statements, stats.marker), (0, None));
    assert_eq!(Timestamp::from_unix_micros(5).unix_micros(), 5);
}

// What must compile: the transaction shapes of proof 4 and DH5, run under
// tokio::spawn with a closure reading a captured row by reference. Step 20
// runs them; here they're type-checked.
fn transaction_shapes(db: &'static Db) {
    tokio::spawn(async move {
        let row = Order {
            id: Id(1),
            code: Code("a".into()),
            note: None,
        };
        let mut seen = 0;
        db.transaction(async |tx: &Tx| {
            let _ = &row.code;
            seen += 1;
            tx.lock_timeout(Duration::from_millis(250)).await?;
            tx.transaction(async |inner: &Tx| inner.set_local("app.user", &Shout("x")).await)
                .await
        })
        .await?;
        db.isolation(Isolation::Serializable)
            .statement_timeout(Duration::from_secs(1))
            .lock_timeout(Duration::from_millis(250))
            .transaction(async |_tx: &Tx| {
                seen += 1;
                Ok(())
            })
            .await?;
        db.retry(3)
            .isolation(Isolation::RepeatableRead)
            .transaction_timeout(Duration::from_secs(4))
            .transaction(async |tx: &Tx| {
                let _ = &row.id;
                tx.statement_timeout(Duration::from_secs(1)).await
            })
            .await?;
        db.lock_timeout(Duration::from_millis(99))
            .retry(1)
            .transaction(async move |tx: &Tx| {
                let row = &row;
                Order::post_insert(std::slice::from_ref(row), tx).await
            })
            .await?;
        db.confirmed_transaction(async |tx: &Tx| {
            assert!(tx.tx().is_some());
            Ok(seen)
        })
        .await
    });
}

fn queries_on_any_conn<C: Conn>(conn: &C) -> impl Future<Output = morm::Result<u64>> + Send + '_ {
    let query = Query {
        text: "select 1",
        params: &(),
        cache: Cache::Statement,
        uncounted: true,
    };
    conn.run(query, Count(None))
}

fn send<T: Send>(value: T) -> T {
    value
}

// Every public query entry point on Conn, as a hook's `db: &impl Conn` calls
// it: each value fits its field (an i32 on an Id key, a tuple of them on a
// composite key, Code and str), and what each returns is Send, so a handler
// can await it inside tokio::spawn.
fn entry_points_on_any_conn<C: Conn>(conn: &C, rows: &mut [Order], one: &mut Line) {
    drop(send(conn.get::<Order>(Id(1))));
    drop(send(conn.get::<Order>(1_i32)));
    drop(send(conn.get::<Line>((1_i32, Id(2)))));
    let _ = send(conn.get_q::<Order>());
    let _ = send(conn.select::<Line>());
    let _ = send(conn.select::<Event>());
    let q = select_count("event");
    let _ = send(conn.raw::<Order>(&q));
    let _ = send(conn.raw::<Event>(select_count("event")));
    let _ = send(conn.sql(&q));
    let _ = send(conn.sql(select_count("event")));
    let _ = send(conn.update::<Order>(7_i32));
    let _ = send(conn.update::<Line>((Id(1), 2_i32)));
    let _ = send(conn.update_q::<Event>());
    let _ = send(conn.update_each::<Order>(rows, (Order::F.code, Order::F.note)));
    let _ = send(conn.update_each::<Order>(rows, Order::F.code));
    let _ = send(conn.update_all::<Event>());
    let _ = send(conn.delete::<Order>(Id(1)));
    let _ = send(conn.delete_ids::<Order>(&[1, 2, 3]));
    let _ = send(conn.delete_ids::<Line>(&[(Id(1), Id(2))]));
    let _ = send(conn.delete_q::<Event>());
    let _ = send(conn.delete_all::<Event>());
    let _ = send(conn.insert_stream::<Event>(futures_util::stream::iter(Vec::<Event>::new())));
    let _ = send(conn.insert(one));
    let _ = send(conn.upsert(one, Line::UK.code_on_open_lines));
    let _ = send(conn.insert_many(rows));
    let _ = send(conn.upsert_many(rows, Order::F.code));

    // The calls that take a column take no turbofish: the model comes from
    // the column, and each value must fit the column's field (an i32 on an
    // Id, a str on a Code, a Code on an Option<Code>).
    drop(send(conn.get_by(Order::F.code, "a")));
    drop(send(conn.get_by(Line::F.order, &1_i32)));
    let found = conn.get_where(Order::F.id, "BETWEEN $1 AND $2", &[&1_i32, &Id(9)]);
    let _: &dyn Future<Output = morm::Result<Option<Order>>> = &found;
    drop(send(found));
    let _ = send(conn.get_all_by(Order::F.note, &Code("x".into())));
    let parents = vec![rows[0].clone()];
    let _ = send(conn.load_related(Line::F.order, &parents, |o| o.id));
    let _ = send(conn.load_related(Line::F.order, &parents[..], |o: &Order| o.id.0 as i32));
    let _ = send(conn.delete_by(Order::F.code, "a"));
    let _ = send(conn.delete_by(Line::F.line, &Id(2)));
    let _ = send(conn.delete_where(Order::F.id, "< $1", &[&5_i32]));

    // A list in a comp is wrapped in morm::List, which fits the column element
    // by element; the signatures are unchanged.
    let ids = vec![1_i32, 2];
    drop(send(conn.get_where(
        Order::F.id,
        "<> ALL($1)",
        &[&List(&ids)],
    )));
    let _ = send(conn.delete_where(Order::F.id, "> $1 AND <> ALL($2)", &[&0_i32, &List(&ids)]));
    let _ = send(conn.delete_where(Line::F.line, "= ANY($1)", &[&List(&ids)]));

    // update_only takes a tuple, of one column or several.
    let _ = send(
        conn.upsert(one, Line::UK.code_on_open_lines)
            .update_only((Line::F.code,)),
    );
    let _ = send(
        conn.upsert_many(rows, Order::F.code)
            .update_only((Order::F.code, Order::F.note)),
    );
}

// The calls only `tx` and only `db` have. Type-checked, not run: Db has no
// constructor until step 11, and Tx none until step 17.
fn entry_points_on_tx_and_db(db: &'static Db) {
    tokio::spawn(async move {
        db.transaction(async |tx: &Tx| {
            let _: Option<Order> = tx.get_for_update::<Order>(1_i32).await?;
            let _ = send(tx.lock::<Order>(&[Id(1), Id(2)]));
            let _ = send(tx.lock::<Line>(&[(1_i32, 2_i32)]));
            tx.advisory_lock(&["billing", "reports"]).await?;
            let _ = send(tx.select::<Order>());
            Ok(())
        })
        .await?;
        let _ = send(db.extra_conn().select::<Order>());
        let _ = send(db.groups(G.admin).select::<Order>());
        let _ = send(db.groups(AppMask(Bits::EMPTY)).select::<Line>());
        let _ = send(db.groups(Mask::<Order>::EMPTY).select::<Order>());
        drop(send(db.sudo().get::<Order>(Id(1))));
        // A named pool opens at the call, and its handle is kept.
        let replica: Db = send(db.pool("replica")).await?;
        let _ = send(replica.select::<Order>());
        // A held connection: a plain call, a #[track_caller] function
        // returning a Send future (owner decision, "Step 03's question 14"),
        // and with options a builder ending in .hold(), the same. Queries run
        // on it as on db.
        let held: Held = send(db.hold()).await?;
        let _ = send(held.select::<Order>());
        drop(send(held.get::<Order>(Id(1))));
        let _: HoldOptions<'_> = db.hold_options();
        let _: Held = send(db.hold_options().hold()).await?;
        let stats: PoolStats = db.pool_stats();
        let _ = stats.stale_pending_expiry;
        db.close().await;
        Ok::<(), Error>(())
    });
}

#[tokio::test]
async fn the_query_entry_points_take_their_arguments_and_build_on_any_conn() {
    // Building a builder or a future runs nothing, so this runs on a real
    // connection; awaiting them is each one's step.
    let conn = conn().await;
    let mut rows = vec![Order {
        id: Id(1),
        code: Code("a".into()),
        note: None,
    }];
    let mut one = Line {
        order: Id(1),
        line: Id(1),
        code: Code("b".into()),
    };
    entry_points_on_any_conn(&conn, &mut rows, &mut one);
    let _ = entry_points_on_tx_and_db as fn(&'static Db);
    let _ = entry_points_on_any_conn::<Db>;
    let _ = entry_points_on_any_conn::<Tx>;
    fn conn_send_sync<C: Conn>() {}
    conn_send_sync::<morm::ExtraConn<'static>>();
    conn_send_sync::<morm::Groups<'static, morm::Sudo>>();
    conn_send_sync::<morm::Groups<'static, Mask<Order>>>();
    conn_send_sync::<Held>();
}

// Opening a pool: each call with no options is a plain async fn, whose future
// is Send; with options, Db::options() starts a builder that ends in the same
// verb. Built here, not awaited: step 10 opens the pool.
#[test]
fn opening_a_pool_is_an_async_fn_and_its_options_a_builder() {
    let url = String::from("postgresql:///app");
    drop(send(Db::connect()));
    drop(send(Db::connect_as("jobs")));
    drop(send(Db::connect_to(&url)));
    let options: ConnectOptions = Db::options();
    assert_eq!(format!("{options:?}"), "ConnectOptions { .. }");
    fn send_sync<T: Send + Sync>() {}
    send_sync::<ConnectOptions>();
    send_sync::<HoldOptions<'static>>();
    send_sync::<Held>();
}

// A list in get_where's or delete_where's comp, morm::List(&ids), binds as the
// step that renders the comp will: each value's is_list picks the column's
// cast and carrier, or its list cast and list carrier, and List encodes
// element by element through FitsList, an i32 list into int8[].
#[tokio::test]
async fn a_list_in_a_comp_binds_with_the_columns_list_cast() {
    let conn = conn().await;
    let ids = vec![7_i32, 9];
    let values: &[&dyn Fits<Id>] = &[&1_i32, &List(&ids)];
    assert!(!values[0].is_list());
    assert!(values[1].is_list());
    assert_eq!(format!("{:?}", List(&ids)), "List(..)");
    let column = Order::F.id;
    let typing = |v: &dyn Fits<Id>| {
        if v.is_list() {
            (column.cast_list(), column.list_carrier())
        } else {
            (column.cast(), column.carrier())
        }
    };
    let (cast_1, carrier_1) = typing(values[0]);
    let (cast_2, carrier_2) = typing(values[1]);
    assert_eq!((cast_1, cast_2), ("int8", "int8[]"));
    let text = format!(
        "select count(*) from (values (1::int8), (2), (7), (8), (9)) v (x) \
         where x > ($1::{cast_1}) and x <> ALL(($2::{cast_2}))"
    );
    let q = Sql {
        text: Cow::Owned(text),
        site: None,
        params: (
            Field::<Id, _>::new(values[0], carrier_1),
            Field::<Id, _>::new(values[1], carrier_2),
        ),
        borrows: PhantomData,
    };
    // 2 and 8: above 1, and neither 7 nor 9.
    assert_eq!(count(&conn, &q).await.unwrap(), 2);
}

// Owner decision, "Step 03's question 13": morm::List compiles where one
// value is bound, so each such call checks is_list() first and returns
// Error::ListOutsideComp naming itself before anything is sent. The checks
// step 03 builds run here on a real connection: get, get_by (a List wrapped
// in Some too, review 1's S3-4), a key tuple with a List in it, and a
// Condition's .by. tx.get_for_update has the same check, type-checked below
// (Tx has no constructor until step 17). The hidden markers the later steps
// check are tested too: KeyArg's for tx.lock, Params' for sql!'s values
// through db.sql() and db.raw(), Fits' for get_all_by, delete_by and the
// builders' .by and .qc.
#[tokio::test]
async fn a_list_where_one_value_is_bound_is_refused_before_anything_is_sent() {
    use morm::query::{KeyArg, one_value};

    fn refused<T: std::fmt::Debug>(result: morm::Result<T>) -> &'static str {
        match result {
            Err(Error::ListOutsideComp { call }) => call,
            other => panic!("expected ListOutsideComp, got {other:?}"),
        }
    }
    static IDS: [i32; 2] = [7, 9];

    let conn = conn().await;
    let ids = vec![7_i32, 9];
    let codes = [Code("a".into()), Code("b".into())];
    // Each stub returns its error before reaching its step's statement, which
    // would panic: nothing is sent.
    assert_eq!(refused(conn.get::<Order>(List(&ids)).await), "get");
    assert_eq!(refused(conn.get::<Line>((1_i32, List(&ids))).await), "get");
    assert_eq!(
        refused(conn.get_by(Order::F.id, &List(&ids)).await),
        "get_by"
    );
    assert_eq!(
        refused(conn.get_by(Order::F.note, &Some(List(&codes[..]))).await),
        "get_by"
    );
    let err = conn.get_by(Order::F.id, &List(&ids)).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "`get_by` binds one value, so it can't take `morm::List`; a list belongs only in a \
         `get_where` or `delete_where` comp"
    );

    // A List wrapped in an Option is still a list; None is one value, NULL.
    let some: &dyn Fits<Option<Code>> = &Some(List(&codes[..]));
    let none: &dyn Fits<Option<Code>> = &None::<List<'_, [Code]>>;
    assert!(some.is_list());
    assert!(!none.is_list());

    // Keys: one value, or a tuple with a List anywhere in it.
    assert!(KeyArg::<Id>::is_list(&List(&ids)));
    assert!(!KeyArg::<Id>::is_list(&7_i32));
    assert!(KeyArg::<(Id, Id)>::is_list(&(Id(1), List(&ids))));
    assert!(!KeyArg::<(Id, Id)>::is_list(&(Id(1), 2_i32)));

    // A Condition's .by keeps the mark, and every statement that renders it
    // calls check() first; .any takes a list.
    let by_list = Condition::<Order>::new().by(Order::F.id, List(&IDS[..]));
    assert_eq!(refused(by_list.check()), "by");
    let by_some = Condition::<Order>::new().by(Order::F.note, Some(List(&NO_CODES[..])));
    assert_eq!(refused(by_some.check()), "by");
    let plain = Condition::<Order>::new()
        .by(Order::F.id, 7_i32)
        .any(Order::F.id, vec![1_i32, 2]);
    assert!(plain.check().is_ok());

    // sql!'s values: a List bound as one value through a field is marked, so
    // db.sql() and db.raw() refuse it; free values, a list bound with [] and
    // Params written by hand aren't.
    let n = Id(1);
    let list = List(&ids);
    let with_list = (Free(&n), Field::<Id, _>::new(&list, &Type::INT8));
    assert!(with_list.has_list());
    let without = (
        Free(&n),
        Field::<Id, _>::new(&7_i32, &Type::INT8),
        morm::convert::FieldList::<Id, _>::new(&ids, &Type::INT8_ARRAY),
    );
    assert!(!without.has_list());
    assert!(!OneId(&Id(1)).has_list());
    assert!(!().has_list());

    assert!(one_value("get", false).is_ok());
    assert_eq!(refused(one_value("get", true)), "get");
}

static NO_CODES: [Code; 0] = [];

// Owner decision, "Step 03's S3-2": a write by key takes a value that fits
// the key and converts into the key type with Into, element by element for a
// composite key, so the hooks' Target holds M::Pk; Changes::set converts the
// same way and keeps the field's own type.
#[test]
fn writes_by_key_and_set_convert_into_the_fields_type() {
    use morm::query::IntoKey;

    assert_eq!(IntoKey::<Id>::into_key(7_i32), Id(7));
    assert_eq!(IntoKey::<Id>::to_key(&7_i32), Id(7));
    assert_eq!(IntoKey::<Id>::into_key(Id(3)), Id(3));
    assert_eq!(
        IntoKey::<(Id, Id)>::into_key((Id(1), 2_i32)),
        (Id(1), Id(2))
    );
    assert_eq!(IntoKey::<(Id, Id)>::to_key(&(1_i32, 2_i32)), (Id(1), Id(2)));
    let target: Target<Order> = Target::Id(7_i32.into_key());
    assert!(matches!(target, Target::Id(Id(7))));
    let ids = [1_i32, 2];
    let target: Target<Line> = Target::Ids(ids.iter().map(|&i| (i, i).to_key()).collect());
    assert!(matches!(&target, Target::Ids(keys) if keys[1] == (Id(2), Id(2))));

    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.note, Code("n".into()));
    assert!(matches!(
        changes.get(Order::F.note),
        Some(Change::Value(Some(Code(n)))) if n == "n"
    ));
}

// Owner decisions, "Step 03's question 15" and "Step 03's question 16": a
// write by key and `.set` take a registered value type that converts with
// Into, or a reference to one, copied or cloned, through the hidden
// IntoField, one impl per value type (morm::field_value!). morm registers its
// own types, so these run on Rust's i64, i32 and String before step 13 makes
// them field types; the entry points below run the same shapes on the test
// crate's hand-written, registered Id and Code.
#[test]
#[expect(
    clippy::needless_borrows_for_generic_args,
    reason = "passing a reference is what this tests"
)]
fn a_registered_value_converts_by_value_and_by_reference() {
    use morm::query::{IntoField, IntoKey};

    fn field<T, V: IntoField<T> + Clone>(v: V) -> T {
        // From a borrow, as delete_ids' slice converts, and by value.
        let borrowed = v.to_field();
        drop(borrowed);
        v.into_field()
    }

    // An i64 key: &i64, &&i64, &i32 and i32.
    let id = 5_i64;
    let narrow = 3_i32;
    assert_eq!(field::<i64, _>(&id), 5);
    assert_eq!(field::<i64, _>(&&id), 5);
    assert_eq!(field::<i64, _>(&narrow), 3);
    assert_eq!(field::<i64, _>(narrow), 3);
    assert_eq!(field::<i64, _>(id), 5);
    // A String key: &String and "a".
    let s = String::from("s");
    assert_eq!(field::<String, _>(&s), "s");
    assert_eq!(field::<String, _>("a"), "a");
    assert_eq!(field::<String, _>(&"a"), "a");
    // A list field from a slice or a Vec, by value or by reference.
    let tags = vec![1_i64, 2];
    assert_eq!(field::<Vec<i64>, _>(&tags[..]), [1, 2]);
    assert_eq!(field::<Vec<i64>, _>(&tags), [1, 2]);
    // An Option<i64> field: None, Some(3), 3, &3 and &Some(4).
    assert_eq!(field::<Option<i64>, _>(None), None);
    assert_eq!(field::<Option<i64>, _>(Some(3)), Some(3));
    assert_eq!(field::<Option<i64>, _>(3), Some(3));
    assert_eq!(field::<Option<i64>, _>(&3), Some(3));
    assert_eq!(field::<Option<i64>, _>(&Some(4)), Some(4));
    // morm's own types that exist now, by reference.
    let at = Timestamp::from_unix_micros(9);
    assert_eq!(field::<Timestamp, _>(&at), at);
    assert_eq!(field::<Option<Timestamp>, _>(&at), Some(at));

    // Keys: the same through IntoKey, for one column and for a composite key
    // whose elements are a reference and a str, as (&i64, "b") is.
    let key = Id(5);
    assert_eq!(IntoKey::<Id>::into_key(&key), Id(5));
    assert_eq!(IntoKey::<Id>::into_key(&&key), Id(5));
    assert_eq!(IntoKey::<Id>::into_key(&narrow), Id(3));
    assert_eq!(IntoKey::<Id>::to_key(&&key), Id(5));
    assert_eq!(
        IntoKey::<(Id, Code)>::into_key((&key, "b")),
        (Id(5), Code("b".into()))
    );
    assert_eq!(
        IntoKey::<(Id, Code)>::to_key(&(&narrow, "b")),
        (Id(3), Code("b".into()))
    );
    let code = Code("c".into());
    assert_eq!(IntoKey::<Code>::into_key(&code), code);
    assert_eq!(IntoKey::<Code>::into_key("c"), code);

    // Changes::set on an Option<Code> field: None, Some(v), v, &v and
    // &Some(v), each kept as the field's own type.
    let note = Code("n".into());
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.note, None);
    assert!(matches!(
        changes.get(Order::F.note),
        Some(Change::Value(None))
    ));
    changes.set(Order::F.note, Some(note.clone()));
    assert!(matches!(changes.get(Order::F.note), Some(Change::Value(Some(n))) if *n == note));
    changes.set(Order::F.note, note.clone());
    assert!(matches!(changes.get(Order::F.note), Some(Change::Value(Some(n))) if *n == note));
    changes.set(Order::F.note, &note);
    assert!(matches!(changes.get(Order::F.note), Some(Change::Value(Some(n))) if *n == note));
    changes.set(Order::F.note, &Some(note.clone()));
    assert!(matches!(changes.get(Order::F.note), Some(Change::Value(Some(n))) if *n == note));
    // A Code field: &Code, and a str that converts.
    changes.set(Order::F.code, &note);
    assert!(matches!(changes.get(Order::F.code), Some(Change::Value(n)) if *n == note));
    changes.set(Order::F.code, "a");
    assert!(matches!(changes.get(Order::F.code), Some(Change::Value(Code(n))) if n == "a"));
    assert_eq!(changes.len(), 2);
}

// The entry points take the same shapes: writes by key and reads by key take
// a reference, and what each returns is still Send.
fn writes_and_reads_by_reference<C: Conn>(conn: &C) {
    let id = Id(1);
    let narrow = 2_i32;
    let ids = [Id(1), Id(2)];
    let refs = [&id, &id];
    drop(send(conn.get::<Order>(&id)));
    drop(send(conn.get::<Order>(&&id)));
    drop(send(conn.get::<Line>((&id, &narrow))));
    drop(send(conn.get_by(Order::F.id, &&id)));
    let _ = send(conn.update::<Order>(&id));
    let _ = send(conn.update::<Order>(&&id));
    let _ = send(conn.update::<Order>(&narrow));
    let _ = send(conn.update::<Line>((&id, 2_i32)));
    let _ = send(conn.delete::<Order>(&id));
    let _ = send(conn.delete::<Order>(&narrow));
    let _ = send(conn.delete::<Line>((&id, &narrow)));
    let _ = send(conn.delete_ids::<Order>(&ids));
    let _ = send(conn.delete_ids::<Order>(&refs));
    let _ = send(conn.delete_ids::<Line>(&[(&id, &narrow)]));
}

// A reference to a List is still a list, so a read by key refuses it.
#[tokio::test]
async fn reads_by_key_take_a_reference_and_still_refuse_a_list() {
    let _ = writes_and_reads_by_reference::<PgConn>;
    let _ = writes_and_reads_by_reference::<Db>;
    let _ = writes_and_reads_by_reference::<Tx>;
    let conn = conn().await;
    let ids = vec![7_i32, 9];
    let list = List(&ids);
    assert!(matches!(
        conn.get::<Order>(&list).await,
        Err(Error::ListOutsideComp { call: "get" })
    ));
    assert!(matches!(
        conn.get::<Line>((&Id(1), &list)).await,
        Err(Error::ListOutsideComp { call: "get" })
    ));
    assert!(matches!(
        conn.get_by(Order::F.id, &&list).await,
        Err(Error::ListOutsideComp { call: "get_by" })
    ));
    let by_ref: &dyn Fits<Id> = &&list;
    assert!(by_ref.is_list());
    let plain: &dyn Fits<Id> = &&Id(1);
    assert!(!plain.is_list());
}

#[test]
fn the_frozen_entry_points_type_check() {
    // Referenced, not run: Db has no constructor until step 11.
    let _ = transaction_shapes as fn(&'static Db);
    let _ = queries_on_any_conn::<Db>;
    let _ = queries_on_any_conn::<Tx>;
    let _ = queries_on_any_conn::<PgConn>;
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Db>();
    send_sync::<Tx>();
    send_sync::<Changes<Order>>();
    send_sync::<Condition<Line>>();
    send_sync::<Target<Event>>();
    send_sync::<Committed<Order>>();
    fn object_safe(_: &dyn Param, _: &dyn Fits<Id>, _: &dyn morm::FitsList<Id>) {}
    object_safe(&Id(1), &1_i32, &vec![1_i32]);
    fn pk_value<K: PkValue>() {}
    pk_value::<()>();
    pk_value::<Id>();
    pk_value::<(Id, Code)>();
    fn params<P: Params>(_: &P) {}
    params(&());
}

#[tokio::test]
async fn an_enum_binds_as_text_cast_to_its_name_and_reads_as_text() {
    let conn = conn().await;
    conn.client
        .batch_execute(
            "create type pg_temp.order_state as enum ('new', 'paid');
             create temp table shipment (id int8, state order_state, states order_state[]);",
        )
        .await
        .unwrap();
    let paid = State::Paid;
    let both = vec![State::New, State::Paid];
    let q = Sql {
        text: Cow::Owned(format!(
            "insert into shipment values (1, ($1::{}), ($2::{}))",
            State::CAST,
            <Vec<State> as SqlType>::CAST
        )),
        site: None,
        params: (
            morm::convert::Field::<State, State>::new(&paid, &Type::TEXT),
            Free(&both),
        ),
        borrows: PhantomData,
    };
    assert_eq!(count(&conn, &q).await.unwrap(), 1);
    let read = format!(
        "select state::{}, states::{} from shipment",
        State::READ_AS,
        <Vec<State> as SqlType>::READ_AS
    );
    let row = conn.client.query_one(&read, &[]).await.unwrap();
    assert_eq!(row.get::<_, State>(0), State::Paid);
    assert_eq!(row.get::<_, Vec<State>>(1), both);
    assert_eq!(State::LABELS, ["new", "paid"]);
    assert_eq!(<Vec<State> as SqlType>::LABELS, State::LABELS);
    assert!(Code::LABELS.is_empty());

    // A label this binary doesn't have is UnknownEnumValue, never a panic.
    let row = conn
        .client
        .query_one("select 'lost'::text", &[])
        .await
        .unwrap();
    let err = row.try_get::<_, State>(0).unwrap_err();
    let cause = std::error::Error::source(&err)
        .unwrap()
        .downcast_ref::<Error>()
        .unwrap();
    assert!(
        matches!(cause, Error::UnknownEnumValue { type_name: "order_state", label } if label == "lost")
    );
}
