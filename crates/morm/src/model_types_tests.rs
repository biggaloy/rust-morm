//! Step 05's checks of what `#[model]` writes for the types it infers, in
//! morm's own tests so the schema metadata is compiled in, as in
//! `model_tests.rs`: each inferred column, its range CHECK, and
//! `ProductRef<'r>`'s shape. `tests/tests/model_types.rs` runs them on
//! Postgres.

use std::num::{NonZeroI64, NonZeroU8, NonZeroU32, NonZeroU128};

use morm_core::meta::{ConstraintKind, ConstraintMeta, ModelMeta};

use crate::{Timestamp, Uuid, model};

type Port = u16;
type Big = u64;

/// Every integer type R-0190's table names, inferred, beside the types R-0186
/// maps to a column of their own.
// covers: R-0186, R-0190, R-0191, R-0192, R-0193, R-0194, R-0195, R-0196, R-0197
// covers: R-0198, R-0199, R-1298
#[model(table = "ints", no_default)]
pub struct Ints {
    #[col(pk)]
    pub id: i64,
    pub a_i8: i8,
    pub a_u8: u8,
    pub a_u16: u16,
    pub a_u32: u32,
    pub a_u64: u64,
    pub a_i128: i128,
    pub a_u128: u128,
    pub a_nz_u8: NonZeroU8,
    pub a_nz_i64: NonZeroI64,
    pub a_char: char,
    pub a_i16: i16,
    pub a_i32: i32,
    pub maybe_u8: Option<u8>,
    pub port: Port,
    pub list: Vec<u64>,
    pub bytes: Vec<u8>,
    pub text: String,
    pub at: Timestamp,
    pub uid: Uuid,
}

/// Explicit columns that widen (R-0201), and `u128` on `uuid` (R-0203).
// covers: R-0201, R-0202, R-0203
#[model(table = "wide", no_default)]
pub struct Wide {
    #[col(pk, sql = "uuid")]
    pub id: u128,
    #[col(sql = "bigint")]
    pub small: i32,
    #[col(sql = "numeric")]
    pub any: u32,
    #[col(sql = "numeric(20, 0)")]
    pub exact: Big,
    #[col(sql = "NUMERIC(25)")]
    pub wider: u64,
    #[col(sql = "pg_catalog.int8")]
    pub same: i64,
    #[col(sql = "uuid")]
    pub never_nil: NonZeroU128,
    #[col(sql = "varchar(1)")]
    pub letter: char,
    #[col(sql = "integer[]")]
    pub shorts: Vec<i16>,
    #[col(sql = "decimal")]
    pub any_nonzero: NonZeroU32,
    #[col(sql = "numeric[]")]
    pub any_list: Vec<u32>,
    #[col(sql = "character")]
    pub one: char,
    #[col(sql = "pg_catalog.bpchar(1)")]
    pub also_one: Option<char>,
    #[col(sql = "int2[]")]
    pub small_list: Vec<u8>,
    #[col(sql = "\"bytea\"")]
    pub raw: Vec<u8>,
}

/// `identity` on each of the three types, by any name.
// covers: R-1131
#[model(table = "keys")]
pub struct Keys {
    #[col(pk, identity)]
    pub id: i64,
    #[col(identity, sql = "int4")]
    pub b: i32,
    #[col(identity, sql = "smallint")]
    pub c: i16,
    #[col(identity)]
    pub d: u32,
    #[col(identity, sql = "\"int8\"")]
    pub e: i64,
}

fn column<'a>(meta: &'a ModelMeta, name: &str) -> &'a morm_core::meta::ColumnMeta {
    meta.columns.iter().find(|c| c.name == name).unwrap()
}

fn check<'a>(meta: &'a ModelMeta, name: &str) -> Option<&'a ConstraintMeta> {
    meta.constraints
        .iter()
        .find(|c| c.name == format!("__CHK_{}_{name}_range__", meta.table))
}

#[test]
fn each_type_infers_the_smallest_column_that_holds_it() {
    // covers: R-0186, R-0190, R-0191, R-0192, R-0193, R-0194, R-0195, R-0196
    // covers: R-0197, R-0198, R-0199, R-1298
    let meta = Ints::__MORM_META;
    let types: Vec<_> = meta.columns.iter().map(|c| (c.name, c.sql_type)).collect();
    assert_eq!(
        types,
        [
            ("id", "int8"),
            ("a_i8", "int2"),
            ("a_u8", "int2"),
            ("a_u16", "int4"),
            ("a_u32", "int8"),
            ("a_u64", "numeric(20,0)"),
            ("a_i128", "numeric(39,0)"),
            ("a_u128", "numeric(39,0)"),
            ("a_nz_u8", "int2"),
            ("a_nz_i64", "int8"),
            ("a_char", "text"),
            ("a_i16", "int2"),
            ("a_i32", "int4"),
            ("maybe_u8", "int2"),
            ("port", "int4"),
            ("list", "numeric(20,0)[]"),
            ("bytes", "bytea"),
            ("text", "text"),
            ("at", "timestamptz"),
            ("uid", "uuid"),
        ]
    );
    assert!(column(&meta, "maybe_u8").nullable);
}

#[test]
fn each_narrower_type_gets_its_range_check() {
    // covers: R-0190, R-0191, R-0192, R-0193, R-0194, R-0195, R-0196, R-0197
    // covers: R-0198, R-0199
    let meta = Ints::__MORM_META;
    let def = |name: &str| check(&meta, name).map(|c| c.definition);
    assert_eq!(
        def("a_i8"),
        Some("CHECK (\"a_i8\" >= -128 AND \"a_i8\" <= 127)")
    );
    assert_eq!(
        def("a_u8"),
        Some("CHECK (\"a_u8\" >= 0 AND \"a_u8\" <= 255)")
    );
    assert_eq!(
        def("a_u16"),
        Some("CHECK (\"a_u16\" >= 0 AND \"a_u16\" <= 65535)")
    );
    assert_eq!(
        def("a_u32"),
        Some("CHECK (\"a_u32\" >= 0 AND \"a_u32\" <= 4294967295)")
    );
    assert_eq!(
        def("a_u64"),
        Some("CHECK (\"a_u64\" >= 0 AND \"a_u64\" <= 18446744073709551615)")
    );
    assert_eq!(
        def("a_i128"),
        Some(
            "CHECK (\"a_i128\" >= -170141183460469231731687303715884105728 AND \"a_i128\" <= \
             170141183460469231731687303715884105727)"
        )
    );
    assert_eq!(
        def("a_u128"),
        Some(
            "CHECK (\"a_u128\" >= 0 AND \"a_u128\" <= \
             340282366920938463463374607431768211455)"
        )
    );
    assert_eq!(
        def("a_nz_u8"),
        Some("CHECK (\"a_nz_u8\" >= 0 AND \"a_nz_u8\" <= 255 AND \"a_nz_u8\" <> 0)")
    );
    assert_eq!(def("a_nz_i64"), Some("CHECK (\"a_nz_i64\" <> 0)"));
    assert_eq!(def("a_char"), Some("CHECK (char_length(\"a_char\") = 1)"));
    assert_eq!(
        def("port"),
        Some("CHECK (\"port\" >= 0 AND \"port\" <= 65535)"),
        "through a type alias"
    );
    assert_eq!(
        def("maybe_u8"),
        Some("CHECK (\"maybe_u8\" >= 0 AND \"maybe_u8\" <= 255)")
    );
    // The owner's answer to question 2: each element of an integer list.
    assert_eq!(
        def("list"),
        Some("CHECK (0 <= ALL (\"list\") AND 18446744073709551615 >= ALL (\"list\"))")
    );
    // A type its column holds exactly gets none.
    for name in ["id", "a_i16", "a_i32", "bytes", "text", "at", "uid"] {
        assert_eq!(def(name), None, "{name}");
    }
    assert!(
        meta.constraints
            .iter()
            .all(|c| c.kind == ConstraintKind::Check)
    );
    // 13 range CHECKs, and the list's shape CHECK after its range CHECK.
    assert_eq!(meta.constraints.len(), 14);
    assert_eq!(meta.constraints[0].name, "__CHK_ints_a_i8_range__");
    let names: Vec<_> = meta.constraints.iter().map(|c| c.name).collect();
    let at = names.iter().position(|n| *n == "__CHK_ints_list_range__");
    assert_eq!(names[at.unwrap() + 1], "__CHK_ints_list_shape__");
}

#[test]
fn a_wider_column_gets_the_range_check_too() {
    // covers: R-0201, R-0202, R-0203
    let meta = Wide::__MORM_META;
    let def = |name: &str| check(&meta, name).map(|c| c.definition);
    assert_eq!(column(&meta, "small").sql_type, "bigint");
    assert_eq!(
        def("small"),
        Some("CHECK (\"small\" >= -2147483648 AND \"small\" <= 2147483647)")
    );
    // S5-1: numeric with no precision takes only whole numbers.
    assert_eq!(
        def("any"),
        Some("CHECK (\"any\" >= 0 AND \"any\" <= 4294967295 AND \"any\" = trunc(\"any\"))")
    );
    assert_eq!(
        def("any_nonzero"),
        Some(
            "CHECK (\"any_nonzero\" >= 0 AND \"any_nonzero\" <= 4294967295 AND \
             \"any_nonzero\" = trunc(\"any_nonzero\") AND \"any_nonzero\" <> 0)"
        )
    );
    assert_eq!(
        def("any_list"),
        Some(
            "CHECK (0 <= ALL (\"any_list\") AND 4294967295 >= ALL (\"any_list\") AND \
             \"any_list\" = \"any_list\"::numeric(1000,0)[])"
        )
    );
    assert_eq!(def("exact"), def("wider").map(|_| def("exact").unwrap()));
    assert_eq!(
        def("exact"),
        Some("CHECK (\"exact\" >= 0 AND \"exact\" <= 18446744073709551615)")
    );
    assert_eq!(
        def("wider"),
        Some("CHECK (\"wider\" >= 0 AND \"wider\" <= 18446744073709551615)")
    );
    // Exactly the type: u128 on uuid, i64 on int8.
    assert_eq!(def("id"), None);
    assert_eq!(def("same"), None);
    assert_eq!(
        def("never_nil"),
        Some("CHECK (\"never_nil\" <> '00000000-0000-0000-0000-000000000000')")
    );
    assert_eq!(def("letter"), Some("CHECK (char_length(\"letter\") = 1)"));
    // S5-3: a one-character bpchar holds exactly one character already.
    assert_eq!(def("one"), None);
    assert_eq!(def("also_one"), None);
    // Question 2: each element of a wider integer list, Vec<u8> on an
    // integer array among them.
    assert_eq!(
        def("shorts"),
        Some("CHECK (-32768 <= ALL (\"shorts\") AND 32767 >= ALL (\"shorts\"))")
    );
    assert_eq!(
        def("small_list"),
        Some("CHECK (0 <= ALL (\"small_list\") AND 255 >= ALL (\"small_list\"))")
    );
    assert_eq!(def("raw"), None);
    // Question 4's note: a Vec<u8> on an integer array stays owned in the
    // borrowed row; on bytea it's borrowed.
    fn shape<'a, 'r>(w: &'a WideRef<'r>) -> (&'a Vec<u8>, &'r [u8]) {
        (&w.small_list, w.raw)
    }
    let _ = shape;
}

/// Lists of every kind, for their element and shape CHECKs (S5-13, S5-14).
// covers: R-0190
#[model(table = "shapes", no_default)]
pub struct Shapes {
    #[col(pk)]
    pub id: i64,
    pub letters: Vec<char>,
    #[col(sql = "varchar(5)[]")]
    pub maybe_letters: Vec<Option<char>>,
    #[col(sql = "char(1)[]")]
    pub ones: Vec<char>,
    pub u16s: Vec<u16>,
    pub maybe_u16s: Option<Vec<Option<u16>>>,
    pub tags: Vec<String>,
    #[col(sql = "text ARRAY")]
    pub more_tags: Option<Vec<String>>,
    #[col(sql = "int2[]")]
    pub small: Vec<u8>,
    // S5-16: arrays by Postgres's `_` names.
    #[col(sql = "_text")]
    pub named: Vec<String>,
    #[col(sql = "\"_text\"")]
    pub quoted_named: Option<Vec<String>>,
    #[col(sql = "pg_catalog._text")]
    pub catalog_named: Vec<Option<String>>,
    pub raw: Vec<u8>,
    pub maybe_raw: Option<Vec<u8>>,
    #[col(sql = "pg_catalog.\"bytea\"")]
    pub named_raw: Vec<u8>,
    pub one: u16,
}

#[test]
fn each_list_gets_its_element_and_shape_checks() {
    // covers: R-0190
    let meta = Shapes::__MORM_META;
    let def = |name: &str, what: &str| {
        meta.constraints
            .iter()
            .find(|c| c.name == format!("__CHK_shapes_{name}_{what}__"))
            .map(|c| c.definition)
    };
    // S5-13: each char one character, through casts, on text or varchar;
    // char(1) holds one already.
    for name in ["letters", "maybe_letters"] {
        assert_eq!(
            def(name, "range").map(str::to_owned),
            Some(format!(
                "CHECK (\"{name}\"::text[] = \"{name}\"::varchar(1)[]::text[] AND '' <> \
                 ALL (\"{name}\"))"
            )),
            "{name}"
        );
    }
    assert_eq!(def("ones", "range"), None);
    assert_eq!(
        def("maybe_u16s", "range"),
        Some("CHECK (0 <= ALL (\"maybe_u16s\") AND 65535 >= ALL (\"maybe_u16s\"))")
    );
    assert_eq!(
        def("small", "range"),
        Some("CHECK (0 <= ALL (\"small\") AND 255 >= ALL (\"small\"))")
    );
    // S5-14: every list column, one dimension and no NULL element unless the
    // element is an Option.
    for name in [
        "letters",
        "ones",
        "u16s",
        "tags",
        "more_tags",
        "small",
        "named",
        "quoted_named",
    ] {
        assert_eq!(
            def(name, "shape").map(str::to_owned),
            Some(format!(
                "CHECK (array_ndims(\"{name}\") = 1 AND array_position(\"{name}\", NULL) IS \
                 NULL)"
            )),
            "{name}"
        );
    }
    for name in ["maybe_letters", "maybe_u16s", "catalog_named"] {
        assert_eq!(
            def(name, "shape").map(str::to_owned),
            Some(format!("CHECK (array_ndims(\"{name}\") = 1)")),
            "{name}"
        );
    }
    // Not a list column: bytea, or a single value.
    for name in ["id", "raw", "maybe_raw", "named_raw", "one"] {
        assert_eq!(def(name, "shape"), None, "{name}");
    }
    // Range: letters, maybe_letters, u16s, maybe_u16s, small, one.
    assert_eq!(meta.constraints.len(), 6 + 11);
}

/// A `Vec<u8>` on Postgres's `_` names for the integer arrays (step 13's
/// open question 3): `tests/tests/model_types.rs` runs it on Postgres.
#[model(table = "underscore_bytes", no_default)]
pub struct UnderscoreBytes {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "_int2")]
    pub two: Vec<u8>,
    #[col(sql = "\"_int4\"")]
    pub four: Option<Vec<u8>>,
    #[col(sql = "pg_catalog._int8")]
    pub eight: Vec<u8>,
    #[col(sql = "int2[]")]
    pub bracket: Vec<u8>,
}

#[test]
fn a_byte_list_on_an_underscore_array_gets_int2_brackets_checks() {
    // covers: R-0201
    let meta = UnderscoreBytes::__MORM_META;
    let checks = |name: &str| -> Vec<String> {
        let mut c: Vec<String> = meta
            .constraints
            .iter()
            .filter(|c| {
                c.name
                    .starts_with(&format!("__CHK_underscore_bytes_{name}_"))
            })
            .map(|c| format!("{} {}", c.name, c.definition).replace(name, "c"))
            .collect();
        c.sort();
        c
    };
    // The texts tests/tests/model_types.rs writes into its table.
    assert_eq!(
        checks("bracket"),
        [
            "__CHK_underscore_bytes_c_range__ CHECK (0 <= ALL (\"c\") AND 255 >= ALL (\"c\"))",
            "__CHK_underscore_bytes_c_shape__ CHECK (array_ndims(\"c\") = 1 AND \
             array_position(\"c\", NULL) IS NULL)",
        ]
    );
    for name in ["two", "four", "eight"] {
        assert_eq!(checks(name), checks("bracket"), "{name}");
    }
    assert_eq!(meta.constraints.len(), 8);
    let types: Vec<_> = meta.columns.iter().map(|c| c.sql_type).collect();
    assert_eq!(
        types,
        ["int8", "_int2", "\"_int4\"", "pg_catalog._int8", "int2[]"]
    );
}

#[test]
fn a_list_field_column_has_no_list_cast() {
    // covers: R-1298
    // contracts.md's Column (S5-8): a list field's column has list cast ""
    // and list carrier `unknown`; a scalar field's are its type's list.
    let f = Wide::F;
    assert_eq!(f.shorts.cast_list(), "");
    assert_eq!(
        *f.shorts.list_carrier(),
        tokio_postgres::types::Type::UNKNOWN
    );
    // Step 13 (R-1212): the column's own type, as its `sql` spells it.
    assert_eq!(f.small.cast_list(), "bigint[]");
    assert_eq!(f.raw.cast_list(), "");
}

#[test]
fn identity_compiles_on_the_three_integer_types() {
    // covers: R-1131, T-0237
    let meta = Keys::__MORM_META;
    assert!(meta.columns.iter().all(|c| c.identity));
    assert_eq!(column(&meta, "d").sql_type, "int8");
}

#[test]
fn product_ref_borrows_text_and_bytes() {
    // covers: R-0215
    #[model(table = "doc")]
    pub struct Doc {
        #[col(pk)]
        pub id: i64,
        /// The title.
        pub title: String,
        pub body: Option<String>,
        pub blob: Vec<u8>,
        pub maybe_blob: Option<Vec<u8>>,
        pub tags: Vec<String>,
        pub size: u32,
        #[col(deprecated)]
        pub old: Option<String>,
    }
    // Each field's type, borrowed where proof 6 says.
    fn shape<'r>(d: &DocRef<'r>) -> (&'r str, Option<&'r str>, &'r [u8], Option<&'r [u8]>) {
        (d.title, d.body, d.blob, d.maybe_blob)
    }
    let d = DocRef {
        id: 1,
        title: "T",
        body: None,
        blob: b"x",
        maybe_blob: Some(b"y"),
        tags: vec!["a".into()],
        size: 7,
        old: None,
        __morm_row: core::marker::PhantomData,
    };
    assert_eq!(shape(&d), ("T", None, &b"x"[..], Some(&b"y"[..])));
    let _: &Vec<String> = &d.tags;
    // Serialize writes the fields straight out, the deprecated one left
    // out, as the model's does.
    assert_eq!(
        serde_json::to_string(&d).unwrap(),
        "{\"id\":1,\"title\":\"T\",\"body\":null,\"blob\":[120],\"maybe_blob\":[121],\
         \"tags\":[\"a\"],\"size\":7}"
    );
    let owned = Doc {
        id: 1,
        title: "T".into(),
        body: None,
        blob: b"x".to_vec(),
        maybe_blob: Some(b"y".to_vec()),
        tags: vec!["a".into()],
        size: 7,
        old: None,
    };
    assert_eq!(
        serde_json::to_string(&owned).unwrap(),
        serde_json::to_string(&d).unwrap()
    );
    assert!(format!("{d:?}").starts_with("DocRef { id: 1, title: \"T\""));
}

type OptI = Option<i32>;
type OptBytes = Option<Vec<u8>>;
type OptText = Option<String>;
type Plain = i32;

/// S5-23: an `Option` written through a type alias, beside the same types
/// written out.
#[model(table = "via_alias", no_default)]
pub struct ViaAlias {
    #[col(pk)]
    pub id: Plain,
    pub direct_i: Option<i32>,
    pub via_i: OptI,
    pub direct_bytes: Option<Vec<u8>>,
    pub via_bytes: OptBytes,
    #[col(not_null)]
    pub via_kept: OptText,
    pub plain: Plain,
}

#[test]
fn an_option_behind_a_type_alias_is_nullable() {
    // covers: R-0186
    let meta = ViaAlias::__MORM_META;
    let nullable = |n: &str| column(&meta, n).nullable;
    for n in ["direct_i", "via_i", "direct_bytes", "via_bytes"] {
        assert!(nullable(n), "{n}");
    }
    for n in ["id", "via_kept", "plain"] {
        assert!(!nullable(n), "{n}");
    }
    assert_eq!(column(&meta, "via_i").sql_type, "int4");
    assert_eq!(column(&meta, "via_bytes").sql_type, "bytea");
}

type OptF = Option<f32>;
type OptB = Option<bool>;
type OptJson = Option<serde_json::Value>;

/// S6-9: a literal `default` on an `Option` behind a type alias, beside the
/// same written out: each compiles, the column keeps the default, and
/// `Default` leaves the field `None` (R-0366), whatever the literal.
#[model(table = "alias_defaults")]
pub struct AliasDefaults {
    #[col(pk)]
    pub id: i64,
    #[col(default = "5")]
    pub direct_i: Option<i32>,
    #[col(default = "5")]
    pub via_i: OptI,
    #[col(default = "-2.5", sql = "real")]
    pub via_f: OptF,
    #[col(default = "0.5", sql = "double precision")]
    pub via_f_wide: OptF,
    #[col(default = "true")]
    pub via_b: OptB,
    #[col(default = "'x'")]
    pub via_text: OptText,
    #[col(default = "'{}'")]
    pub via_json: OptJson,
    #[col(default = "7")]
    pub plain: Plain,
}

#[test]
fn a_literal_default_on_an_option_behind_an_alias_is_none() {
    // covers: R-0186, R-0366
    let d = AliasDefaults::default();
    assert_eq!(
        (d.direct_i, d.via_i, d.via_f, d.via_f_wide, d.via_b),
        (None, None, None, None, None)
    );
    assert_eq!((d.via_text, d.via_json, d.plain), (None, None, 7));
    let meta = AliasDefaults::__MORM_META;
    for (n, default) in [
        ("via_i", "5"),
        ("via_f", "-2.5"),
        ("via_b", "true"),
        ("via_text", "'x'"),
    ] {
        assert_eq!(column(&meta, n).default, Some(default), "{n}");
        assert!(column(&meta, n).nullable, "{n}");
    }
    let n = AliasDefaults::new(1);
    assert_eq!((n.id, n.via_i, n.plain), (1, None, 7));
}
