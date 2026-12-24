//! Step 56's unit tests, in morm's own tests so the schema metadata is
//! compiled in: each derive's `SqlType` (R-1233, R-1241), names and labels
//! (R-0976, R-0977), a model's and a view's column lists reading enums,
//! composites, domains and types morm doesn't know as text (T-0301), the
//! `TextEnum` CHECK in `ModelMeta` (R-1055, T-0180), and a domain compared as
//! its base type by a foreign key (R-0961). Postgres runs them in
//! `tests/tests/enum_types.rs`.

use bytes::BytesMut;
use tokio_postgres::types::{FromSql, ToSql, Type};

use crate::__private::{ColumnSql, EnumLabels, TextValue};
use crate::{Error, Model, PgComposite, PgDomain, PgEnum, SqlType, TextEnum, model};

#[derive(TextEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Pending,
    AwaitingPayment,
    r#Type,
}

#[derive(TextEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Happy,
    #[text_enum(unknown)]
    Other,
}

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrderState {
    #[default]
    New,
    AwaitingPayment,
    #[pg_enum(value = "paid_up", was = "settled", was = "new")]
    Paid,
    #[pg_enum(unknown)]
    Lost,
}

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "billing.ShipState")]
pub enum ShipState {
    #[default]
    Packed,
}

#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
pub struct Email(pub String);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "posint")]
pub struct PosInt(pub i32);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "d_state")]
pub struct DState(pub OrderState);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "user_id")]
pub struct UserId(pub i64);

/// Domains over domains, two and three deep (S56-3).
#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "smallpos")]
pub struct SmallPos(pub PosInt);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "tinypos")]
pub struct TinyPos(pub SmallPos);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "d_state2")]
pub struct DState2(pub DState);

/// A domain over `citext`, with a `String` inside (question 1 (a)), and a
/// domain over it.
#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "ci_email")]
pub struct CiEmail(pub String);

#[derive(PgDomain, Clone, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "work_email")]
pub struct WorkEmail(pub CiEmail);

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

/// Every kind T-0301 names, on a table created by hand elsewhere.
#[model(table = "kinds56", no_default)]
#[view(pub KindsView, fields = "id, state, states, addr, addrs, dstate, dstates, ci, tree, ints")]
pub struct Kinds56 {
    #[col(pk)]
    pub id: i32,
    pub state: OrderState,
    pub states: Vec<OrderState>,
    pub addr: Address,
    pub addrs: Vec<Address>,
    pub dstate: DState,
    pub dstates: Vec<DState>,
    #[col(sql = "citext")]
    pub ci: String,
    #[col(sql = "ltree")]
    pub tree: String,
    #[col(sql = "ltree[]")]
    pub trees: Vec<String>,
    pub ints: Vec<PosInt>,
    pub smalls: Vec<SmallPos>,
    pub tinys: Vec<TinyPos>,
    pub dstates2: Vec<DState2>,
    pub email: CiEmail,
    pub emails: Vec<WorkEmail>,
    pub small: TinyPos,
    pub text: String,
    pub pos: PosInt,
    pub status: Status,
    pub statuses: Option<Vec<Option<Status>>>,
    #[col(sql = "varchar(20)")]
    pub vstatus: Option<Status>,
    // Each sits on its own type, named in `sql` too.
    #[col(sql = "order_state")]
    pub named: OrderState,
    #[col(sql = "\"billing\".\"ShipState\"[]")]
    pub ships: Vec<ShipState>,
}

/// A user keyed by a domain over `bigint`, and a row pointing at it with a
/// `bigint`, and the reverse (R-0961).
#[model(table = "users56", no_default)]
pub struct Users56 {
    #[col(pk)]
    pub id: UserId,
    #[col(unique)]
    pub plain: i64,
}

#[model(table = "posts56", no_default)]
pub struct Posts56 {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Users56::id)]
    pub author: i64,
    #[col(fk = Users56::plain)]
    pub editor: UserId,
}

fn bytes<T: ToSql>(v: &T, ty: &Type) -> Vec<u8> {
    let mut out = BytesMut::new();
    v.to_sql_checked(ty, &mut out).unwrap();
    out.to_vec()
}

// covers: R-0976, R-1233, R-0187, R-0188, R-0189, R-0961
#[test]
fn each_derive_is_cast_to_its_name_with_its_carrier() {
    // R-0976: the snake_case of the Rust name, or #[pg_type(name)], quoted
    // as morm's DDL quotes it, with a schema before a dot.
    assert_eq!(OrderState::CAST, "\"order_state\"");
    assert_eq!(OrderState::CAST_LIST, "\"order_state\"[]");
    assert_eq!(ShipState::CAST, "\"billing\".\"ShipState\"");
    assert_eq!(Email::CAST, "\"email\"");
    assert_eq!(PosInt::CAST, "\"posint\"");
    assert_eq!(Address::CAST, "\"address\"");
    assert_eq!(Parcel::CAST_LIST, "\"parcel\"[]");
    // R-1233: TextEnum as text; PgEnum and PgComposite text; a domain its
    // base type's carrier.
    assert_eq!((Status::CAST, Status::CAST_LIST), ("text", "text[]"));
    assert_eq!(Status::CARRIER, Type::TEXT);
    assert_eq!(Status::CARRIES, ["text", "varchar"]);
    assert_eq!(Status::CARRIES_LIST, ["text[]", "varchar[]"]);
    assert_eq!(OrderState::CARRIER, Type::TEXT);
    assert_eq!(OrderState::LIST_CARRIER, Type::TEXT_ARRAY);
    assert_eq!(OrderState::CARRIES, ["order_state"]);
    assert_eq!(OrderState::CARRIES_LIST, ["order_state[]"]);
    assert_eq!(ShipState::CARRIES, ["billing.ShipState"]);
    assert_eq!(Address::CARRIER, Type::TEXT);
    assert_eq!(PosInt::CARRIER, Type::INT4);
    assert_eq!(PosInt::LIST_CARRIER, Type::INT4_ARRAY);
    assert_eq!(PosInt::CARRIES, ["posint"]);
    assert_eq!(Email::CARRIER, Type::TEXT);
    assert_eq!(DState::CARRIER, Type::TEXT);
    // None has a text form, so none sits on a type morm doesn't know.
    const { assert!(!Status::TEXT_FORM && !OrderState::TEXT_FORM) };
    const { assert!(!Email::TEXT_FORM && !Address::TEXT_FORM) };
    // The labels, in order, with none for the unknown variant (R-0979).
    assert_eq!(Status::LABELS, ["Pending", "AwaitingPayment", "Type"]);
    assert_eq!(Mood::LABELS, ["Happy"]);
    assert_eq!(OrderState::LABELS, ["new", "awaiting_payment", "paid_up"]);
    assert!(Email::LABELS.is_empty() && Address::LABELS.is_empty());
    // Each is a free parameter, with its cast and carrier (R-0961).
    let free: [&dyn crate::Param; 4] = [
        &OrderState::New,
        &Status::Pending,
        &PosInt(1),
        &Address::default(),
    ];
    let casts: Vec<_> = free.iter().map(|p| (p.cast(), p.carrier())).collect();
    assert_eq!(
        casts,
        [
            ("\"order_state\"", Type::TEXT),
            ("text", Type::TEXT),
            ("\"posint\"", Type::INT4),
            ("\"address\"", Type::TEXT),
        ]
    );
    // A list of a domain over an integer carries its own array.
    assert_eq!(<Vec<PosInt> as SqlType>::CAST, "\"posint\"[]");
    assert_eq!(<Vec<PosInt> as SqlType>::CARRIER, Type::INT4_ARRAY);
}

// covers: R-0977, R-0978, R-1055, R-0980, R-0979, R-1056
#[test]
fn labels_go_out_as_bytes_and_come_back_matched_as_bytes() {
    assert_eq!(
        bytes(&OrderState::AwaitingPayment, &Type::TEXT),
        b"awaiting_payment"
    );
    assert_eq!(bytes(&OrderState::Paid, &Type::TEXT), b"paid_up");
    assert_eq!(
        bytes(&Status::AwaitingPayment, &Type::TEXT),
        b"AwaitingPayment"
    );
    assert_eq!(bytes(&Status::Type, &Type::VARCHAR), b"Type");
    // R-0978: ToSql takes only the text carrier, FromSql only text.
    assert!(<OrderState as ToSql>::accepts(&Type::TEXT));
    assert!(!<OrderState as ToSql>::accepts(&Type::VARCHAR));
    assert!(<OrderState as FromSql>::accepts(&Type::TEXT));
    assert!(!<OrderState as FromSql>::accepts(&Type::VARCHAR));
    assert!(!<OrderState as FromSql>::accepts(&Type::UNKNOWN));
    assert!(
        OrderState::AwaitingPayment
            .to_sql_checked(&Type::INT4, &mut BytesMut::new())
            .is_err()
    );
    let read = |raw: &[u8]| OrderState::from_sql(&Type::TEXT, raw);
    assert_eq!(
        read(b"awaiting_payment").unwrap(),
        OrderState::AwaitingPayment
    );
    // R-0980: a `was` label decodes to its variant; a current label beats
    // any `was`, so "new" is New.
    assert_eq!(read(b"settled").unwrap(), OrderState::Paid);
    assert_eq!(read(b"paid_up").unwrap(), OrderState::Paid);
    assert_eq!(read(b"new").unwrap(), OrderState::New);
    // R-0979: the unknown variant takes any other label, and can't be
    // written.
    assert_eq!(read(b"refunded").unwrap(), OrderState::Lost);
    let e = OrderState::Lost
        .to_sql_checked(&Type::TEXT, &mut BytesMut::new())
        .err()
        .unwrap();
    assert!(matches!(
        e.downcast_ref::<Error>(),
        Some(Error::Validation(_))
    ));
    assert_eq!(OrderState::Lost.label(), None);
    // Without one, a label the enum lacks is UnknownEnumValue with the type
    // and the label.
    let e = ShipState::from_sql(&Type::TEXT, b"lost").unwrap_err();
    assert!(matches!(
        e.downcast_ref::<Error>(),
        Some(Error::UnknownEnumValue { type_name: "billing.ShipState", label }) if label == "lost"
    ));
    // R-1056: a TextEnum's, with the Rust type's name; its unknown variant.
    let e = Status::from_sql(&Type::TEXT, b"pending").unwrap_err();
    assert!(matches!(
        e.downcast_ref::<Error>(),
        Some(Error::UnknownEnumValue { type_name: "Status", label }) if label == "pending"
    ));
    assert_eq!(Mood::from_sql(&Type::VARCHAR, b"Sad").unwrap(), Mood::Other);
    assert_eq!(Mood::from_sql(&Type::TEXT, b"Happy").unwrap(), Mood::Happy);
    let e = Mood::Other
        .to_sql_checked(&Type::TEXT, &mut BytesMut::new())
        .err()
        .unwrap();
    assert!(matches!(
        e.downcast_ref::<Error>(),
        Some(Error::Validation(_))
    ));
}

// covers: R-0961, R-1241, T-0301
#[test]
fn a_composite_and_a_domain_encode_and_decode() {
    let a = Address {
        street: "a\\b\"c, (d)".into(),
        zip: None,
    };
    assert_eq!(bytes(&a, &Type::TEXT), b"(\"a\\\\b\"\"c, (d)\",)");
    assert_eq!(
        Address::from_sql(&Type::TEXT, &bytes(&a, &Type::TEXT)).unwrap(),
        a
    );
    let p = Parcel {
        to: a.clone(),
        tags: vec![Some("x".into()), None],
        state: OrderState::Paid,
    };
    let text = bytes(&p, &Type::TEXT);
    assert_eq!(Parcel::from_sql(&Type::TEXT, &text).unwrap(), p);
    // PgComposite refuses any type but text.
    for ty in [Type::VARCHAR, Type::RECORD, Type::BYTEA] {
        assert!(!<Address as FromSql>::accepts(&ty));
        assert!(!<Address as ToSql>::accepts(&ty));
    }
    assert!(!<OrderState as FromSql>::accepts(&Type::BPCHAR));
    // A domain goes as its base type.
    assert_eq!(bytes(&PosInt(7), &Type::INT4), 7_i32.to_be_bytes());
    assert_eq!(
        PosInt::from_sql(&Type::INT4, &7_i32.to_be_bytes()).unwrap(),
        PosInt(7)
    );
    assert_eq!(
        Email::from_sql(&Type::TEXT, b"a@b").unwrap(),
        Email("a@b".into())
    );
    assert_eq!(bytes(&DState(OrderState::New), &Type::TEXT), b"new");
    // A composite of a domain's text form.
    assert_eq!(PosInt::read_text("12").unwrap(), PosInt(12));
}

/// The column list `SELECT` reads, one column at a time.
fn columns(select: &str) -> Vec<&str> {
    select.split(", ").collect()
}

// covers: R-1241, T-0301
#[test]
fn a_models_and_a_views_column_lists_read_these_types_as_text() {
    let want = [
        "\"id\"",
        "\"state\"::text",
        "\"states\"::text[]",
        "\"addr\"::text",
        "\"addrs\"::text[]",
        "\"dstate\"::text",
        "\"dstates\"::text[]",
        "\"ci\"::text",
        "\"tree\"::text",
        "\"trees\"::text[]",
        "\"ints\"::int4[]",
        "\"smalls\"::int4[]",
        "\"tinys\"::int4[]",
        "\"dstates2\"::text[]",
        "\"email\"::text",
        "\"emails\"::text[]",
        "\"small\"",
        "\"text\"",
        "\"pos\"",
        "\"status\"",
        "\"statuses\"",
        "\"vstatus\"",
        "\"named\"::text",
        "\"ships\"::text[]",
    ];
    assert_eq!(columns(Kinds56::SELECT), want);
    // The same in the view's; both are compile-time constants.
    const SELECT: &str = <KindsView as Model>::SELECT;
    assert_eq!(
        columns(SELECT),
        [
            "\"id\"",
            "\"state\"::text",
            "\"states\"::text[]",
            "\"addr\"::text",
            "\"addrs\"::text[]",
            "\"dstate\"::text",
            "\"dstates\"::text[]",
            "\"ci\"::text",
            "\"tree\"::text",
            "\"ints\"::int4[]",
        ]
    );
    // READ_AS and READ_AS_LIST for each type (R-1241).
    assert_eq!(
        (OrderState::READ_AS, OrderState::READ_AS_LIST),
        ("text", "text[]")
    );
    assert_eq!(
        (Address::READ_AS, Address::READ_AS_LIST),
        ("text", "text[]")
    );
    assert_eq!((DState::READ_AS, DState::READ_AS_LIST), ("text", "text[]"));
    assert_eq!((PosInt::READ_AS, PosInt::READ_AS_LIST), ("", "int4[]"));
    // S56-3: a list of a domain over a domain reads as the base's array,
    // never the inner domain's own, two and three deep.
    assert_eq!((SmallPos::READ_AS, SmallPos::READ_AS_LIST), ("", "int4[]"));
    assert_eq!((TinyPos::READ_AS, TinyPos::READ_AS_LIST), ("", "int4[]"));
    assert_eq!(<Vec<TinyPos> as SqlType>::READ_AS, "int4[]");
    assert_eq!(<Vec<TinyPos> as SqlType>::CAST, "\"tinypos\"[]");
    assert_eq!(
        (DState2::READ_AS, DState2::READ_AS_LIST),
        ("text", "text[]")
    );
    // Question 1 (a): a domain whose inner type has a text form reads as
    // text, so a base morm doesn't map, such as citext, is never looked up;
    // over a list, as text[].
    assert_eq!((Email::READ_AS, Email::READ_AS_LIST), ("text", "text[]"));
    assert_eq!(
        (CiEmail::READ_AS, CiEmail::READ_AS_LIST),
        ("text", "text[]")
    );
    assert_eq!(
        (WorkEmail::READ_AS, WorkEmail::READ_AS_LIST),
        ("text", "text[]")
    );
    // An inner type with no text form on a built-in base needs no cast.
    assert_eq!((UserId::READ_AS, UserId::READ_AS_LIST), ("", "int8[]"));
    const { assert!(!crate::__private::domain_base_unknown::<i64>()) };
    const { assert!(crate::__private::domain_base_unknown::<PosInt>()) };
    // ...but a domain's own base was checked by its derive, so a domain over
    // it is fine.
    use crate::__private::NotPgDomain as _;
    const { assert!(!crate::__private::Probe::<PosInt>::DOMAIN_BASE_UNKNOWN) };
    const { assert!(!crate::__private::Probe::<TinyPos>::DOMAIN_BASE_UNKNOWN) };
    const { assert!(!crate::__private::Probe::<String>::DOMAIN_BASE_UNKNOWN) };
    const { assert!(!crate::__private::domain_base_unknown::<OrderState>()) };
    const { assert!(!crate::__private::domain_base_unknown::<Vec<u8>>()) };
    assert_eq!((Status::READ_AS, Status::READ_AS_LIST), ("", ""));
    assert_eq!(<i32 as SqlType>::READ_AS, "");
}

// covers: R-1055, T-0180
#[test]
fn a_text_enum_field_gets_its_check_in_the_metadata() {
    let meta = Kinds56::__MORM_META;
    let check = |name: &str| {
        meta.constraints
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.definition)
    };
    assert_eq!(
        check("__CHK_kinds56_status_enum__"),
        Some("CHECK (\"status\" IN ('Pending', 'AwaitingPayment', 'Type'))")
    );
    assert_eq!(
        check("__CHK_kinds56_statuses_enum__"),
        Some(
            "CHECK (array_remove(\"statuses\"::text[], NULL) <@ ARRAY['Pending', \
             'AwaitingPayment', 'Type'])"
        )
    );
    assert_eq!(
        check("__CHK_kinds56_vstatus_enum__"),
        Some("CHECK (\"vstatus\" IN ('Pending', 'AwaitingPayment', 'Type'))")
    );
    // No other type gets one, a PgEnum included.
    assert_eq!(check("__CHK_kinds56_state_enum__"), None);
    assert_eq!(check("__CHK_kinds56_text_enum__"), None);
    // The manifest carries each column's labels (R-1055).
    let labels = |name: &str| {
        meta.columns
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.labels)
            .unwrap()
    };
    assert_eq!(labels("status"), ["Pending", "AwaitingPayment", "Type"]);
    assert_eq!(labels("states"), ["new", "awaiting_payment", "paid_up"]);
    assert!(labels("text").is_empty());
    // Each column's type: its own name.
    let ty = |name: &str| {
        meta.columns
            .iter()
            .find(|c| c.name == name)
            .unwrap()
            .sql_type
    };
    assert_eq!(ty("state"), "\"order_state\"");
    assert_eq!(ty("pos"), "\"posint\"");
    assert_eq!(ty("status"), "text");
}

// covers: R-0961
#[test]
fn a_foreign_key_compares_a_domain_as_its_base_type() {
    // Posts56 compiles: a bigint pointing at a domain over bigint, and the
    // reverse. Each column's compared type is the base's.
    assert_eq!(
        <crate::pg_types_tests::__morm_Users56::id as ColumnSql>::SQL,
        "int8"
    );
    assert_eq!(
        <crate::pg_types_tests::__morm_Posts56::editor as ColumnSql>::SQL,
        "int8"
    );
    let _ = Posts56::SELECT;
}
