//! Step 04's end-to-end check, in morm's own tests so the schema metadata is
//! compiled in (`__model_meta!` keeps it under `cfg(test)` as under
//! `cfg(morm_mgr)`): a model using every option step 04 assigns expands to the
//! expected SQL, metadata, `Default`, `new`, `Debug` and `Serialize`.
//!
//! The field types' `SqlType` impls come from the type steps: step 05 adds
//! them for the types it infers, and when it does it deletes the test-only
//! block below, the `test_sql_type!` lines for `i64`, `i32`, `f64`, `bool`
//! and `String` and `PkValue` for `i64` (owner decision S4-4 (a)). Until then
//! these tests give the few they use one here. The stand-in types further
//! down (`Mood`, `Cents`, `Stamp`) are test types of their own and stay.

use std::mem::size_of;

use tokio_postgres::types::Type;

use crate::{Column, HasPk, Model, SqlType, model};

macro_rules! test_sql_type {
    ($ty:ty, $cast:literal, $carrier:ident, $list:ident, $read_as:literal) => {
        impl SqlType for $ty {
            const CAST: &'static str = $cast;
            const CAST_LIST: &'static str = concat!($cast, "[]");
            const CARRIER: Type = Type::$carrier;
            const LIST_CARRIER: Type = Type::$list;
            const CARRIES: &'static [&'static str] = &[$cast];
            const CARRIES_LIST: &'static [&'static str] = &[concat!($cast, "[]")];
            const TEXT_FORM: bool = false;
            const READ_AS: &'static str = $read_as;
            const READ_AS_LIST: &'static str = "";
        }
    };
}

// The test-only block: step 05 deletes these six lines when it adds the real
// impls (S4-4).
test_sql_type!(i64, "int8", INT8, INT8_ARRAY, "");
test_sql_type!(i32, "int4", INT4, INT4_ARRAY, "");
test_sql_type!(f64, "float8", FLOAT8, FLOAT8_ARRAY, "");
test_sql_type!(bool, "bool", BOOL, BOOL_ARRAY, "");
test_sql_type!(String, "text", TEXT, TEXT_ARRAY, "");
impl crate::PkValue for i64 {}
// The end of the test-only block.

/// A type read back as text, as an enum is (EA).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood;
test_sql_type!(Mood, "mood", TEXT, TEXT_ARRAY, "text");

impl serde::Serialize for Mood {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_unit()
    }
}

impl<'a> tokio_postgres::types::FromSql<'a> for Mood {
    fn from_sql(_: &Type, _: &'a [u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Mood)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TEXT
    }
}

/// R-0119's model, with every option step 04 assigns and none it doesn't.
// covers: R-0119, R-0145, R-0149, R-0150, R-0160, R-0161, R-0163, R-0166
// covers: R-0168, R-0170, R-0173, R-0179, R-0180, R-0181, R-0183, R-0185
#[model(table = "products", ordering = "name, -price", was = "items")]
pub struct Product {
    #[col(pk, identity)]
    pub id: i64,

    #[col(sql = "varchar(64)")]
    pub sku: String,

    /// The product's name.
    #[col(sql = "varchar(255)", was = "title")]
    pub name: String,

    #[col(sql = "numeric(12,2)", default = "0")]
    pub price: f64,

    #[col(default = "0", help = "units in stock")]
    pub stock: i32,

    #[col(default = "true")]
    pub active: bool,

    #[col(default = "'new'")]
    pub label: String,

    pub note: Option<String>,

    #[col(not_null, default = "now()")]
    pub seen: Option<i64>,

    #[col(expr = "price * stock", sql = "numeric")]
    pub stock_value: f64,

    #[col(generated = "stock * 2")]
    pub doubled: i32,

    #[col(db_set, default = "now()")]
    pub created_at: i64,

    #[col(db_set, auto_now, default = "now()")]
    pub updated_at: i64,

    #[col(name = "type")]
    pub type_: String,

    pub mood: Mood,

    #[col(deprecated)]
    pub old_code: Option<String>,
}

#[test]
fn the_table_and_columns_are_quoted_and_named() {
    // covers: R-0120, R-0145, R-0183
    assert_eq!(Product::TABLE, "\"products\"");
    assert_eq!(
        <Product as Model>::SELECT,
        "\"id\", \"sku\", \"name\", \"price\", \"stock\", \"active\", \"label\", \"note\", \
         \"seen\", (price * stock)::numeric AS \"stock_value\", \"doubled\", \"created_at\", \
         \"updated_at\", \"type\", \"mood\"::text"
    );
    assert_eq!(Product::SELECT, <Product as Model>::SELECT);
}

#[test]
fn the_sql_constants_are_written_at_compile_time() {
    // covers: R-0214, R-0120, R-0168, R-0170, R-0173, R-0181
    assert_eq!(
        Product::GET,
        format!(
            "SELECT {} FROM \"products\" WHERE \"id\" = ($1::int8)",
            Product::SELECT
        )
    );
    assert_eq!(
        Product::INSERT,
        "INSERT INTO \"products\" (\"sku\", \"name\", \"price\", \"stock\", \"active\", \
         \"label\", \"note\", \"seen\", \"type\", \"mood\") VALUES (($1::text), ($2::text), \
         ($3::float8), ($4::int4), ($5::bool), ($6::text), ($7::text), ($8::int8), \
         ($9::text), ($10::mood))"
    );
    assert_eq!(
        Product::DELETE,
        "DELETE FROM \"products\" WHERE \"id\" = ($1::int8)"
    );
    assert_eq!(
        Product::RETURNING,
        "RETURNING \"id\", \"doubled\", \"created_at\", \"updated_at\""
    );
    // covers: R-0149
    assert_eq!(Product::ORDER_BY, "ORDER BY \"name\", \"price\" DESC");
    // covers: R-0180
    assert_eq!(Product::__MORM_AUTO_NOW, "\"updated_at\" = now()");
}

#[test]
fn the_metadata_describes_the_table() {
    // covers: R-0223, R-0150, R-0160, R-0161, R-0166, R-0168, R-0170, R-0173
    // covers: R-0179, R-0185, R-0163
    let meta = Product::__MORM_META;
    assert_eq!(meta.rust_name, "Product");
    assert_eq!(meta.table, "products");
    assert_eq!(meta.schema, None);
    assert_eq!(meta.was, ["items"]);
    assert_eq!(meta.primary_key, ["id"]);
    let names: Vec<_> = meta.columns.iter().map(|c| c.name).collect();
    // The computed column isn't stored; the deprecated one stays.
    assert_eq!(
        names,
        [
            "id",
            "sku",
            "name",
            "price",
            "stock",
            "active",
            "label",
            "note",
            "seen",
            "doubled",
            "created_at",
            "updated_at",
            "type",
            "mood",
            "old_code"
        ]
    );
    let col = |n: &str| *meta.columns.iter().find(|c| c.name == n).unwrap();
    assert!(col("id").identity && !col("id").nullable);
    assert_eq!(col("id").sql_type, "int8", "inferred from the Rust type");
    assert_eq!(col("sku").sql_type, "varchar(64)");
    assert_eq!(col("name").was, ["title"]);
    assert_eq!(col("name").comment, Some("The product's name."));
    assert_eq!(col("stock").comment, Some("units in stock"));
    assert_eq!(col("price").default, Some("0"));
    assert!(col("note").nullable);
    assert!(!col("seen").nullable, "not_null on an Option");
    assert_eq!(col("doubled").generated, Some("stock * 2"));
    assert_eq!(col("type").field, "type_");
    assert!(meta.columns.iter().all(|c| c.name != "stock_value"));
}

#[test]
fn literal_defaults_fill_default_and_new() {
    // covers: R-0367, R-0775, R-0218, R-0212, R-0161
    let p = Product::default();
    assert_eq!(p.price, 0.0, "an integer default on a float field");
    assert_eq!(p.stock, 0);
    assert!(
        p.active,
        "`default = \"true\"` reads into Default, not false"
    );
    assert_eq!(p.label, "new");
    assert_eq!(p.seen, None);
    // new takes the fields nothing else fills: sku, name, type_ and mood.
    let n = Product::new("A-1".into(), "Lamp".into(), "lamp".into(), Mood);
    assert_eq!((n.sku.as_str(), n.name.as_str()), ("A-1", "Lamp"));
    assert_eq!(n.type_, "lamp");
    assert!(n.active);
    assert_eq!(n.label, "new");
    assert_eq!(n.id, 0);
}

#[test]
fn rows_are_plain_structs() {
    // covers: R-0209, R-0211, R-0210
    struct Plain {
        _id: i64,
        _sku: String,
        _name: String,
        _price: f64,
        _stock: i32,
        _active: bool,
        _label: String,
        _note: Option<String>,
        _seen: Option<i64>,
        _stock_value: f64,
        _doubled: i32,
        _created_at: i64,
        _updated_at: i64,
        _type: String,
        _mood: Mood,
        _old_code: Option<String>,
    }
    assert_eq!(size_of::<Product>(), size_of::<Plain>(), "zero extra bytes");
    let mut p = Product {
        sku: "A-1".into(),
        name: "Lamp".into(),
        ..Default::default()
    };
    // Changing a field only changes the local copy.
    p.price = 34.0;
    assert_eq!(p.price, 34.0);
}

#[test]
fn debug_and_serialize_show_the_fields() {
    // covers: R-0218, R-0173
    let p = Product::new("A-1".into(), "Lamp".into(), "lamp".into(), Mood);
    let debug = format!("{p:?}");
    assert!(
        debug.starts_with("Product { id: 0, sku: \"A-1\""),
        "{debug}"
    );
    assert!(debug.contains("type_: \"lamp\""), "{debug}");
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(
        json,
        "{\"id\":0,\"sku\":\"A-1\",\"name\":\"Lamp\",\"price\":0.0,\"stock\":0,\
         \"active\":true,\"label\":\"new\",\"note\":null,\"seen\":null,\
         \"stock_value\":0.0,\"doubled\":0,\"created_at\":0,\"updated_at\":0,\
         \"type_\":\"lamp\",\"mood\":null}",
        "the deprecated field isn't written"
    );
}

#[test]
fn f_holds_typed_columns() {
    // covers: R-0216, R-0168, R-0173
    let sku: Column<Product, String, _> = Product::F.sku;
    assert_eq!(sku.name(), "sku");
    assert_eq!(Product::F.type_.name(), "type");
    assert_eq!(Product::F.id.cast(), "int8");
    assert_eq!(Product::F.id.cast_list(), "int8[]");
    assert_eq!(Product::F.id.carrier(), &Type::INT8);
    assert_eq!(Product::F.stock.list_carrier(), &Type::INT4_ARRAY);
    assert_eq!(Product::F.stock_value.name(), "stock_value");
    fn by<C: crate::cap::By>(_: C) {}
    fn set<C: crate::cap::Set + crate::cap::SetExpr>(_: C) {}
    by(__morm_Product::sku);
    set(__morm_Product::sku);
    by(__morm_Product::doubled);
    set(__morm_Product::updated_at);
}

#[test]
fn a_model_with_a_key_is_has_pk() {
    // covers: R-0163, T-0006
    fn has_pk<M: HasPk>() -> &'static str {
        M::TABLE
    }
    assert_eq!(has_pk::<Product>(), "\"products\"");
    let _: <Product as Model>::Pk = 1i64;
    let _: <Line as Model>::Pk = (1i64, 2i64);
    assert_eq!(has_pk::<Line>(), "\"line\"");
    assert_eq!(
        Line::GET.rsplit(" WHERE ").next(),
        Some("\"order\" = ($1::int8) AND \"no\" = ($2::int8)")
    );
    assert_eq!(Line::__MORM_META.primary_key, ["order", "no"]);
}

/// A composite key; the default table name; an uppercase column kept.
#[model(no_default)]
pub struct Line {
    #[col(pk)]
    pub order: i64,
    #[col(pk)]
    pub no: i64,
    #[col(name = "userID", keep_case)]
    pub user_id: String,
    #[col(default = "gen_random_uuid()")]
    pub token: String,
}

#[test]
fn keep_case_keeps_the_name_exactly() {
    // covers: R-0124, R-0123, R-0184, R-0156
    assert!(Line::SELECT.contains("\"userID\""));
    assert_eq!(Line::F.user_id.name(), "userID");
    // no_default allows a non-literal default, and new takes the field.
    let l = Line::new(1, 2, "u".into(), "t".into());
    assert_eq!(l.token, "t");
}

/// No primary key: no GET or DELETE, and Pk is ().
#[model(table = "Event_Log", keep_case)]
pub struct EventLog {
    pub at: i64,
}

#[test]
fn a_model_with_no_key() {
    // covers: R-0146, R-0163
    let _: <EventLog as Model>::Pk = ();
    assert_eq!(EventLog::TABLE, "\"Event_Log\"");
    assert_eq!(EventLog::RETURNING, "");
    assert_eq!(EventLog::ORDER_BY, "");
    assert!(EventLog::__MORM_META.primary_key.is_empty());
}

#[test]
fn the_default_table_name_is_snake_case() {
    // covers: R-0145, R-0121
    #[model]
    struct OrderLineItem {
        a: i64,
    }
    assert_eq!(OrderLineItem::TABLE, "\"order_line_item\"");
    assert_eq!(
        OrderLineItem::INSERT,
        "INSERT INTO \"order_line_item\" (\"a\") VALUES (($1::int8))"
    );
}

/// A stand-in for `Decimal` (step 13): a number type that isn't Rust's own,
/// in hundredths, as `numeric(12,2)` holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cents(i64);
test_sql_type!(Cents, "numeric", NUMERIC, NUMERIC_ARRAY, "");

impl crate::__private::DefaultLiteral for Cents {
    const BELOW_ZERO: u128 = (i64::MAX / 100) as u128;
    const ABOVE_ZERO: u128 = (i64::MAX / 100) as u128;
    const DECIMAL: crate::__private::Digits = crate::__private::Digits {
        whole: 16,
        scale: 2,
        total: 18,
    };

    fn int(negative: bool, magnitude: u128) -> Self {
        let v = i64::try_from(magnitude).unwrap() * 100;
        Cents(if negative { -v } else { v })
    }

    fn decimal(text: &'static str) -> Self {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let negative = whole.starts_with('-');
        let whole: i64 = whole.trim_start_matches('-').parse().unwrap_or(0);
        let fraction: i64 = format!("{fraction:0<2}").parse().unwrap();
        let v = whole * 100 + fraction;
        Cents(if negative { -v } else { v })
    }
}

impl serde::Serialize for Cents {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(self.0)
    }
}

impl<'a> tokio_postgres::types::FromSql<'a> for Cents {
    fn from_sql(_: &Type, _: &'a [u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Cents(0))
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::NUMERIC
    }
}

/// A stand-in for `morm::Timestamp`, which gets its `SqlType` and encoding
/// in steps 05 and 13: a `db_set` column with `Default`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp(i64);
test_sql_type!(Stamp, "timestamptz", TIMESTAMPTZ, TIMESTAMPTZ_ARRAY, "");

impl serde::Serialize for Stamp {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(self.0)
    }
}

impl<'a> tokio_postgres::types::FromSql<'a> for Stamp {
    fn from_sql(_: &Type, _: &'a [u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Stamp(1))
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TIMESTAMPTZ
    }
}

/// R-0119's `price`, on a number type that isn't Rust's own, and R-0181's
/// `created_at`, under `no_default`.
// covers: R-0119, R-0161, R-0181
#[model(no_default)]
pub struct Priced {
    #[col(pk, identity)]
    pub id: i64,
    #[col(sql = "numeric(12,2)", default = "0")]
    pub price: Cents,
    #[col(sql = "numeric(12,2)", default = "12.50")]
    pub list: Cents,
    #[col(sql = "numeric(12,2)", default = "-3")]
    pub delta: Cents,
    #[col(db_set, default = "now()")]
    pub created_at: Stamp,
}

#[test]
fn a_numeric_default_reaches_a_type_that_isnt_rusts_own() {
    // covers: R-0367, R-0775, R-0161, R-0181, R-0212
    let p = Priced::new();
    assert_eq!(p.price, Cents(0));
    assert_eq!(p.list, Cents(1250));
    assert_eq!(p.delta, Cents(-300));
    assert_eq!(p.id, 0, "an identity key is 0 until inserted");
    assert_eq!(
        p.created_at,
        Stamp::default(),
        "a db_set field holds its type's Default until inserted"
    );
    assert_eq!(
        Priced::INSERT,
        "INSERT INTO \"priced\" (\"price\", \"list\", \"delta\") VALUES (($1::numeric), \
         ($2::numeric), ($3::numeric))"
    );
    assert_eq!(Priced::RETURNING, "RETURNING \"id\", \"created_at\"");
    assert_eq!(crate::Timestamp::default().unix_micros(), 0, "the epoch");
}
