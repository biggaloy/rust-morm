//! Step 03's end-to-end check: every frozen trait implemented by hand, in a
//! crate downstream of `morm`, as `#[model]`, `groups!`, `sql!` and the type
//! steps will generate them. Three models: `Order`, keyed by one column;
//! `Line`, keyed by two; and `Event`, with no primary key.
//!
//! `tests/contracts.rs` runs them against Postgres, and the `ui` cases use them
//! to pin what must not compile.

use std::borrow::Cow;
use std::error::Error as StdError;
use std::marker::PhantomData;
use std::pin::pin;
use std::sync::Mutex;

use bytes::BytesMut;
use futures_util::StreamExt;
use morm::convert::{Field, Free, OwnedArg};
use morm::{
    Bits, Cache, Change, Changes, Column, Committed, Conn, Decoders, Error, FieldError, Fits,
    GlobalGroup, GlobalGroups, GroupMask, HasPk, Hook, Hooks, Key, MaskBits, Model, Overrides,
    Param, Params, PkValue, Query, Result, RowSink, Sql, SqlSite, SqlType, Target, Tx, UniqueKey,
    ValidationErrors, cap,
};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};
use tokio_postgres::{Client, Row};

type BoxError = Box<dyn StdError + Sync + Send>;

fn pg(e: tokio_postgres::Error) -> Error {
    Error::Postgres(Box::new(e))
}

// ---- Column types: SqlType, PkValue, Fits and FitsList by hand ----

/// An `int8` key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id(pub i64);

impl ToSql for Id {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.0.to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        <i64 as ToSql>::accepts(ty)
    }

    to_sql_checked!();
}

impl<'a> FromSql<'a> for Id {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> std::result::Result<Self, BoxError> {
        i64::from_sql(ty, raw).map(Id)
    }

    fn accepts(ty: &Type) -> bool {
        <i64 as FromSql>::accepts(ty)
    }
}

impl SqlType for Id {
    const CAST: &'static str = "int8";
    const CAST_LIST: &'static str = "int8[]";
    const CARRIER: Type = Type::INT8;
    const LIST_CARRIER: Type = Type::INT8_ARRAY;
    const CARRIES: &'static [&'static str] = &["int8", "numeric"];
    const CARRIES_LIST: &'static [&'static str] = &["int8[]", "numeric[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl PkValue for Id {}

impl Fits<Id> for Id {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.0.to_sql_checked(carrier, out)
    }
}

// A narrower integer fits a wider column, encoded as the column's carrier (DG1).
impl Fits<Id> for i32 {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        i64::from(*self).to_sql_checked(carrier, out)
    }
}

// A key newtype says what converts into it, so a write by key takes an i32
// too (IntoKey, owner decision "Step 03's S3-2"). A morm::List fits, element
// by element, but converts into nothing, so a write by key refuses it.
impl From<i32> for Id {
    fn from(v: i32) -> Self {
        Id(v.into())
    }
}

// A hand-written SqlType registers its type, so an Id, or a reference to one,
// is a key in a write by key and a `.set` value (owner decision, "Step 03's
// question 16"); a derived type gets this line from its derive.
morm::field_value!(Id);

// A list of i32 fits an Id column element by element through morm's own
// FitsList, from `Fits<Id> for i32` (step 13).

/// A `text` code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code(pub String);

impl ToSql for Code {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.0.to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        <String as ToSql>::accepts(ty)
    }

    to_sql_checked!();
}

impl<'a> FromSql<'a> for Code {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> std::result::Result<Self, BoxError> {
        String::from_sql(ty, raw).map(Code)
    }

    fn accepts(ty: &Type) -> bool {
        <String as FromSql>::accepts(ty)
    }
}

impl SqlType for Code {
    const CAST: &'static str = "text";
    const CAST_LIST: &'static str = "text[]";
    const CARRIER: Type = Type::TEXT;
    const LIST_CARRIER: Type = Type::TEXT_ARRAY;
    const CARRIES: &'static [&'static str] = &["text", "varchar", "bpchar"];
    const CARRIES_LIST: &'static [&'static str] = &["text[]", "varchar[]", "bpchar[]"];
    const TEXT_FORM: bool = true;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl PkValue for Code {}

impl Fits<Code> for Code {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.0.to_sql_checked(carrier, out)
    }
}

// Unsized: a field-bound value is a borrow, so `str` fits without a copy.
impl Fits<Code> for str {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        <&str as ToSql>::to_sql_checked(&self, carrier, out)
    }
}

// What converts into a code, for Changes::set and `.set`.
impl From<&str> for Code {
    fn from(v: &str) -> Self {
        Code(v.into())
    }
}

morm::field_value!(Code);

// A list of codes, bound with [] through a Code field: morm's own FitsList,
// from `Fits<Code> for Code` (step 13).

// A plain value fits an Option field too (K); morm's own impl lets an Option
// value fit an Option field, and nothing lets it fit a plain one.
impl Fits<Option<Code>> for Code {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.0.to_sql_checked(carrier, out)
    }
}

/// An enum with no fixed OID, as proof 13 and EA shape it: bound as its label
/// in a `text` carrier, cast to its name, and read back as `::text`. Default
/// and Serialize let it be a model's field (step 28's manifest test).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    New,
    Paid,
}

impl State {
    fn label(self) -> &'static str {
        match self {
            State::New => "new",
            State::Paid => "paid",
        }
    }
}

impl serde::Serialize for State {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.label())
    }
}

impl ToSql for State {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.label().to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TEXT
    }

    to_sql_checked!();
}

impl<'a> FromSql<'a> for State {
    fn from_sql(_: &Type, raw: &'a [u8]) -> std::result::Result<Self, BoxError> {
        match raw {
            b"new" => Ok(State::New),
            b"paid" => Ok(State::Paid),
            other => Err(Box::new(Error::UnknownEnumValue {
                type_name: "order_state",
                label: String::from_utf8_lossy(other).into_owned(),
            })),
        }
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TEXT
    }
}

impl SqlType for State {
    const CAST: &'static str = "\"order_state\"";
    const CAST_LIST: &'static str = "\"order_state\"[]";
    const CARRIER: Type = Type::TEXT;
    const LIST_CARRIER: Type = Type::TEXT_ARRAY;
    const CARRIES: &'static [&'static str] = &["\"order_state\""];
    const CARRIES_LIST: &'static [&'static str] = &["\"order_state\"[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "text";
    const READ_AS_LIST: &'static str = "text[]";
    const LABELS: &'static [&'static str] = &["new", "paid"];
}

impl Fits<State> for State {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.to_sql_checked(carrier, out)
    }
}

morm::field_value!(State);

/// A parameter that isn't an `SqlType`: `Param` by hand. Shouts its text.
#[derive(Debug)]
pub struct Shout(pub &'static str);

impl ToSql for Shout {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.0.to_uppercase().to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        <String as ToSql>::accepts(ty)
    }

    to_sql_checked!();
}

impl Param for Shout {
    fn cast(&self) -> &'static str {
        "text"
    }

    fn carrier(&self) -> Type {
        Type::TEXT
    }

    fn is_null(&self) -> bool {
        false
    }

    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.to_sql_checked(carrier, out)
    }
}

// ---- Groups: MaskBits and GlobalGroups by hand, as `groups!` emits them ----

/// The app's global mask: its own newtype over `Bits<1>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppMask(pub Bits<1>);

impl MaskBits for AppMask {
    const EMPTY: Self = AppMask(Bits::EMPTY);

    fn set(&mut self, bit: u16) {
        self.0.set(bit);
    }

    fn has(&self, bit: u16) -> bool {
        self.0.has(bit)
    }
}

// What groups! emits so the app's mask is a db.groups(..) argument.
impl GroupMask for AppMask {}

/// The app's global groups, a struct and a constant of the same name.
#[allow(non_snake_case, reason = "groups! emits G as a type and a constant")]
pub struct G {
    pub sudo: GlobalGroup<AppMask>,
    pub admin: GlobalGroup<AppMask>,
}

#[allow(
    non_upper_case_globals,
    reason = "groups! emits G as a type and a constant"
)]
pub const G: G = G {
    sudo: GlobalGroup::new(0),
    admin: GlobalGroup::new(1),
};

impl GlobalGroups for G {
    type Mask = AppMask;
}

// ---- Models ----

/// One column's marker types, as `#[model]` generates them.
pub mod marker {
    pub struct OrderId;
    pub struct OrderCode;
    pub struct OrderNote;
    pub struct LineOrder;
    pub struct LineNo;
    pub struct LineCode;
    pub struct LineCodeKey;
    pub struct EventOrder;
    pub struct EventCode;
}

impl cap::By for marker::OrderId {}
impl cap::By for marker::OrderCode {}
impl cap::Set for marker::OrderCode {}
impl cap::By for marker::OrderNote {}
impl cap::Set for marker::OrderNote {}
impl cap::SetExpr for marker::OrderNote {}
impl cap::By for marker::LineOrder {}
impl cap::By for marker::LineNo {}
impl cap::By for marker::LineCode {}
impl cap::Set for marker::LineCode {}

/// A model keyed by one column, with hooks and a unique column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub id: Id,
    pub code: Code,
    pub note: Option<Code>,
}

/// `Order::F`.
pub struct OrderColumns {
    pub id: Column<Order, Id, marker::OrderId>,
    pub code: Column<Order, Code, marker::OrderCode>,
    pub note: Column<Order, Option<Code>, marker::OrderNote>,
}

impl Order {
    pub const F: OrderColumns = OrderColumns {
        id: Column::new("id", "int8", "int8[]", &Type::INT8, &Type::INT8_ARRAY),
        code: Column::new("code", "text", "text[]", &Type::TEXT, &Type::TEXT_ARRAY),
        note: Column::new("note", "text", "text[]", &Type::TEXT, &Type::TEXT_ARRAY),
    };
}

impl UniqueKey<Order> for Column<Order, Code, marker::OrderCode> {
    const CONFLICT: &'static str = "(\"code\")";
}

impl Model for Order {
    type Pk = Id;
    type Global = <G as GlobalGroups>::Mask;
    type Scoped = Bits<1>;
    const TABLE: &'static str = "\"order\"";
    const SELECT: &'static str = "\"id\", \"code\", \"note\"";

    fn from_row(row: &Row) -> Result<Self> {
        Ok(Order {
            id: row.try_get(0).map_err(pg)?,
            code: row.try_get(1).map_err(pg)?,
            note: row.try_get(2).map_err(pg)?,
        })
    }

    fn from_row_named(row: &Row) -> Result<Self> {
        Ok(Order {
            id: row.try_get("id").map_err(pg)?,
            code: row.try_get("code").map_err(pg)?,
            note: row.try_get("note").map_err(pg)?,
        })
    }

    fn from_row_as(row: &Row, decoders: &Decoders<Self>) -> Result<Self> {
        // `id` may have become int4: read it as what the statement found.
        let id = decoders.slot(0);
        let id = if id.ty == Type::INT4 {
            Id(i64::from(row.try_get::<_, i32>(id.column).map_err(pg)?))
        } else {
            row.try_get(id.column).map_err(pg)?
        };
        Ok(Order {
            id,
            code: row.try_get(decoders.slot(1).column).map_err(pg)?,
            note: row.try_get(decoders.slot(2).column).map_err(pg)?,
        })
    }
}

// Step 15: what `get` runs, written by hand as `#[model]` writes it.
impl HasPk for Order {
    const __GET: &'static str =
        "SELECT \"id\", \"code\", \"note\" FROM \"order\" WHERE \"id\" = ($1::int8)";
    const __KEY: &'static [&'static Type] = &[&Type::INT8];
}

/// What `Order`'s hooks did, in order.
pub static ORDER_LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn log(entry: String) {
    ORDER_LOG.lock().unwrap().push(entry);
}

impl morm::__private::Rules for Order {}

impl Hooks for Order {
    const OVERRIDES: Overrides<Self> = morm::__private::overrides(&[
        Hook::Validate,
        Hook::PreInsert,
        Hook::PostUpdate,
        Hook::AfterCommit,
    ]);

    fn validate(&self) -> Result<()> {
        if self.code.0.is_empty() {
            let mut errors = ValidationErrors::new();
            errors.push(FieldError::new(
                Some("code"),
                "required",
                "a code is required",
            ));
            return Err(errors.into());
        }
        Ok(())
    }

    // A hook queries through whichever connection it's given.
    async fn pre_insert(rows: &mut [Self], db: &impl Conn) -> Result<()> {
        let taken: u64 = count(db, &select_count("\"order\"")).await?;
        for row in rows.iter_mut() {
            row.code.0 = row.code.0.trim().to_owned();
        }
        log(format!("pre_insert {} rows, {taken} taken", rows.len()));
        Ok(())
    }

    async fn post_update(
        changes: &Changes<Self>,
        target: &Target<Self>,
        affected: u64,
        _db: &impl Conn,
    ) -> Result<()> {
        let note = match changes.get(Order::F.note) {
            Some(Change::Value(v)) => format!("{v:?}"),
            Some(Change::Expr) => "expression".to_owned(),
            None => "unchanged".to_owned(),
        };
        log(format!("post_update {target:?} {affected} note {note}"));
        Ok(())
    }

    async fn after_commit(event: Committed<Self>) -> Result<()> {
        match event {
            Committed::Inserted(rows) => log(format!("committed {} inserted", rows.len())),
            Committed::Updated { changes, .. } => log(format!("committed update {changes:?}")),
            _ => log("committed other".to_owned()),
        }
        Ok(())
    }
}

/// A model keyed by two columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub order: Id,
    pub line: Id,
    pub code: Code,
}

/// `Line::F`.
pub struct LineColumns {
    pub order: Column<Line, Id, marker::LineOrder>,
    pub line: Column<Line, Id, marker::LineNo>,
    pub code: Column<Line, Code, marker::LineCode>,
}

/// `Line::UK`: its keys that aren't one column.
pub struct LineKeys {
    pub code_on_open_lines: Key<Line, marker::LineCodeKey>,
}

impl Line {
    pub const F: LineColumns = LineColumns {
        order: Column::new("order", "int8", "int8[]", &Type::INT8, &Type::INT8_ARRAY),
        line: Column::new("line", "int8", "int8[]", &Type::INT8, &Type::INT8_ARRAY),
        code: Column::new("code", "text", "text[]", &Type::TEXT, &Type::TEXT_ARRAY),
    };
    pub const UK: LineKeys = LineKeys {
        code_on_open_lines: Key::new(),
    };
}

impl UniqueKey<Line> for Key<Line, marker::LineCodeKey> {
    const CONFLICT: &'static str = "(\"code\") WHERE \"line\" > 0";
}

impl Model for Line {
    type Pk = (Id, Id);
    type Global = ();
    type Scoped = ();
    const TABLE: &'static str = "\"line\"";
    const SELECT: &'static str = "\"order\", \"line\", \"code\"";

    fn from_row(row: &Row) -> Result<Self> {
        Ok(Line {
            order: row.try_get(0).map_err(pg)?,
            line: row.try_get(1).map_err(pg)?,
            code: row.try_get(2).map_err(pg)?,
        })
    }

    fn from_row_named(row: &Row) -> Result<Self> {
        Ok(Line {
            order: row.try_get("order").map_err(pg)?,
            line: row.try_get("line").map_err(pg)?,
            code: row.try_get("code").map_err(pg)?,
        })
    }

    fn from_row_as(row: &Row, decoders: &Decoders<Self>) -> Result<Self> {
        Ok(Line {
            order: row.try_get(decoders.slot(0).column).map_err(pg)?,
            line: row.try_get(decoders.slot(1).column).map_err(pg)?,
            code: row.try_get(decoders.slot(2).column).map_err(pg)?,
        })
    }
}

impl HasPk for Line {
    const __GET: &'static str = "SELECT \"order\", \"line\", \"code\" FROM \"line\" WHERE \"order\" = \
                                 ($1::int8) AND \"line\" = ($2::int8)";
    const __KEY: &'static [&'static Type] = &[&Type::INT8, &Type::INT8];
}

impl morm::__private::Rules for Line {}

impl Hooks for Line {
    const OVERRIDES: Overrides<Self> = morm::__private::overrides(&[]);
}

/// A model with no primary key: `Pk = ()` and no `HasPk`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub order: Id,
    pub code: Code,
}

/// `Event::F`.
pub struct EventColumns {
    pub order: Column<Event, Id, marker::EventOrder>,
    pub code: Column<Event, Code, marker::EventCode>,
}

impl Event {
    pub const F: EventColumns = EventColumns {
        order: Column::new("order", "int8", "int8[]", &Type::INT8, &Type::INT8_ARRAY),
        code: Column::new("code", "text", "text[]", &Type::TEXT, &Type::TEXT_ARRAY),
    };
}

impl Model for Event {
    type Pk = ();
    type Global = ();
    type Scoped = ();
    const TABLE: &'static str = "\"event\"";
    const SELECT: &'static str = "\"order\", \"code\"";

    fn from_row(row: &Row) -> Result<Self> {
        Ok(Event {
            order: row.try_get(0).map_err(pg)?,
            code: row.try_get(1).map_err(pg)?,
        })
    }

    fn from_row_named(row: &Row) -> Result<Self> {
        Ok(Event {
            order: row.try_get("order").map_err(pg)?,
            code: row.try_get("code").map_err(pg)?,
        })
    }

    fn from_row_as(row: &Row, decoders: &Decoders<Self>) -> Result<Self> {
        Ok(Event {
            order: row.try_get(decoders.slot(0).column).map_err(pg)?,
            code: row.try_get(decoders.slot(1).column).map_err(pg)?,
        })
    }
}

impl morm::__private::Rules for Event {}

impl Hooks for Event {
    const OVERRIDES: Overrides<Self> = morm::__private::overrides(&[]);
}

// ---- A connection: Conn and RowSink by hand ----

/// A connection that runs every statement unnamed through `query_typed_raw`.
pub struct PgConn {
    pub client: Client,
}

impl Conn for PgConn {
    fn tx(&self) -> Option<&Tx> {
        None
    }

    async fn run<P, S>(&self, query: Query<'_, P>, mut sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        let rows = self
            .client
            .query_typed_raw(query.text, query.params.bind())
            .await
            .map_err(pg)?;
        let mut rows = pin!(rows);
        let mut seen = 0;
        while let Some(row) = rows.next().await {
            sink.row(row.map_err(pg)?)?;
            seen += 1;
        }
        sink.finish(rows.rows_affected().unwrap_or(seen))
    }
}

/// Collects rows read by position.
pub struct Collect<M>(pub Vec<M>);

impl<M: Model> RowSink for Collect<M> {
    type Output = Vec<M>;

    fn row(&mut self, row: Row) -> Result<()> {
        self.0.push(M::from_row(&row)?);
        Ok(())
    }

    fn finish(self, _rows: u64) -> Result<Vec<M>> {
        Ok(self.0)
    }
}

/// Collects rows read by name.
pub struct CollectNamed<M>(pub Vec<M>);

impl<M: Model> RowSink for CollectNamed<M> {
    type Output = Vec<M>;

    fn row(&mut self, row: Row) -> Result<()> {
        self.0.push(M::from_row_named(&row)?);
        Ok(())
    }

    fn finish(self, _rows: u64) -> Result<Vec<M>> {
        Ok(self.0)
    }
}

/// Collects rows through decoders chosen from the first row's column types,
/// as the statement cache chooses them when it prepares a statement.
pub struct CollectAs<M: Model> {
    pub decoders: Option<Decoders<M>>,
    pub rows: Vec<M>,
}

impl<M: Model> RowSink for CollectAs<M> {
    type Output = (Vec<M>, Option<Decoders<M>>);

    fn row(&mut self, row: Row) -> Result<()> {
        let decoders = self.decoders.get_or_insert_with(|| {
            let slots = row
                .columns()
                .iter()
                .enumerate()
                .map(|(column, c)| morm::DecodeSlot {
                    column,
                    ty: c.type_().clone(),
                })
                .collect();
            Decoders::from_slots(slots)
        });
        self.rows.push(M::from_row_as(&row, decoders)?);
        Ok(())
    }

    fn finish(self, _rows: u64) -> Result<Self::Output> {
        Ok((self.rows, self.decoders))
    }
}

/// Counts affected rows, or reads one `int8` when the statement returns one.
pub struct Count(pub Option<i64>);

impl RowSink for Count {
    type Output = u64;

    fn row(&mut self, row: Row) -> Result<()> {
        self.0 = Some(row.try_get(0).map_err(pg)?);
        Ok(())
    }

    fn finish(self, rows: u64) -> Result<u64> {
        Ok(self.0.map_or(rows, |n| n as u64))
    }
}

/// Runs `q` on `conn`, as an entry point built on `Conn::run` does.
pub async fn run<P: Params, S: RowSink>(
    conn: &impl Conn,
    q: &Sql<'_, P>,
    sink: S,
) -> Result<S::Output> {
    let query = Query {
        text: q.text(),
        params: q.params(),
        cache: Cache::None,
        uncounted: false,
    };
    conn.run(query, sink).await
}

/// Runs `q` and returns its count.
pub async fn count<P: Params>(conn: &impl Conn, q: &Sql<'_, P>) -> Result<u64> {
    run(conn, q, Count(None)).await
}

/// Where the queries below are written, as `sql!` records it.
pub static SITE: SqlSite = SqlSite {
    file: file!(),
    line: line!(),
    column: column!(),
};

/// `select count(*) from <table>`, with no values.
pub fn select_count(table: &str) -> Sql<'static, ()> {
    Sql {
        text: Cow::Owned(format!("select count(*) from {table}")),
        site: None,
        params: (),
        borrows: PhantomData,
    }
}

/// Inserts an order, each value bound through its field, as `sql!` writes it:
/// `id` from an `i32` widened to the `int8` column, `code` from a `str`.
pub fn insert_order<'a>(
    id: &'a i32,
    code: &'a str,
    note: &'a Option<Code>,
) -> Sql<'a, impl Params + 'a> {
    Sql {
        text: Cow::Borrowed(
            "insert into \"order\" (\"id\", \"code\", \"note\") \
             values (($1::int8), ($2::text), ($3::text))",
        ),
        site: Some(&SITE),
        params: (
            Field::<Id, i32>::new(id, Order::F.id.carrier()),
            Field::<Code, str>::new(code, Order::F.code.carrier()),
            Field::<Option<Code>, Option<Code>>::new(note, Order::F.note.carrier()),
        ),
        borrows: PhantomData,
    }
}

/// `Params` by hand: one `int8`.
pub struct OneId<'a>(pub &'a Id);

impl Params for OneId<'_> {
    fn bind(&self) -> impl ExactSizeIterator<Item = (&(dyn ToSql + Sync), Type)> + Send {
        std::iter::once((self.0 as &(dyn ToSql + Sync), Type::INT8))
    }
}

/// The orders with this id, bound by the hand-written `Params`.
pub fn order_by_id(id: &Id) -> Sql<'_, OneId<'_>> {
    Sql {
        text: Cow::Borrowed(
            "select \"id\", \"code\", \"note\" from \"order\" where \"id\" = ($1::int8)",
        ),
        site: Some(&SITE),
        params: OneId(id),
        borrows: PhantomData,
    }
}

/// Runs a model's `validate` and `pre_insert` where it overrides them, as the
/// generic insert path does.
pub async fn before_insert<M: Hooks>(conn: &impl Conn, rows: &mut [M]) -> Result<()> {
    if M::OVERRIDES.has(Hook::Validate) {
        for row in rows.iter() {
            row.validate()?;
        }
    }
    if M::OVERRIDES.has(Hook::PreInsert) {
        M::pre_insert(rows, conn).await?;
    }
    Ok(())
}

/// `Condition` rendered and bound, as the reads step will: each clause
/// `"col" = ($n::cast)` or `"col" = ANY(($n::cast))`, joined by `AND`.
pub struct Bound<'a>(pub &'a dyn OwnedArg);

impl std::fmt::Debug for Bound<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Bound(..)")
    }
}

impl ToSql for Bound<'_> {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, BoxError> {
        self.0.encode(ty, out)
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    fn to_sql_checked(
        &self,
        ty: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, BoxError> {
        self.0.encode(ty, out)
    }
}

/// Every `M` a condition matches, through `client` directly.
pub async fn select_where<M: Model>(
    client: &Client,
    condition: &morm::Condition<M>,
) -> Result<Vec<M>> {
    let mut text = format!("select {} from {}", M::SELECT, M::TABLE);
    let mut bound = Vec::new();
    for (i, (column, cast, carrier, any, value)) in condition.clauses().enumerate() {
        text.push_str(if i == 0 { " where " } else { " and " });
        let n = i + 1;
        if any {
            text.push_str(&format!("\"{column}\" = ANY(((${n})::{cast}))"));
        } else {
            text.push_str(&format!("\"{column}\" = ((${n})::{cast})"));
        }
        bound.push((Bound(value), carrier.clone()));
    }
    let rows = client
        .query_typed(
            &text,
            &bound
                .iter()
                .map(|(b, t)| (b as &(dyn ToSql + Sync), t.clone()))
                .collect::<Vec<_>>(),
        )
        .await
        .map_err(pg)?;
    rows.iter().map(M::from_row).collect()
}

/// The conflict target of key `K` of `M`.
pub fn conflict<M, K: UniqueKey<M>>(_key: K) -> &'static str {
    K::CONFLICT
}

/// Free values: each its own type's cast and carrier.
pub fn free_values<'a>(id: &'a Id, shout: &'a Shout) -> Sql<'a, impl Params + 'a> {
    Sql {
        text: Cow::Borrowed("select (($1::int8))::text || ':' || ($2::text)"),
        site: None,
        params: (Free(id), Free(shout as &dyn Param)),
        borrows: PhantomData,
    }
}

/// A free value's cast and carrier, through `&dyn Param`.
pub fn cast_and_carrier(p: &dyn Param) -> (&'static str, Type, bool) {
    (p.cast(), p.carrier(), p.is_null())
}
