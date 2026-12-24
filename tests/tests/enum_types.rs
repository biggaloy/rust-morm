//! Step 56's end-to-end check on Postgres: `TextEnum`, `PgEnum`, `PgDomain`
//! and `PgComposite` round-trip through columns and parameters on tables and
//! types created by hand, and `PgEnum` values still bind and decode after
//! `ADD VALUE` and a hand-run type swap, on a connection open throughout and
//! on one opened afterwards.
//!
//! This crate has no `morm::field_value!` line: each derive registers its
//! type (T-0335).

use morm::convert::Free;
use morm::{
    Change, Changes, Conn, Error, Model, Params, PgComposite, PgDomain, PgEnum, Query, RowSink,
    SqlType, TextEnum,
};
use morm_tests::{connect, endpoints, simple_rows, target};
use tokio_postgres::types::{FromSql, ToSql, Type};
use tokio_postgres::{Client, Row};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

#[derive(TextEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Pending,
    AwaitingPayment,
}

#[derive(TextEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Happy,
    #[text_enum(unknown)]
    Other,
}

/// `Mood` without the fallback.
#[derive(TextEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Strict {
    #[default]
    Happy,
}

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrderState {
    #[default]
    New,
    AwaitingPayment,
    #[pg_enum(value = "paid", was = "settled")]
    Paid,
}

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "ship_kind")]
pub enum Ship {
    #[default]
    Air,
    #[pg_enum(value = "by-sea")]
    Sea,
    #[pg_enum(unknown)]
    Other,
}

/// The enum T-0148 changes under the binary.
#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "st")]
pub enum St {
    #[default]
    New,
    Paid,
    Shipped,
    Refunded,
}

#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
pub struct Email(pub String);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "posint")]
pub struct PosInt(pub i32);

#[derive(PgComposite, Clone, Debug, Default, PartialEq)]
pub struct Address {
    pub street: String,
    pub zip: Option<i32>,
}

#[derive(PgComposite, Clone, Debug, Default, PartialEq)]
#[pg_type(name = "parcel")]
pub struct Parcel {
    pub to: Address,
    pub tags: Vec<Option<String>>,
    pub state: OrderState,
}

/// A schema of its own, so tests on one server don't meet, on `client`.
async fn schema(client: &Client, name: &str) {
    for sql in [
        format!("DROP SCHEMA IF EXISTS {name} CASCADE"),
        format!("CREATE SCHEMA {name}"),
    ] {
        simple_rows(client, &sql).await;
    }
    enter(client, name).await;
}

/// Puts `client` in schema `name`.
async fn enter(client: &Client, name: &str) {
    simple_rows(client, &format!("SET search_path TO {name}, public")).await;
}

/// A new connection in schema `name`.
async fn connect_in(name: &str) -> Client {
    let client = connect().await;
    enter(&client, name).await;
    client
}

async fn run(client: &Client, sql: &str) {
    client
        .batch_execute(sql)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// A parameter as `query_typed` takes it: the value and its carrier.
fn p<T: ToSql + SqlType + Sync>(v: &T) -> (&(dyn ToSql + Sync), Type) {
    (v, T::CARRIER)
}

/// A list parameter: its list carrier.
fn pl<T: ToSql + SqlType + Sync>(v: &Vec<T>) -> (&(dyn ToSql + Sync), Type) {
    (v, T::LIST_CARRIER)
}

/// Any column's bytes as text: what Postgres sends for an enum column read
/// without a cast, by a statement prepared before `ADD VALUE`.
struct Raw(String);

impl<'a> FromSql<'a> for Raw {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, BoxError> {
        Ok(Raw(std::str::from_utf8(raw)?.to_owned()))
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

/// Counts the rows a statement returns.
struct Count;

impl RowSink for Count {
    type Output = u64;
    fn row(&mut self, _: Row) -> morm::Result<()> {
        Ok(())
    }
    fn finish(self, rows: u64) -> morm::Result<u64> {
        Ok(rows)
    }
}

/// Runs `text` with `params` on `conn` through `Conn::run`, the internal
/// entry point every public statement call builds on.
async fn run_on<P: Params + ?Sized>(conn: &impl Conn, text: &str, params: &P) -> morm::Result<u64> {
    conn.run(
        Query {
            text,
            params,
            cache: morm::Cache::None,
            uncounted: false,
        },
        Count,
    )
    .await
}

/// A connection held from morm's own pool on the target, over TCP, in
/// schema `name`; the pool is kept beside it.
async fn held_in(name: &str) -> (morm::Db, morm::Held) {
    let e = endpoints();
    let (host, port) = &e.tcp;
    let db = target()
        .dsn
        .split_whitespace()
        .find_map(|kv| kv.strip_prefix("dbname="))
        .unwrap_or("postgres");
    let url = format!("postgres://{}@{host}:{port}/{db}?sslmode=disable", e.user);
    // A small pool, so the tests that hold one at once stay inside the
    // process's connection budget.
    let pool = morm::Db::options().max(4).connect_to(&url).await.unwrap();
    let held = pool.hold().await.unwrap();
    run_on(&held, &format!("SET search_path TO {name}, public"), &())
        .await
        .unwrap();
    (pool, held)
}

// ---- T-0141: domains and composites through columns and parameters ----

#[morm::model(table = "things", no_default)]
#[derive(Clone, PartialEq)]
pub struct Things {
    #[col(pk)]
    pub id: i32,
    pub email: Email,
    pub emails: Vec<Email>,
    pub pos: PosInt,
    pub poses: Vec<PosInt>,
    pub addr: Address,
    pub addrs: Vec<Address>,
    pub parcel: Option<Parcel>,
}

const THINGS: &str = "
    CREATE TYPE order_state AS ENUM ('new', 'awaiting_payment', 'paid', 'settled');
    CREATE DOMAIN email AS text CHECK (VALUE LIKE '%@%');
    CREATE DOMAIN posint AS integer CHECK (VALUE > 0);
    CREATE TYPE address AS (street text, zip integer);
    CREATE TYPE parcel AS (\"to\" address, tags text[], state order_state);
    CREATE TABLE things (
        id int4 PRIMARY KEY, email email, emails email[], pos posint, poses posint[],
        addr address, addrs address[], parcel parcel
    );";

/// Rows whose composites hold every character Postgres's text form quotes.
fn things() -> Vec<Things> {
    let tricky = [
        "a,b",
        "",
        "a\\b\"c",
        " lead",
        "(x)",
        "NULL",
        "tab\there",
        "é",
    ];
    tricky
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let n = i32::try_from(i).unwrap() + 1;
            Things {
                id: n,
                email: Email(format!("{s}@x")),
                emails: vec![Email("a@b".into()), Email(format!("{s}@y"))],
                pos: PosInt(n),
                poses: vec![PosInt(n), PosInt(n + 1)],
                addr: Address {
                    street: (*s).to_owned(),
                    zip: (i % 2 == 0).then_some(n),
                },
                addrs: vec![
                    Address {
                        street: (*s).to_owned(),
                        zip: None,
                    },
                    Address::default(),
                ],
                parcel: (i != 3).then(|| Parcel {
                    to: Address {
                        street: format!("{s},{s}"),
                        zip: Some(n),
                    },
                    tags: vec![Some((*s).to_owned()), None, Some("NULL".into())],
                    state: OrderState::Paid,
                }),
            }
        })
        .collect()
}

fn insert_things() -> String {
    format!(
        "INSERT INTO things VALUES (($1::int4), ($2::{}), ($3::{}), ($4::{}), ($5::{}), \
         ($6::{}), ($7::{}), ($8::{}))",
        Email::CAST,
        <Vec<Email> as SqlType>::CAST,
        PosInt::CAST,
        <Vec<PosInt> as SqlType>::CAST,
        Address::CAST,
        <Vec<Address> as SqlType>::CAST,
        Parcel::CAST,
    )
}

async fn put_thing(client: &Client, t: &Things, prepared: bool) {
    let params = [
        (&t.id as &(dyn ToSql + Sync), Type::INT4),
        p(&t.email),
        pl(&t.emails),
        p(&t.pos),
        pl(&t.poses),
        p(&t.addr),
        pl(&t.addrs),
        (&t.parcel, Parcel::CARRIER),
    ];
    if prepared {
        let types: Vec<Type> = params.iter().map(|(_, ty)| ty.clone()).collect();
        let st = client
            .prepare_typed(&insert_things(), &types)
            .await
            .unwrap();
        let values: Vec<&(dyn ToSql + Sync)> = params.iter().map(|(v, _)| *v).collect();
        client.execute(&st, &values).await.unwrap();
    } else {
        client.query_typed(&insert_things(), &params).await.unwrap();
    }
}

// covers: T-0141, R-0189, R-0961, R-1241, R-1233
#[tokio::test]
async fn domains_and_composites_round_trip_through_columns_and_parameters() {
    let client = connect().await;
    schema(&client, "e56_things").await;
    run(&client, THINGS).await;
    let rows = things();
    for (i, t) in rows.iter().enumerate() {
        put_thing(&client, t, i % 2 == 0).await;
    }
    // Read through the model's own column list, which reads each composite
    // as text and each domain array as its base's array.
    let sql = format!("SELECT {} FROM things ORDER BY id", Things::SELECT);
    let got: Vec<Things> = client
        .query(&sql, &[])
        .await
        .unwrap()
        .iter()
        .map(|r| Things::from_row(r).unwrap())
        .collect();
    assert!(got == rows, "{got:?}");
    // Postgres's own text form of each composite reads back the same.
    let printed = client
        .query(
            "SELECT addr::text, parcel::text FROM things ORDER BY id",
            &[],
        )
        .await
        .unwrap();
    for (row, t) in printed.iter().zip(&rows) {
        assert!(
            Address::from_sql(&Type::TEXT, row.get::<_, &str>(0).as_bytes()).unwrap() == t.addr
        );
    }
    // Each as a parameter in a condition, a domain list with = ANY.
    let target = &rows[2];
    let st = client
        .prepare_typed(
            &format!(
                "SELECT id FROM things WHERE addr = ($1::{}) AND parcel = ($2::{}) \
                 AND pos = ANY(($3::{})) AND email = ($4::{})",
                Address::CAST,
                Parcel::CAST,
                <Vec<PosInt> as SqlType>::CAST,
                Email::CAST
            ),
            &[
                Address::CARRIER,
                Parcel::CARRIER,
                PosInt::LIST_CARRIER,
                Email::CARRIER,
            ],
        )
        .await
        .unwrap();
    let poses = vec![PosInt(3), PosInt(99)];
    let found = client
        .query(&st, &[&target.addr, &target.parcel, &poses, &target.email])
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].get::<_, i32>(0), 3);
    // A domain's constraint holds on a value cast to the domain.
    let bad = client
        .query_typed(&format!("SELECT ($1::{})", PosInt::CAST), &[p(&PosInt(0))])
        .await
        .unwrap_err();
    assert_eq!(
        bad.code(),
        Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
    );
}

// ---- T-0141 and T-0301: domains over domains, and a domain over citext ----

/// Two and three domains deep, over `posint` (S56-3).
#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "smallpos")]
pub struct SmallPos(pub PosInt);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "tinypos")]
pub struct TinyPos(pub SmallPos);

/// A domain over `citext`, a base morm doesn't map, with a `String` inside,
/// and a domain over that one (question 1 (a)).
#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "ci_email")]
pub struct CiEmail(pub String);

#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "work_email")]
pub struct WorkEmail(pub CiEmail);

#[morm::model(table = "nested", no_default)]
#[derive(Clone, PartialEq)]
pub struct Nested {
    #[col(pk)]
    pub id: i32,
    pub small: SmallPos,
    pub smalls: Vec<SmallPos>,
    pub tiny: TinyPos,
    pub tinys: Vec<TinyPos>,
    pub ci: CiEmail,
    pub cis: Vec<CiEmail>,
    pub work: Option<WorkEmail>,
    pub works: Vec<WorkEmail>,
}

const NESTED: &str = "
    CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
    CREATE DOMAIN posint AS integer CHECK (VALUE > 0);
    CREATE DOMAIN smallpos AS posint CHECK (VALUE < 1000);
    CREATE DOMAIN tinypos AS smallpos CHECK (VALUE < 100);
    CREATE DOMAIN ci_email AS citext CHECK (VALUE LIKE '%@%');
    CREATE DOMAIN work_email AS ci_email CHECK (VALUE LIKE '%@work%');
    CREATE TABLE nested (
        id int4 PRIMARY KEY, small smallpos, smalls smallpos[], tiny tinypos, tinys tinypos[],
        ci ci_email, cis ci_email[], work work_email, works work_email[]
    );";

// covers: T-0141, T-0301, R-1241, R-0961
#[tokio::test]
async fn domains_over_domains_and_over_citext_read_with_no_lookup() {
    let client = connect().await;
    schema(&client, "e56_nested").await;
    run(&client, NESTED).await;
    // Every column the model reads comes back as a built-in type, so the
    // driver looks nothing up: a list of a domain over a domain as its
    // base's array, two and three deep, and a domain over citext as text.
    assert_eq!(
        Nested::SELECT,
        "\"id\", \"small\", \"smalls\"::int4[], \"tiny\", \"tinys\"::int4[], \"ci\"::text, \
         \"cis\"::text[], \"work\"::text, \"works\"::text[]"
    );
    let select = format!("SELECT {} FROM nested ORDER BY id", Nested::SELECT);
    let st = client.prepare(&select).await.unwrap();
    let types: Vec<Type> = st.columns().iter().map(|c| c.type_().clone()).collect();
    assert_eq!(
        types,
        [
            Type::INT4,
            Type::INT4,
            Type::INT4_ARRAY,
            Type::INT4,
            Type::INT4_ARRAY,
            Type::TEXT,
            Type::TEXT_ARRAY,
            Type::TEXT,
            Type::TEXT_ARRAY,
        ]
    );
    // Without the casts, Postgres sends each list as its domain's own array
    // type and the citext domain as citext, none built in: what the casts
    // keep from the driver.
    let raw = client
        .prepare("SELECT smalls, tinys, ci, cis FROM nested")
        .await
        .unwrap();
    for c in raw.columns() {
        assert!(c.type_().oid() >= 16384, "{}: {}", c.name(), c.type_());
    }
    // Round trips through parameters, each cast to its own domain, and the
    // model's column list.
    let rows: Vec<Nested> = (1..=3)
        .map(|n| Nested {
            id: n,
            small: SmallPos(PosInt(n * 100)),
            smalls: vec![SmallPos(PosInt(n)), SmallPos(PosInt(999))],
            tiny: TinyPos(SmallPos(PosInt(n * 10))),
            tinys: vec![TinyPos(SmallPos(PosInt(n))), TinyPos(SmallPos(PosInt(99)))],
            ci: CiEmail(format!("Mixed{n}@Case")),
            cis: vec![CiEmail("a@b".into()), CiEmail(format!("x,\"y\"{n}@z"))],
            work: (n != 2).then(|| WorkEmail(CiEmail(format!("me{n}@Work")))),
            works: vec![WorkEmail(CiEmail("you@work".into()))],
        })
        .collect();
    let insert = format!(
        "INSERT INTO nested VALUES (($1::int4), ($2::{}), ($3::{}), ($4::{}), ($5::{}), \
         ($6::{}), ($7::{}), ($8::{}), ($9::{}))",
        SmallPos::CAST,
        <Vec<SmallPos> as SqlType>::CAST,
        TinyPos::CAST,
        <Vec<TinyPos> as SqlType>::CAST,
        CiEmail::CAST,
        <Vec<CiEmail> as SqlType>::CAST,
        WorkEmail::CAST,
        <Vec<WorkEmail> as SqlType>::CAST,
    );
    for r in &rows {
        client
            .query_typed(
                &insert,
                &[
                    (&r.id, Type::INT4),
                    p(&r.small),
                    pl(&r.smalls),
                    p(&r.tiny),
                    pl(&r.tinys),
                    p(&r.ci),
                    pl(&r.cis),
                    (&r.work, WorkEmail::CARRIER),
                    pl(&r.works),
                ],
            )
            .await
            .unwrap();
    }
    let got: Vec<Nested> = client
        .query(&st, &[])
        .await
        .unwrap()
        .iter()
        .map(|r| Nested::from_row(r).unwrap())
        .collect();
    assert!(got == rows, "{got:?}");
    // Each domain's constraint holds, the innermost's too.
    for (sql, value) in [
        (format!("SELECT ($1::{})", TinyPos::CAST), 100),
        (format!("SELECT ($1::{})", TinyPos::CAST), 0),
        (format!("SELECT ($1::{})", SmallPos::CAST), 1000),
    ] {
        let e = client
            .query_typed(&sql, &[(&value, Type::INT4)])
            .await
            .unwrap_err();
        assert_eq!(
            e.code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION),
            "{sql} {value}"
        );
    }
    // citext compares without case, through the domain's cast.
    let found = client
        .query_typed(
            &format!("SELECT id FROM nested WHERE ci = ($1::{})", CiEmail::CAST),
            &[p(&CiEmail("MIXED2@case".into()))],
        )
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].get::<_, i32>(0), 2);
}

// ---- T-0344: a domain over a list type, as a scalar field ----

/// A domain over `text[]`, one over `text[]` whose elements may be NULL,
/// one over `int4[]` and one over an enum's array (fix 1's question 2 (a)).
#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tags(pub Vec<String>);

#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "maybe_tags")]
pub struct MaybeTags(pub Vec<Option<String>>);

#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "scores")]
pub struct Scores(pub Vec<i32>);

#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "states")]
pub struct States(pub Vec<OrderState>);

#[morm::model(table = "tagged", no_default)]
#[derive(Clone, PartialEq)]
pub struct Tagged {
    #[col(pk)]
    pub id: i32,
    pub tags: Tags,
    pub maybe: Option<MaybeTags>,
    pub scores: Scores,
    pub states: States,
}

/// The same domains named by an explicit `sql`, for their columns only
/// (S56-11).
#[morm::model(table = "tagged_named", no_default)]
#[derive(Clone, PartialEq)]
pub struct TaggedNamed {
    #[col(pk)]
    pub id: i32,
    #[col(sql = "tags")]
    pub tags: Tags,
    #[col(sql = "maybe_tags")]
    pub maybe: Option<MaybeTags>,
    #[col(sql = "scores")]
    pub scores: Scores,
}

const TAGGED: &str = "
    CREATE TYPE order_state AS ENUM ('new', 'awaiting_payment', 'paid');
    CREATE DOMAIN tags AS text[] CHECK (cardinality(VALUE) < 5);
    CREATE DOMAIN maybe_tags AS text[];
    CREATE DOMAIN scores AS int4[] CHECK (0 <> ALL (VALUE));
    CREATE DOMAIN states AS order_state[];
    CREATE TABLE tagged (
        id int4 PRIMARY KEY, tags tags NOT NULL, maybe maybe_tags, scores scores NOT NULL,
        states states NOT NULL
    );";

// covers: T-0344, R-1241, R-0961
#[tokio::test]
async fn a_domain_over_a_list_type_round_trips_as_a_scalar_field() {
    let client = connect().await;
    schema(&client, "e56_tagged").await;
    run(&client, TAGGED).await;
    // Each list domain reads as a built-in array: text[] through a text
    // form, int4[] as Postgres sends a scalar domain, as its base type.
    assert_eq!(
        Tagged::SELECT,
        "\"id\", \"tags\"::text[], \"maybe\"::text[], \"scores\", \"states\"::text[]"
    );
    let select = format!("SELECT {} FROM tagged ORDER BY id", Tagged::SELECT);
    let st = client.prepare(&select).await.unwrap();
    let types: Vec<Type> = st.columns().iter().map(|c| c.type_().clone()).collect();
    assert_eq!(
        types,
        [
            Type::INT4,
            Type::TEXT_ARRAY,
            Type::TEXT_ARRAY,
            Type::INT4_ARRAY,
            Type::TEXT_ARRAY,
        ]
    );
    assert_eq!(
        (Tags::CAST, Tags::CARRIER, Scores::CARRIER),
        ("\"tags\"", Type::TEXT_ARRAY, Type::INT4_ARRAY)
    );
    let rows = vec![
        Tagged {
            id: 1,
            tags: Tags(vec!["a".into(), "b c".into()]),
            maybe: Some(MaybeTags(vec![Some("x".into()), None, Some("NULL".into())])),
            scores: Scores(vec![1, -2, 3]),
            states: States(vec![OrderState::Paid, OrderState::New]),
        },
        // Empty lists, and NULL for the whole optional one.
        Tagged {
            id: 2,
            tags: Tags(vec![]),
            maybe: None,
            scores: Scores(vec![]),
            states: States(vec![]),
        },
        // Quoting: commas, quotes, backslashes, braces, spaces, an empty
        // string and the word NULL.
        Tagged {
            id: 3,
            tags: Tags(vec![
                "a,b".into(),
                "\"q\"".into(),
                "back\\slash".into(),
                "{}".into(),
            ]),
            maybe: Some(MaybeTags(vec![
                Some(String::new()),
                Some(" pad ".into()),
                None,
                Some("NULL".into()),
            ])),
            scores: Scores(vec![i32::MIN, i32::MAX]),
            states: States(vec![OrderState::AwaitingPayment]),
        },
        Tagged {
            id: 4,
            tags: Tags(vec!["only".into()]),
            maybe: Some(MaybeTags(vec![])),
            scores: Scores(vec![7]),
            states: States(vec![OrderState::Paid]),
        },
    ];
    let insert = format!(
        "INSERT INTO tagged VALUES (($1::int4), ($2::{}), ($3::{}), ($4::{}), ($5::{}))",
        Tags::CAST,
        MaybeTags::CAST,
        Scores::CAST,
        States::CAST,
    );
    for r in &rows {
        client
            .query_typed(
                &insert,
                &[
                    (&r.id, Type::INT4),
                    p(&r.tags),
                    (&r.maybe, MaybeTags::CARRIER),
                    p(&r.scores),
                    p(&r.states),
                ],
            )
            .await
            .unwrap();
    }
    let got: Vec<Tagged> = client
        .query(&st, &[])
        .await
        .unwrap()
        .iter()
        .map(|r| Tagged::from_row(r).unwrap())
        .collect();
    assert!(got == rows, "{got:?}");
    // Postgres holds what was written: a NULL element as NULL, the word
    // NULL as a string, an empty list as an empty array.
    let held = simple_rows(
        &client,
        "SELECT maybe[2] IS NULL, maybe[3], cardinality(tags), tags[2], \
         cardinality(scores) FROM tagged WHERE id IN (1, 2) ORDER BY id",
    )
    .await;
    assert_eq!(held[0].get(0), Some("t"));
    assert_eq!(held[0].get(1), Some("NULL"));
    assert_eq!(held[0].get(2), Some("2"));
    assert_eq!(held[0].get(3), Some("b c"));
    assert_eq!(held[1].get(2), Some("0"));
    assert_eq!(held[1].get(4), Some("0"));
    // The domain's own CHECK applies to a free value cast to it.
    let e = client
        .query_typed(
            &format!("SELECT ($1::{})", Scores::CAST),
            &[p(&Scores(vec![0]))],
        )
        .await
        .unwrap_err();
    assert_eq!(
        e.code(),
        Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
    );
    // Uncast, Postgres sends a domain over a built-in array as that array,
    // so even a bare column needs no lookup.
    let raw = client
        .prepare("SELECT tags, maybe, scores FROM tagged")
        .await
        .unwrap();
    for c in raw.columns() {
        assert!(c.type_().oid() < 16384, "{}: {}", c.name(), c.type_());
    }
    // A field's column casts to the domain and carries its base's array,
    // and, like a list field's, has no list of its own.
    let field = Tagged::F.tags;
    assert_eq!(
        (field.cast(), field.carrier().clone()),
        ("\"tags\"", Type::TEXT_ARRAY)
    );
    assert_eq!(Tagged::F.scores.carrier().clone(), Type::INT4_ARRAY);
    // No list cast and an `unknown` list carrier, with an explicit `sql`
    // naming the domain or without one (S56-11).
    for (name, cast_list, list_carrier) in [
        (
            "tags",
            Tagged::F.tags.cast_list(),
            Tagged::F.tags.list_carrier(),
        ),
        (
            "maybe",
            Tagged::F.maybe.cast_list(),
            Tagged::F.maybe.list_carrier(),
        ),
        (
            "scores",
            Tagged::F.scores.cast_list(),
            Tagged::F.scores.list_carrier(),
        ),
        (
            "states",
            Tagged::F.states.cast_list(),
            Tagged::F.states.list_carrier(),
        ),
        (
            "named tags",
            TaggedNamed::F.tags.cast_list(),
            TaggedNamed::F.tags.list_carrier(),
        ),
        (
            "named maybe",
            TaggedNamed::F.maybe.cast_list(),
            TaggedNamed::F.maybe.list_carrier(),
        ),
        (
            "named scores",
            TaggedNamed::F.scores.cast_list(),
            TaggedNamed::F.scores.list_carrier(),
        ),
    ] {
        assert_eq!(
            (cast_list, list_carrier.clone()),
            ("", Type::UNKNOWN),
            "{name}"
        );
    }
    assert_eq!(TaggedNamed::F.tags.cast(), "tags");
    // Written through morm's own statement path, as free values cast to
    // each domain, and read back exactly.
    let (_pool, held) = held_in("e56_tagged").await;
    let five = Tagged {
        id: 5,
        tags: Tags(vec!["x\"y".into(), String::new()]),
        maybe: Some(MaybeTags(vec![None, None])),
        scores: Scores(vec![-1]),
        states: States(vec![OrderState::New, OrderState::Paid]),
    };
    let params = (
        Free(&five.id),
        Free(&five.tags),
        Free(&five.maybe),
        Free(&five.scores),
        Free(&five.states),
    );
    assert_eq!(run_on(&held, &insert, &params).await.unwrap(), 1);
    let row = client
        .query_one(
            &format!("SELECT {} FROM tagged WHERE id = 5", Tagged::SELECT),
            &[],
        )
        .await
        .unwrap();
    assert!(Tagged::from_row(&row).unwrap() == five);
}

// ---- T-0142: a plain String on a text domain ----

#[morm::model(table = "notes", no_default)]
pub struct Notes {
    #[col(pk)]
    pub id: i32,
    #[col(sql = "dtext")]
    pub body: String,
}

// covers: T-0142
#[tokio::test]
async fn a_plain_string_binds_to_a_text_domain_column() {
    let client = connect().await;
    schema(&client, "e56_notes").await;
    run(
        &client,
        "CREATE DOMAIN dtext AS text CHECK (VALUE <> 'bad');
         CREATE TABLE notes (id int4 PRIMARY KEY, body dtext NOT NULL);",
    )
    .await;
    let body = String::from("hello");
    // Bound through the field: cast to the domain, carried as text.
    let field = Notes::F.body;
    client
        .query_typed(
            &format!("INSERT INTO notes VALUES (1, ($1::{}))", field.cast()),
            &[(&body, field.carrier().clone())],
        )
        .await
        .unwrap();
    // Free, as its own type, text: Postgres assigns text to the domain.
    client
        .query_typed(
            "INSERT INTO notes VALUES (2, ($1::text))",
            &[(&body, Type::TEXT)],
        )
        .await
        .unwrap();
    let found = client
        .query_typed(
            "SELECT count(*) FROM notes WHERE body = ($1::text)",
            &[(&body, Type::TEXT)],
        )
        .await
        .unwrap();
    assert_eq!(found[0].get::<_, i64>(0), 2);
    // Read back through the model, which reads the domain as text.
    let sql = format!("SELECT {} FROM notes ORDER BY id", Notes::SELECT);
    assert_eq!(Notes::SELECT, "\"id\", \"body\"::text");
    for row in client.query(&sql, &[]).await.unwrap() {
        assert_eq!(Notes::from_row(&row).unwrap().body, "hello");
    }
    // The domain's CHECK applies to a free String too.
    let bad = String::from("bad");
    let e = client
        .query_typed(
            "INSERT INTO notes VALUES (3, ($1::text))",
            &[(&bad, Type::TEXT)],
        )
        .await
        .unwrap_err();
    assert_eq!(
        e.code(),
        Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
    );
}

// ---- T-0343: times and dates inside a composite ----

/// A composite of every time type morm maps by default, as Postgres's ISO
/// text holds them (R-1308).
#[derive(PgComposite, Clone, Debug, PartialEq)]
#[pg_type(name = "stamps")]
pub struct Stamps {
    pub at: morm::Timestamp,
    pub odt: time::OffsetDateTime,
    pub pdt: time::PrimitiveDateTime,
    pub day: time::Date,
    pub clock: time::Time,
    pub maybe: Option<morm::Timestamp>,
    pub days: Vec<time::Date>,
}

#[morm::model(table = "stamped", no_default)]
#[derive(Clone, PartialEq)]
pub struct Stamped {
    #[col(pk)]
    pub id: i32,
    pub s: Option<Stamps>,
    pub ss: Vec<Stamps>,
}

const STAMPED: &str = "
    CREATE TYPE stamps AS (
        at timestamptz, odt timestamptz, pdt timestamp, day date, clock time,
        maybe timestamptz, days date[]
    );
    CREATE TABLE stamped (id int4 PRIMARY KEY, s stamps, ss stamps[]);";

fn stamps() -> Vec<Stamps> {
    use time::{Date, Month, PrimitiveDateTime, Time};
    let date = |y, m, d| Date::from_calendar_date(y, Month::try_from(m).unwrap(), d).unwrap();
    let when = [
        // A fraction, nanoseconds past the microsecond dropped on the way.
        (
            date(2024, 1, 2),
            Time::from_hms_nano(3, 4, 5, 123_456_789).unwrap(),
        ),
        // Midnight, a whole second, a leap day.
        (date(2024, 2, 29), Time::MIDNIGHT),
        // Before year 1, printed with BC, and the last moment of a day.
        (
            date(-43, 3, 15),
            Time::from_hms_micro(23, 59, 59, 999_999).unwrap(),
        ),
        // The time crate's last year.
        (
            date(9999, 12, 31),
            Time::from_hms_micro(0, 0, 0, 1).unwrap(),
        ),
        (date(1, 1, 1), Time::from_hms(12, 0, 0).unwrap()),
    ];
    when.iter()
        .enumerate()
        .map(|(i, &(d, t))| {
            let pdt = PrimitiveDateTime::new(d, t);
            let odt = pdt.assume_utc();
            let at = morm::Timestamp::from_unix_micros(
                i64::try_from(odt.unix_timestamp_nanos().div_euclid(1000)).unwrap(),
            );
            Stamps {
                at,
                odt,
                pdt,
                day: d,
                clock: t,
                maybe: (i % 2 == 0).then_some(at),
                days: vec![d, date(2000, 1, 1)],
            }
        })
        .collect()
}

/// `s` as Postgres stores it: to the microsecond.
fn stored(s: &Stamps) -> Stamps {
    let micro = |t: time::Time| t.replace_nanosecond(t.nanosecond() / 1000 * 1000).unwrap();
    Stamps {
        odt: s.odt.replace_time(micro(s.odt.time())),
        pdt: s.pdt.replace_time(micro(s.pdt.time())),
        clock: micro(s.clock),
        ..s.clone()
    }
}

// covers: T-0343, R-1308, R-1241
#[tokio::test]
async fn times_and_dates_round_trip_inside_a_composite() {
    let client = connect().await;
    schema(&client, "e56_stamps").await;
    run(&client, STAMPED).await;
    let values = stamps();
    let insert = format!(
        "INSERT INTO stamped VALUES (($1::int4), ($2::{}), ($3::{}))",
        Stamps::CAST,
        <Vec<Stamps> as SqlType>::CAST
    );
    for (i, s) in values.iter().enumerate() {
        let id = i32::try_from(i).unwrap();
        let one = Some(s.clone());
        let all = values.clone();
        client
            .query_typed(
                &insert,
                &[(&id, Type::INT4), (&one, Stamps::CARRIER), pl(&all)],
            )
            .await
            .unwrap();
    }
    let want: Vec<Stamps> = values.iter().map(stored).collect();
    let select = format!("SELECT {} FROM stamped ORDER BY id", Stamped::SELECT);
    // Read in sessions in UTC and in another zone: an instant comes back
    // with that zone's offset, `+05:30`, which is taken off.
    for zone in ["UTC", "Asia/Kolkata"] {
        run(&client, &format!("SET TimeZone = '{zone}'")).await;
        let got: Vec<Stamped> = client
            .query(&select, &[])
            .await
            .unwrap()
            .iter()
            .map(|r| Stamped::from_row(r).unwrap())
            .collect();
        for (row, w) in got.iter().zip(&want) {
            assert!(row.s.as_ref() == Some(w), "{zone}: {:?}", row.s);
            assert!(row.ss == want, "{zone}: {:?}", row.ss);
        }
    }
    // Postgres reads what morm writes as the same values it holds.
    run(&client, "SET TimeZone = 'UTC'").await;
    let printed = client
        .query_one(
            "SELECT (s).at::text, (s).pdt::text, (s).day::text, (s).clock::text \
             FROM stamped WHERE id = 2",
            &[],
        )
        .await
        .unwrap();
    let cols: Vec<&str> = (0..4).map(|i| printed.get(i)).collect();
    assert_eq!(
        cols,
        [
            "0044-03-15 23:59:59.999999+00 BC",
            "0044-03-15 23:59:59.999999 BC",
            "0044-03-15 BC",
            "23:59:59.999999"
        ]
    );
    // infinity is no value of a Rust time type: Error::OutOfRange, as for a
    // time column.
    run(
        &client,
        "INSERT INTO stamped VALUES (100, ROW('infinity', now(), now(), now(), '00:00', NULL, \
         '{}')::stamps, '{}')",
    )
    .await;
    let rows = client
        .query(
            &format!("SELECT {} FROM stamped WHERE id = 100", Stamped::SELECT),
            &[],
        )
        .await
        .unwrap();
    let e = Stamped::from_row(&rows[0]).unwrap_err();
    assert!(matches!(e, Error::OutOfRange { .. }), "{e:?}");
    // Another DateStyle's text is refused loudly, never misread.
    run(
        &client,
        "DELETE FROM stamped WHERE id = 100; SET DateStyle = 'SQL, DMY'",
    )
    .await;
    let rows = client.query(&select, &[]).await.unwrap();
    let e = Stamped::from_row(&rows[0]).unwrap_err();
    let mut chain = e.to_string();
    let mut cause = std::error::Error::source(&e);
    while let Some(c) = cause {
        chain = format!("{chain}: {c}");
        cause = c.source();
    }
    assert!(chain.contains("DateStyle"), "{chain}");
}

/// A naive time on a `timestamptz` attribute, which R-1207 allows, beside
/// one on a `timestamp` attribute (S56-10), each attribute named by
/// `#[pg_composite(sql)]` (S56-12).
#[derive(PgComposite, Clone, Debug, PartialEq)]
#[pg_type(name = "naive_on_tz")]
pub struct NaiveOnTz {
    #[pg_composite(sql = "timestamptz")]
    pub on_tz: time::PrimitiveDateTime,
    #[pg_composite(sql = "timestamp")]
    pub plain: time::PrimitiveDateTime,
}

// covers: T-0343, R-1308
#[tokio::test]
async fn a_naive_time_written_in_any_zone_keeps_its_value_on_timestamptz() {
    let client = connect().await;
    schema(&client, "e56_naive_tz").await;
    run(
        &client,
        "CREATE TYPE naive_on_tz AS (on_tz timestamptz, plain timestamp);
         CREATE TABLE naive_tz (id int4 PRIMARY KEY, zone text, v naive_on_tz);",
    )
    .await;
    let values: Vec<NaiveOnTz> = stamps()
        .iter()
        .map(|s| NaiveOnTz {
            on_tz: stored_naive(s.pdt),
            plain: stored_naive(s.pdt),
        })
        .collect();
    let insert = format!(
        "INSERT INTO naive_tz VALUES (($1::int4), ($2::text), ($3::{}))",
        NaiveOnTz::CAST
    );
    // Written in sessions east and west of UTC, by half hours, and in UTC.
    let zones = ["Asia/Kolkata", "America/St_Johns", "UTC"];
    let mut id = 0i32;
    for zone in zones {
        run(&client, &format!("SET TimeZone = '{zone}'")).await;
        for v in &values {
            client
                .query_typed(
                    &insert,
                    &[
                        (&id, Type::INT4),
                        (&zone, Type::TEXT),
                        (v, NaiveOnTz::CARRIER),
                    ],
                )
                .await
                .unwrap();
            id += 1;
        }
    }
    // Read back in every zone, each row is the value written: the
    // `timestamptz` attribute holds the wall time as UTC (R-1207).
    let select = "SELECT zone, v::text FROM naive_tz ORDER BY id";
    for zone in zones {
        run(&client, &format!("SET TimeZone = '{zone}'")).await;
        let rows = client.query(select, &[]).await.unwrap();
        assert_eq!(rows.len(), values.len() * zones.len());
        for (i, row) in rows.iter().enumerate() {
            let written: &str = row.get(0);
            let text: &str = row.get(1);
            let back = NaiveOnTz::from_sql(&Type::TEXT, text.as_bytes()).unwrap();
            assert!(
                back == values[i % values.len()],
                "written in {written}, read in {zone}: {text}"
            );
        }
    }
    // Postgres holds the instant of that wall time in UTC.
    run(&client, "SET TimeZone = 'UTC'").await;
    let printed = client
        .query(
            "SELECT (v).on_tz::text, (v).plain::text FROM naive_tz WHERE id % $1 = 0",
            &[&i32::try_from(values.len()).unwrap()],
        )
        .await
        .unwrap();
    assert_eq!(printed.len(), zones.len());
    for row in printed {
        let cols: (&str, &str) = (row.get(0), row.get(1));
        assert_eq!(
            cols,
            (
                "2024-01-02 03:04:05.123456+00",
                "2024-01-02 03:04:05.123456"
            )
        );
    }
}

/// `t` to the microsecond, as Postgres stores it.
fn stored_naive(t: time::PrimitiveDateTime) -> time::PrimitiveDateTime {
    t.replace_nanosecond(t.nanosecond() / 1000 * 1000).unwrap()
}

#[cfg(feature = "chrono")]
mod chrono_composite {
    use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

    use super::*;

    /// chrono's time types inside a composite, under its feature (R-1308).
    #[derive(PgComposite, Clone, Debug, PartialEq)]
    #[pg_type(name = "cstamps")]
    pub struct CStamps {
        pub at: DateTime<Utc>,
        pub naive: NaiveDateTime,
        /// A naive time on a `timestamptz` attribute (S56-10).
        pub naive_tz: NaiveDateTime,
        pub day: NaiveDate,
        pub clock: NaiveTime,
        pub days: Vec<Option<NaiveDate>>,
    }

    // covers: T-0343, R-1308
    #[tokio::test]
    async fn chronos_times_round_trip_inside_a_composite() {
        let client = connect().await;
        schema(&client, "e56_cstamps").await;
        run(
            &client,
            "CREATE TYPE cstamps AS (at timestamptz, naive timestamp, naive_tz timestamptz,
                                     day date, clock time, days date[]);",
        )
        .await;
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let values: Vec<CStamps> = [
            (
                day(2024, 1, 2),
                NaiveTime::from_hms_micro_opt(3, 4, 5, 123_456).unwrap(),
            ),
            (
                day(-43, 3, 15),
                NaiveTime::from_hms_opt(23, 59, 59).unwrap(),
            ),
            (
                day(12345, 6, 7),
                NaiveTime::from_hms_micro_opt(0, 0, 0, 1).unwrap(),
            ),
        ]
        .into_iter()
        .map(|(d, t)| {
            let naive = d.and_time(t);
            CStamps {
                at: naive.and_utc(),
                naive,
                naive_tz: naive,
                day: d,
                clock: t,
                days: vec![Some(d), None],
            }
        })
        .collect();
        for zone in ["UTC", "Asia/Kolkata"] {
            run(&client, &format!("SET TimeZone = '{zone}'")).await;
            for v in &values {
                let row = client
                    .query_typed(
                        &format!("SELECT (($1::{}))::text", CStamps::CAST),
                        &[(v, CStamps::CARRIER)],
                    )
                    .await
                    .unwrap();
                let text: &str = row[0].get(0);
                let back = CStamps::from_sql(&Type::TEXT, text.as_bytes()).unwrap();
                assert!(back == *v, "{zone}: {text}");
            }
        }
    }
}

// ---- T-0148: enum binding survives type changes ----

/// Binds and decodes `St` values and lists on `client` through
/// `query_typed` and a prepared statement, inserting `id` with `value`.
async fn binds_and_decodes(client: &Client, id: i32, value: St) {
    let list = vec![St::New, value];
    let insert = format!(
        "INSERT INTO t VALUES (($1::int4), ($2::{}), ($3::{}))",
        St::CAST,
        <Vec<St> as SqlType>::CAST
    );
    client
        .query_typed(&insert, &[(&id, Type::INT4), p(&value), pl(&list)])
        .await
        .unwrap();
    let st = client
        .prepare_typed(&insert, &[Type::INT4, St::CARRIER, St::LIST_CARRIER])
        .await
        .unwrap();
    client
        .execute(&st, &[&(id + 1000), &value, &list])
        .await
        .unwrap();
    let select = format!(
        "SELECT s::{}, ss::{} FROM t WHERE s = ($1::{}) AND ($2::{}) && ss AND id IN (($3::int4), ($3::int4) + 1000)",
        St::READ_AS,
        <Vec<St> as SqlType>::READ_AS,
        St::CAST,
        <Vec<St> as SqlType>::CAST,
    );
    let rows = client
        .query_typed(&select, &[p(&value), pl(&vec![value]), (&id, Type::INT4)])
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert_eq!(row.get::<_, St>(0), value);
        assert_eq!(row.get::<_, Vec<St>>(1), list);
    }
    let st = client
        .prepare_typed(&select, &[St::CARRIER, St::LIST_CARRIER, Type::INT4])
        .await
        .unwrap();
    let rows = client
        .query(&st, &[&value, &vec![value], &id])
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<_, St>(0), value);
}

// covers: T-0148, R-0978, R-0188, R-1241
#[tokio::test]
async fn enum_binding_survives_add_value_and_a_type_swap() {
    let a = connect().await;
    schema(&a, "e56_swap").await;
    run(
        &a,
        "CREATE TYPE st AS ENUM ('new', 'paid');
         CREATE TABLE t (id int4, s st, ss st[]);",
    )
    .await;
    binds_and_decodes(&a, 1, St::Paid).await;
    // Statements prepared before ADD VALUE.
    let free = a
        .prepare_typed(
            &format!("SELECT (($1::{}))::text", St::CAST),
            &[St::CARRIER],
        )
        .await
        .unwrap();
    let insert = a
        .prepare_typed(
            &format!("INSERT INTO t (id, s) VALUES (7, ($1::{}))", St::CAST),
            &[St::CARRIER],
        )
        .await
        .unwrap();
    let select = a.prepare("SELECT s FROM t WHERE id = 7").await.unwrap();

    run(&a, "ALTER TYPE st ADD VALUE 'shipped'").await;
    // The open connection and a new one bind and decode the new label.
    binds_and_decodes(&a, 2, St::Shipped).await;
    let b = connect_in("e56_swap").await;
    binds_and_decodes(&b, 3, St::Shipped).await;
    // Those prepared before it run with the new label and give it back.
    let row = a.query_one(&free, &[&St::Shipped]).await.unwrap();
    assert_eq!(row.get::<_, &str>(0), "shipped");
    a.execute(&insert, &[&St::Shipped]).await.unwrap();
    let row = a.query_one(&select, &[]).await.unwrap();
    assert_eq!(row.get::<_, Raw>(0).0, "shipped");
    // No enum OID reached the server: every parameter is declared as text
    // (a statement is listed while it's kept).
    let kept = b
        .prepare_typed(
            &format!(
                "INSERT INTO t VALUES (($1::int4), ($2::{}), ($3::{}))",
                St::CAST,
                <Vec<St> as SqlType>::CAST
            ),
            &[Type::INT4, St::CARRIER, St::LIST_CARRIER],
        )
        .await
        .unwrap();
    let declared = b
        .query(
            "SELECT parameter_types::text FROM pg_prepared_statements \
             WHERE statement LIKE 'INSERT INTO t VALUES%'",
            &[],
        )
        .await
        .unwrap();
    assert!(!declared.is_empty());
    for row in declared {
        assert_eq!(row.get::<_, &str>(0), "{integer,text,text[]}");
    }
    drop(kept);

    // A swap by hand: renamed, made again with the labels reordered and one
    // more, the column moved over, the old type dropped.
    run(
        &a,
        "BEGIN;
         ALTER TYPE st RENAME TO st_old;
         CREATE TYPE st AS ENUM ('paid', 'new', 'shipped', 'refunded');
         ALTER TABLE t ALTER COLUMN s TYPE st USING s::text::st,
                       ALTER COLUMN ss TYPE st[] USING ss::text[]::st[];
         DROP TYPE st_old;
         COMMIT;",
    )
    .await;
    binds_and_decodes(&a, 4, St::Refunded).await;
    binds_and_decodes(&b, 5, St::Refunded).await;
    let c = connect_in("e56_swap").await;
    binds_and_decodes(&c, 6, St::Paid).await;

    // A domain and a composite, dropped and made again by hand.
    let make = "CREATE DOMAIN posint AS integer CHECK (VALUE > 0);
                CREATE TYPE address AS (street text, zip integer);
                CREATE TABLE d (p posint, ps posint[], a address, az address[]);";
    run(&a, make).await;
    async fn domain_round_trip(client: &Client, n: i32) {
        let pos = PosInt(n);
        let addr = Address {
            street: format!("s,{n}"),
            zip: Some(n),
        };
        let insert = format!(
            "INSERT INTO d VALUES (($1::{}), ($2::{}), ($3::{}), ($4::{}))",
            PosInt::CAST,
            <Vec<PosInt> as SqlType>::CAST,
            Address::CAST,
            <Vec<Address> as SqlType>::CAST
        );
        let poses = vec![pos];
        let addrs = vec![addr.clone()];
        client
            .query_typed(&insert, &[p(&pos), pl(&poses), p(&addr), pl(&addrs)])
            .await
            .unwrap();
        let st = client
            .prepare_typed(
                &insert,
                &[
                    PosInt::CARRIER,
                    PosInt::LIST_CARRIER,
                    Address::CARRIER,
                    Address::LIST_CARRIER,
                ],
            )
            .await
            .unwrap();
        client
            .execute(&st, &[&pos, &poses, &addr, &addrs])
            .await
            .unwrap();
        let select = format!(
            "SELECT p, ps::{}, a::{}, az::{} FROM d WHERE p = ($1::{}) AND a = ($2::{})",
            <Vec<PosInt> as SqlType>::READ_AS,
            Address::READ_AS,
            <Vec<Address> as SqlType>::READ_AS,
            PosInt::CAST,
            Address::CAST
        );
        let rows = client
            .query_typed(&select, &[p(&pos), p(&addr)])
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        let st = client
            .prepare_typed(&select, &[PosInt::CARRIER, Address::CARRIER])
            .await
            .unwrap();
        for row in client.query(&st, &[&pos, &addr]).await.unwrap() {
            assert_eq!(row.get::<_, PosInt>(0), pos);
            assert_eq!(row.get::<_, Vec<PosInt>>(1), poses);
            assert_eq!(row.get::<_, Address>(2), addr);
            assert_eq!(row.get::<_, Vec<Address>>(3), addrs);
        }
    }
    domain_round_trip(&a, 1).await;
    run(
        &a,
        &format!("DROP TABLE d; DROP DOMAIN posint; DROP TYPE address; {make}"),
    )
    .await;
    domain_round_trip(&a, 2).await;
    domain_round_trip(&b, 3).await;
    let fresh = connect_in("e56_swap").await;
    domain_round_trip(&fresh, 4).await;
}

// ---- T-0149: names and labels ----

#[morm::model(table = "orders", no_default)]
pub struct Orders {
    #[col(pk)]
    pub id: i32,
    pub state: OrderState,
    pub ship: Option<Ship>,
}

/// Each row through the model, or its error.
async fn orders(client: &Client) -> Vec<morm::Result<Orders>> {
    let sql = format!("SELECT {} FROM orders ORDER BY id", Orders::SELECT);
    client
        .query(&sql, &[])
        .await
        .unwrap()
        .iter()
        .map(Orders::from_row)
        .collect()
}

// covers: T-0149, R-0976, R-0977, R-0979, R-0980
#[tokio::test]
async fn names_labels_unknown_labels_and_was() {
    let client = connect().await;
    schema(&client, "e56_names").await;
    run(
        &client,
        "CREATE TYPE order_state AS ENUM ('new', 'awaiting_payment', 'paid', 'settled', 'refunded');
         CREATE TYPE ship_kind AS ENUM ('air', 'by-sea', 'rail');
         CREATE TABLE orders (id int4 PRIMARY KEY, state order_state NOT NULL, ship ship_kind);",
    )
    .await;
    // A bare derive binds to the snake_case name, labels snake_case; a
    // #[pg_type(name)] and a #[pg_enum(value)] override them.
    assert_eq!(OrderState::CAST, "\"order_state\"");
    assert_eq!(Ship::CAST, "\"ship_kind\"");
    let insert = format!(
        "INSERT INTO orders VALUES (($1::int4), ($2::{}), ($3::{}))",
        OrderState::CAST,
        Ship::CAST
    );
    for (id, state, ship) in [
        (1, OrderState::AwaitingPayment, Some(Ship::Sea)),
        (2, OrderState::Paid, Some(Ship::Air)),
        (3, OrderState::New, None),
    ] {
        client
            .query_typed(
                &insert,
                &[(&id, Type::INT4), p(&state), (&ship, Ship::CARRIER)],
            )
            .await
            .unwrap();
    }
    let raw = client
        .query(
            "SELECT state::text, ship::text FROM orders ORDER BY id",
            &[],
        )
        .await
        .unwrap();
    let labels: Vec<(String, Option<String>)> = raw.iter().map(|r| (r.get(0), r.get(1))).collect();
    assert_eq!(
        labels,
        [
            ("awaiting_payment".into(), Some("by-sea".into())),
            ("paid".into(), Some("air".into())),
            ("new".into(), None),
        ]
    );
    // R-0980: an old label decodes to the variant that names it in `was`.
    run(&client, "INSERT INTO orders VALUES (4, 'settled', 'rail')").await;
    // R-0979: a label the enum lacks fails that row and no other.
    run(&client, "INSERT INTO orders VALUES (5, 'refunded', 'air')").await;
    let got = orders(&client).await;
    assert_eq!(got.len(), 5);
    for row in &got[..3] {
        assert!(row.is_ok());
    }
    let settled = got[3].as_ref().unwrap();
    assert_eq!(settled.state, OrderState::Paid);
    // #[pg_enum(unknown)] decodes a label Ship lacks to its unknown variant.
    assert_eq!(settled.ship, Some(Ship::Other));
    assert!(matches!(
        &got[4],
        Err(Error::UnknownEnumValue { type_name: "order_state", label }) if label == "refunded"
    ));
    // Writing the unknown variant is a validation error, before Postgres
    // sees it, through morm's own statement path: Conn::run on a held
    // connection, called generically and as the handle's own method.
    let (_pool, held) = held_in("e56_names").await;
    let params = (Free(&6), Free(&OrderState::New), Free(&Ship::Other));
    let e = run_on(&held, &insert, &params).await.unwrap_err();
    assert!(matches!(e, Error::Validation(_)), "{e:?}");
    let e = held
        .run(
            Query {
                text: &insert,
                params: &params,
                cache: morm::Cache::None,
                uncounted: false,
            },
            Count,
        )
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Validation(_)), "{e:?}");
    // The connection is still usable.
    let written = (Free(&6), Free(&OrderState::New), Free(&Ship::Air));
    assert_eq!(run_on(&held, &insert, &written).await.unwrap(), 1);
    // A written `Paid` is its current label, never its `was`.
    let row = client
        .query_one("SELECT state::text FROM orders WHERE id = 2", &[])
        .await
        .unwrap();
    assert_eq!(row.get::<_, &str>(0), "paid");
}

// ---- T-0180 and T-0181: TextEnum ----

#[morm::model(table = "tickets", no_default)]
pub struct Tickets {
    #[col(pk)]
    pub id: i32,
    pub status: Status,
    pub statuses: Option<Vec<Option<Status>>>,
    #[col(sql = "varchar(20)")]
    pub mood: Mood,
}

#[morm::model(table = "tickets", no_default)]
pub struct StrictTickets {
    #[col(pk)]
    pub id: i32,
    pub status: Status,
    pub statuses: Option<Vec<Option<Status>>>,
    #[col(sql = "varchar(20)")]
    pub mood: Strict,
}

// covers: T-0180, R-0187, R-1055
#[tokio::test]
async fn a_text_enum_stores_its_rust_spelling_under_its_check() {
    let client = connect().await;
    schema(&client, "e56_text").await;
    // The CHECKs as the metadata writes them (morm's pg_types_tests.rs
    // checks them word for word), made by hand.
    run(
        &client,
        "CREATE TABLE tickets (
             id int4 PRIMARY KEY, status text NOT NULL, statuses text[], mood varchar(20) NOT NULL,
             CONSTRAINT \"__CHK_tickets_status_enum__\"
                 CHECK (\"status\" IN ('Pending', 'AwaitingPayment')),
             CONSTRAINT \"__CHK_tickets_statuses_enum__\"
                 CHECK (array_remove(\"statuses\"::text[], NULL) <@ ARRAY['Pending', 'AwaitingPayment']),
             CONSTRAINT \"__CHK_tickets_mood_enum__\" CHECK (\"mood\" IN ('Happy'))
         );",
    )
    .await;
    let insert = format!(
        "INSERT INTO tickets VALUES (($1::int4), ($2::{}), ($3::{}), ($4::varchar))",
        Status::CAST,
        <Vec<Option<Status>> as SqlType>::CAST
    );
    let statuses = Some(vec![
        Some(Status::AwaitingPayment),
        None,
        Some(Status::Pending),
    ]);
    client
        .query_typed(
            &insert,
            &[
                (&1, Type::INT4),
                p(&Status::AwaitingPayment),
                (&statuses, Type::TEXT_ARRAY),
                (&Mood::Happy, Type::VARCHAR),
            ],
        )
        .await
        .unwrap();
    // Stored as the Rust spelling, not snake_case.
    let row = client
        .query_one("SELECT status, statuses::text FROM tickets", &[])
        .await
        .unwrap();
    assert_eq!(row.get::<_, &str>(0), "AwaitingPayment");
    assert_eq!(row.get::<_, &str>(1), "{AwaitingPayment,NULL,Pending}");
    let got = client
        .query(&format!("SELECT {} FROM tickets", Tickets::SELECT), &[])
        .await
        .unwrap();
    let t = Tickets::from_row(&got[0]).unwrap();
    assert_eq!(t.status, Status::AwaitingPayment);
    assert_eq!(t.statuses, statuses);
    assert_eq!(t.mood, Mood::Happy);
    // The CHECK refuses snake_case and anything else, scalar and in a list.
    for sql in [
        "INSERT INTO tickets VALUES (2, 'awaiting_payment', NULL, 'Happy')",
        "INSERT INTO tickets VALUES (2, 'Pending', '{Pending,pending}', 'Happy')",
        "INSERT INTO tickets VALUES (2, 'Pending', NULL, 'Sad')",
    ] {
        let e = client.batch_execute(sql).await.unwrap_err();
        assert_eq!(
            e.code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION),
            "{sql}"
        );
    }
}

// covers: T-0181, R-1056
#[tokio::test]
async fn a_text_enum_fallback_decodes_what_the_binary_doesnt_know() {
    let client = connect().await;
    schema(&client, "e56_fallback").await;
    run(
        &client,
        "CREATE TABLE tickets (id int4 PRIMARY KEY, status text NOT NULL, statuses text[],
                               mood varchar(20) NOT NULL);
         INSERT INTO tickets VALUES (1, 'Pending', NULL, 'Happy'), (2, 'Pending', NULL, 'Sad');",
    )
    .await;
    let rows = client
        .query(
            &format!("SELECT {} FROM tickets ORDER BY id", Tickets::SELECT),
            &[],
        )
        .await
        .unwrap();
    // A known value decodes to its own variant, an unknown one to the
    // fallback.
    assert_eq!(Tickets::from_row(&rows[0]).unwrap().mood, Mood::Happy);
    assert_eq!(Tickets::from_row(&rows[1]).unwrap().mood, Mood::Other);
    // Without the attribute, the same value is UnknownEnumValue with the
    // Rust type's name, for that row only.
    assert!(StrictTickets::from_row(&rows[0]).is_ok());
    assert!(matches!(
        StrictTickets::from_row(&rows[1]),
        Err(Error::UnknownEnumValue { type_name: "Strict", label }) if label == "Sad"
    ));
    // Writing the fallback is a validation error, through morm's own
    // statement path, generically and as the handle's own method.
    let (_pool, held) = held_in("e56_fallback").await;
    let insert = "INSERT INTO tickets (id, status, mood) VALUES (3, 'Pending', ($1::varchar))";
    let e = run_on(&held, insert, &(Free(&Mood::Other),))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Validation(_)), "{e:?}");
    let e = held
        .run(
            Query {
                text: "SELECT ($1::text)",
                params: &(Free(&Mood::Other),),
                cache: morm::Cache::None,
                uncounted: false,
            },
            Count,
        )
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Validation(_)), "{e:?}");
    assert_eq!(
        run_on(&held, insert, &(Free(&Mood::Happy),)).await.unwrap(),
        1
    );
}

// ---- T-0335: each derive registers its type ----

#[morm::model(table = "keyed56", no_default)]
pub struct Keyed {
    #[col(pk)]
    pub id: Email,
    pub status: Status,
    pub o_status: Option<Status>,
    pub state: OrderState,
    pub o_state: Option<OrderState>,
    pub pos: PosInt,
    pub o_pos: Option<PosInt>,
    pub addr: Address,
    pub o_addr: Option<Address>,
}

impl morm::Hooks for Keyed {
    const OVERRIDES: morm::Overrides<Self> = morm::__private::overrides(&[]);
}

/// `Changes::set` takes each form on a field and an `Option` field of it.
macro_rules! sets {
    ($changes:ident, $($field:ident, $opt:ident = $v:expr);* $(;)?) => {$({
        let v = $v;
        $changes.set(Keyed::F.$field, v.clone());
        $changes.set(Keyed::F.$field, &v);
        assert!(matches!($changes.get(Keyed::F.$field), Some(Change::Value(got)) if *got == v));
        $changes.set(Keyed::F.$opt, None);
        $changes.set(Keyed::F.$opt, Some(v.clone()));
        $changes.set(Keyed::F.$opt, v.clone());
        $changes.set(Keyed::F.$opt, &v);
        $changes.set(Keyed::F.$opt, &Some(v.clone()));
        assert!(matches!($changes.get(Keyed::F.$opt), Some(Change::Value(Some(got))) if *got == v));
    })*};
}

/// A `PgDomain` key by value and by reference: type checked, not run.
fn keys_on<C: Conn>(conn: &C) {
    let id = Email("a@b".into());
    let _ = conn.update::<Keyed>(id.clone());
    let _ = conn.update::<Keyed>(&id);
    let _ = conn.delete::<Keyed>(id.clone());
    let _ = conn.delete::<Keyed>(&id);
    let _ = conn.delete_ids::<Keyed>(std::slice::from_ref(&id));
    let _ = conn.delete_ids::<Keyed>(&[&id]);
}

// covers: T-0335
#[test]
fn each_derive_registers_its_type() {
    let mut changes = Changes::<Keyed>::new();
    sets!(changes,
        status, o_status = Status::AwaitingPayment;
        state, o_state = OrderState::Paid;
        pos, o_pos = PosInt(3);
        addr, o_addr = Address { street: "s".into(), zip: None };
    );
    let id = Email("x@y".into());
    changes.set(Keyed::F.id, id.clone());
    changes.set(Keyed::F.id, &id);
    assert_eq!(changes.len(), 9);
    let _ = keys_on::<morm::Db>;
    let _ = keys_on::<morm::Tx>;
}
