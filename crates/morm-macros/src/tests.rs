//! Unit tests of `#[model]`'s output and refusals (T-0001).

use proc_macro2::TokenStream;
use quote::quote;

use crate::attribute;
use crate::ir::{Kind, StructIr};
use crate::model_core::{
    Literal, Number, changed_on_the_way_in, fits_scale, literal, parse, quote_ident, snake_case,
};
use crate::sql_type::{Family, Stores, stores};

fn expand(args: TokenStream, item: TokenStream) -> String {
    attribute(Kind::Model, args, item).to_string()
}

/// The messages `#[model]` refuses `args` and `item` with.
fn errors(args: TokenStream, item: TokenStream) -> Vec<String> {
    let ir = StructIr::parse(Kind::Model, args, item).unwrap();
    match crate::expand::expand(&ir) {
        Ok(_) => Vec::new(),
        Err(e) => e.into_iter().map(|e| e.to_string()).collect(),
    }
}

fn one_error(args: TokenStream, item: TokenStream) -> String {
    let all = errors(args, item);
    assert_eq!(all.len(), 1, "{all:?}");
    all.into_iter().next().unwrap()
}

// covers: T-0001, R-0120, R-0214, R-0216, R-0218
#[test]
fn a_model_expands_to_its_items() {
    let out = expand(
        quote!(table = "order"),
        quote!(
            pub struct Order {
                #[col(pk)]
                pub id: i64,
                #[col(name = "type", sql = "varchar(9)")]
                pub kind: String,
            }
        ),
    );
    let has = |s: &str| assert!(out.contains(s), "missing {s} in {out}");
    // The struct, without its #[col] attributes.
    has("pub struct Order { pub id : i64 , pub kind : String , }");
    assert!(!out.contains("col ("), "{out}");
    // A marker per column, and F of typed columns.
    has("pub mod __morm_Order");
    has("pub struct id ;");
    has("pub id : :: morm :: Column < Order , i64 , __morm_Order :: id >");
    has(":: morm :: Column :: new (\"type\" ,");
    // Every name quoted, a reserved word included.
    has("const TABLE : & 'static str = \"\\\"order\\\"\"");
    has("\" FROM \\\"order\\\" WHERE \\\"id\\\" = ($1::\"");
    has("\"INSERT INTO \\\"order\\\" (\\\"id\\\", \\\"type\\\") VALUES (($1::\"");
    // Generated traits.
    for t in [
        "impl :: core :: default :: Default for Order",
        "impl :: core :: fmt :: Debug for Order",
        "impl :: morm :: __private :: serde :: Serialize for Order",
        "impl :: morm :: Model for Order",
        "type Pk = i64 ;",
        "impl :: morm :: HasPk for Order { }",
        "pub fn new (id : i64 , kind : String) -> Self",
        ":: morm :: __model_meta !",
        "pub const GET",
        "pub const DELETE",
        "pub const RETURNING : & 'static str = \"\"",
        "pub const ORDER_BY : & 'static str = \"\"",
    ] {
        has(t);
    }
}

// covers: T-0001, T-0006, R-0163
#[test]
fn a_model_without_a_key_has_no_has_pk_get_or_delete() {
    let out = expand(
        quote!(),
        quote!(
            struct Event {
                at: i64,
            }
        ),
    );
    assert!(out.contains("type Pk = () ;"), "{out}");
    assert!(!out.contains("HasPk"), "{out}");
    assert!(!out.contains("const GET"), "{out}");
    assert!(!out.contains("const DELETE"), "{out}");
    let out = expand(
        quote!(),
        quote!(
            struct Pair {
                #[col(pk)]
                a: i64,
                #[col(pk)]
                b: i32,
            }
        ),
    );
    assert!(out.contains("type Pk = (i64 , i32 ,) ;"), "{out}");
}

// covers: T-0001, R-0156, R-0212
#[test]
fn no_default_leaves_default_out_but_keeps_new() {
    let out = expand(
        quote!(no_default),
        quote!(
            struct S {
                a: i64,
                b: Option<i64>,
            }
        ),
    );
    assert!(!out.contains("Default for S"), "{out}");
    assert!(out.contains("pub fn new (a : i64) -> Self"), "{out}");
    assert!(
        out.contains("b : :: core :: option :: Option :: None"),
        "{out}"
    );
}

// covers: T-0001, R-0145, R-0121
#[test]
fn table_names_default_to_snake_case() {
    for (name, table) in [
        ("Product", "product"),
        ("OrderLine", "order_line"),
        ("HTTPLog", "http_log"),
        ("Log2Entry", "log2_entry"),
        ("already_snake", "already_snake"),
    ] {
        assert_eq!(snake_case(name), table);
    }
    assert_eq!(quote_ident("we\"ird"), "\"we\"\"ird\"");
}

// covers: T-0022, R-0122, R-0121
#[test]
fn uppercase_names_need_keep_case() {
    let e = one_error(
        quote!(table = "Products"),
        quote!(
            struct P {
                a: i64,
            }
        ),
    );
    assert!(
        e.starts_with("table name `Products` has an uppercase letter: names are lowercase only"),
        "{e}"
    );
    assert!(e.contains("add `keep_case`"), "{e}");
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(name = "userID")]
                a: i64,
            }
        ),
    );
    assert!(
        e.starts_with("column name `userID` has an uppercase letter"),
        "{e}"
    );
    assert!(e.contains("would mean `userid`"), "{e}");
    // A field whose own name has an uppercase letter is refused too.
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                userId: i64,
            }
        ),
    );
    assert!(e.starts_with("column name `userId`"), "{e}");
}

// covers: R-0124, R-0146, R-0184, R-0123
#[test]
fn keep_case_allows_uppercase_and_keeps_it() {
    let ir = StructIr::parse(
        Kind::Model,
        quote!(table = "Products", keep_case),
        quote!(
            struct P {
                #[col(name = "userID", keep_case)]
                a: i64,
            }
        ),
    )
    .unwrap();
    let def = parse(&ir).unwrap();
    assert_eq!(def.table, "Products");
    assert_eq!(def.cols[0].name, "userID", "never folded to lowercase");
}

// covers: R-0128
#[test]
fn names_over_63_bytes_are_refused() {
    let long = "a".repeat(64);
    let e = one_error(
        quote!(table = #long),
        quote!(
            struct P {
                a: i64,
            }
        ),
    );
    assert!(
        e.contains("is 64 bytes, over Postgres's 63-byte limit"),
        "{e}"
    );
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(name = #long)]
                a: i64,
            }
        ),
    );
    assert!(
        e.starts_with(&format!("column name `{long}` is 64 bytes")),
        "{e}"
    );
    // 63 bytes is fine, and bytes count, not characters.
    let fits = "a".repeat(63);
    assert!(
        errors(
            quote!(table = #fits),
            quote!(
                struct P {
                    a: i64,
                }
            )
        )
        .is_empty()
    );
    let wide = "é".repeat(32);
    let e = one_error(
        quote!(table = #wide),
        quote!(
            struct P {
                a: i64,
            }
        ),
    );
    assert!(e.contains("64 bytes"), "{e}");
}

// covers: T-0011, R-0367, R-0775
#[test]
fn a_non_literal_default_needs_a_way_out() {
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(default = "gen_random_uuid()")]
                token: String,
            }
        ),
    );
    assert!(
        e.starts_with("`default = \"gen_random_uuid()\"` on `token` isn't a literal"),
        "{e}"
    );
    // Each way out compiles.
    for (args, item) in [
        (
            quote!(),
            quote!(
                struct P {
                    #[col(db_set, default = "now()")]
                    at: i64,
                }
            ),
        ),
        (
            quote!(),
            quote!(
                struct P {
                    #[col(not_null, default = "now()")]
                    at: Option<i64>,
                }
            ),
        ),
        (
            quote!(no_default),
            quote!(
                struct P {
                    #[col(default = "now()")]
                    at: i64,
                }
            ),
        ),
    ] {
        assert_eq!(errors(args, item), Vec::<String>::new());
    }
}

// covers: R-0367, R-0161
#[test]
fn literal_defaults_are_read() {
    let num = |negative: bool, whole: &str, fraction: &str| {
        Some(Literal::Number(Number {
            negative,
            whole: whole.into(),
            fraction: fraction.into(),
        }))
    };
    for (sql, lit) in [
        ("0", num(false, "", "")),
        ("-0.0", num(false, "", "")),
        ("-12", num(true, "12", "")),
        ("+3", num(false, "3", "")),
        ("007", num(false, "7", "")),
        ("1.5", num(false, "1", "5")),
        (".5", num(false, "", "5")),
        ("5.", num(false, "5", "")),
        ("1.50", num(false, "1", "5")),
        ("1e3", num(false, "1000", "")),
        ("1.5e2", num(false, "150", "")),
        ("-2.5E-2", num(true, "", "025")),
        ("12.5e-1", num(false, "1", "25")),
        ("1e1001", None),
        ("true", Some(Literal::Bool(true))),
        ("FALSE", Some(Literal::Bool(false))),
        ("'it''s'", Some(Literal::Str("it's".into()))),
        ("''", Some(Literal::Str(String::new()))),
        ("now()", None),
        ("'a'::text", None),
        ("'a'b'", None),
        ("1e", None),
        ("-", None),
        (".", None),
        ("1.2.3", None),
        ("gen_random_uuid()", None),
    ] {
        assert_eq!(literal(sql), lit, "{sql}");
    }
    let out = expand(
        quote!(),
        quote!(
            struct P {
                #[col(default = "0")]
                f: f64,
                #[col(default = "7")]
                i: u8,
                #[col(default = "'x'")]
                s: String,
                #[col(default = "true")]
                b: bool,
                #[col(default = "3")]
                o: Option<i32>,
            }
        ),
    );
    for v in [
        "f : < f64 as :: morm :: __private :: DefaultLiteral > :: int (false , 0u128)",
        "i : < u8 as :: morm :: __private :: DefaultLiteral > :: int (false , 7u128)",
        "s : :: core :: convert :: From :: from (\"x\")",
        "b : true",
        "o : :: core :: option :: Option :: None",
    ] {
        assert!(out.contains(v), "missing {v} in {out}");
    }
    // Every field has a value, so new takes none.
    assert!(out.contains("pub fn new () -> Self"), "{out}");
}

// covers: R-0166, R-0168, R-0170, R-0163, R-0173
#[test]
fn contradictory_options_are_refused() {
    for (item, message) in [
        (
            quote!(
                struct P {
                    #[col(not_null)]
                    a: i64,
                }
            ),
            "`not_null` is for an `Option<T>` field",
        ),
        (
            quote!(
                struct P {
                    #[col(pk)]
                    a: Option<i64>,
                }
            ),
            "primary key `a` can't be an `Option`",
        ),
        (
            quote!(
                struct P {
                    #[col(identity)]
                    a: Option<i64>,
                }
            ),
            "identity column `a` can't be an `Option`",
        ),
        (
            quote!(
                struct P {
                    #[col(expr = "1", db_set)]
                    a: i64,
                }
            ),
            "`db_set` doesn't go with `expr`",
        ),
        (
            quote!(
                struct P {
                    #[col(generated = "1", default = "1")]
                    a: i64,
                }
            ),
            "`default` doesn't go with `generated`",
        ),
        (
            quote!(
                struct P {
                    #[col(identity, default = "1")]
                    a: i64,
                }
            ),
            "identity column `a` can't also have a `default`",
        ),
        (
            quote!(
                struct P {
                    #[col(pk, deprecated)]
                    a: i64,
                }
            ),
            "primary key `a` can't be `deprecated`",
        ),
        (
            quote!(
                struct P {
                    #[col(pk, pk)]
                    a: i64,
                }
            ),
            "`pk` is given twice",
        ),
        (
            quote!(
                struct P {
                    #[col(pk = "yes")]
                    a: i64,
                }
            ),
            "`pk` takes no value",
        ),
        (
            quote!(
                struct P {
                    #[col(sql = 5)]
                    a: i64,
                }
            ),
            "`sql` takes a string",
        ),
        (
            quote!(
                struct P {
                    #[col(sql = "")]
                    a: i64,
                }
            ),
            "`sql` can't be empty",
        ),
        (
            quote!(
                struct P {
                    a: i64,
                    #[col(name = "a")]
                    b: i64,
                }
            ),
            "two columns are named `a`: `a` and `b`",
        ),
        (
            quote!(
                struct P<T> {
                    a: T,
                }
            ),
            "a model can't be generic",
        ),
    ] {
        let e = one_error(quote!(), item);
        assert!(e.starts_with(message), "{e} should start with {message}");
    }
    let e = one_error(
        quote!(ordering = "a, -"),
        quote!(
            struct P {
                a: i64,
            }
        ),
    );
    assert!(e.starts_with("`ordering` lists columns"), "{e}");
}

// covers: R-0179
#[test]
fn help_defaults_to_the_doc_comment() {
    let ir = StructIr::parse(
        Kind::Model,
        quote!(),
        quote!(
            struct P {
                /// First line.
                ///
                ///  Second, indented.
                a: i64,
                /// Ignored for help.
                #[col(help = "explicit")]
                b: i64,
                c: i64,
            }
        ),
    )
    .unwrap();
    let def = parse(&ir).unwrap();
    assert_eq!(
        def.cols[0].comment.as_deref(),
        Some("First line.\n\n Second, indented.")
    );
    assert_eq!(def.cols[1].comment.as_deref(), Some("explicit"));
    assert_eq!(def.cols[2].comment, None);
}

// covers: R-0181, R-0170, R-0180, R-0168, R-0173
#[test]
fn each_column_kind_is_sent_read_and_returned_as_it_should_be() {
    let ir = StructIr::parse(
        Kind::Model,
        quote!(),
        quote!(
            struct P {
                #[col(pk, identity)]
                id: i64,
                plain: i64,
                #[col(db_set, default = "now()")]
                created: i64,
                #[col(generated = "plain * 2")]
                twice: i64,
                #[col(expr = "plain + 1")]
                next: i64,
                #[col(deprecated)]
                old: Option<i64>,
                #[col(auto_now)]
                touched: Option<i64>,
            }
        ),
    )
    .unwrap();
    let def = parse(&ir).unwrap();
    let names = |f: fn(&crate::model_core::ColDef) -> bool| -> Vec<String> {
        def.cols
            .iter()
            .filter(|c| f(c))
            .map(|c| c.field.to_string())
            .collect()
    };
    assert_eq!(names(|c| c.inserted()), ["plain", "touched"]);
    assert_eq!(names(|c| c.returned()), ["id", "created", "twice"]);
    assert_eq!(
        names(|c| c.read()),
        ["id", "plain", "created", "twice", "next", "touched"]
    );
    assert_eq!(
        names(|c| c.stored()),
        ["id", "plain", "created", "twice", "old", "touched"]
    );
    assert_eq!(
        names(|c| c.writable()),
        ["id", "plain", "created", "old", "touched"]
    );
    assert_eq!(names(|c| c.required()), ["plain"]);
}

// covers: R-0120
#[test]
fn reserved_words_work_because_names_are_quoted() {
    let out = expand(
        quote!(table = "select"),
        quote!(
            struct S {
                #[col(name = "order")]
                a: i64,
                #[col(name = "type")]
                b: i64,
            }
        ),
    );
    assert!(
        out.contains("INSERT INTO \\\"select\\\" (\\\"order\\\", \\\"type\\\")"),
        "{out}"
    );
}

// covers: T-0001, R-0120, R-0183, R-0168, R-0173
#[test]
fn every_result_column_has_its_own_name() {
    // S4-3: a read by name takes the first column of a name, so two result
    // columns of one name would give the second field the first's value.
    for (item, message) in [
        (
            quote!(
                struct P {
                    total: i64,
                    #[col(expr = "total * 2", name = "total")]
                    doubled: i64,
                }
            ),
            "two columns are named `total`: `total` and `doubled`",
        ),
        (
            quote!(
                struct P {
                    #[col(expr = "1", name = "x")]
                    x1: i64,
                    #[col(expr = "2", name = "x")]
                    x2: i64,
                }
            ),
            "two columns are named `x`: `x1` and `x2`",
        ),
        (
            quote!(
                struct P {
                    #[col(deprecated)]
                    old: Option<i64>,
                    #[col(name = "old")]
                    new: i64,
                }
            ),
            "two columns are named `old`: `old` and `new`",
        ),
    ] {
        let e = one_error(quote!(), item);
        assert!(e.starts_with(message), "{e} should start with {message}");
        assert!(e.contains("`expr` and `deprecated` ones included"), "{e}");
    }
}

// covers: T-0001, R-0367, R-0775, R-0161
#[test]
fn numeric_defaults_go_through_default_literal() {
    // S4-1: a number reaches any type that implements the hidden
    // DefaultLiteral, checked at compile time against what it holds.
    let out = expand(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "numeric(12,2)", default = "12.50")]
                price: Dec,
                #[col(default = "-3")]
                delta: Dec,
                #[col(default = "1e3")]
                big: i32,
            }
        ),
    );
    for v in [
        "price : < Dec as :: morm :: __private :: DefaultLiteral > :: decimal (\"12.5\")",
        "delta : < Dec as :: morm :: __private :: DefaultLiteral > :: int (true , 3u128)",
        "big : < i32 as :: morm :: __private :: DefaultLiteral > :: int (false , 1000u128)",
        "const _ : () = :: core :: assert ! (:: morm :: __private :: takes_decimal :: < Dec > \
         (2u32 , 1u32 , 3u32 , :: morm :: __private :: FloatFit { f32 : true , f64 : true }) , \
         \"`default = \\\"12.50\\\"` isn't held exactly by `price`'s type",
        "takes_int :: < Dec > (true , 3u128 , :: morm :: __private :: FloatFit { f32 : true , \
         f64 : true }) , \"`default = \\\"-3\\\"` doesn't fit `delta`'s type",
    ] {
        assert!(out.contains(v), "missing {v} in {out}");
    }
}

// covers: T-0001, R-0367, R-0775
#[test]
fn a_float_literal_is_checked_by_its_value() {
    // S4-11: whether the literal rounds to a finite float, not zero unless
    // it is, as Postgres's float4in and float8in decide. Each row is what
    // Postgres 18.6 and 17.11 did with the literal as a `real` and a
    // `double precision` default: stored, or refused as out of range.
    for (lit, f32, f64) in [
        ("1.5e-45", true, true),
        ("8e-46", true, true),
        ("7e-46", false, true),
        ("1e-46", false, true),
        ("340282346638528859811704183484516925440", true, true),
        ("3.4028235e38", true, true),
        ("340282356779733661637539395458142568448", false, true),
        ("-1e39", false, true),
        ("1e308", false, true),
        ("1.7e308", false, true),
        ("1.8e308", false, false),
        ("1e-320", false, true),
        ("2.5e-324", false, true),
        ("2.4e-324", false, false),
        ("0.0", true, true),
        ("-0", true, true),
    ] {
        let out = expand(
            quote!(),
            quote!(
                struct P {
                    #[col(default = #lit)]
                    x: f64,
                }
            ),
        );
        let fit = format!("FloatFit {{ f32 : {f32} , f64 : {f64} }}");
        assert!(out.contains(&fit), "{lit}: missing {fit} in {out}");
    }
}

// covers: T-0001, R-0181, R-0218, R-0212, R-0156
#[test]
fn fields_new_doesnt_take_use_their_types_default() {
    // S4-2: the call to Default names the field's type and why, so a type
    // without one is refused at the field.
    let out = expand(
        quote!(no_default),
        quote!(
            struct P {
                #[col(pk, identity)]
                id: i64,
                #[col(db_set, default = "now()")]
                created_at: Stamp,
                #[col(deprecated)]
                old: Stamp,
                name: String,
            }
        ),
    );
    for v in [
        "id : < i64 as :: morm :: __private :: DefaultForUnsent > :: unsent ()",
        "created_at : < Stamp as :: morm :: __private :: DefaultForUnsent > :: unsent ()",
        "old : < Stamp as :: morm :: __private :: DefaultForUnsent > :: unsent ()",
        "pub fn new (name : String) -> Self",
    ] {
        assert!(out.contains(v), "missing {v} in {out}");
    }
    let out = expand(
        quote!(),
        quote!(
            struct P {
                name: Stamp,
            }
        ),
    );
    assert!(
        out.contains(
            "name : < Stamp as :: morm :: __private :: DefaultForModel > :: model_default ()"
        ),
        "{out}"
    );
}

// covers: T-0001, R-0166, R-0367, R-0218, R-0212, R-0223
#[test]
fn or_default_takes_its_inner_types_nullability_and_defaults() {
    // S4-5: OrDefault<T> is T for nullability, and its Default state sends
    // nothing.
    let ir = StructIr::parse(
        Kind::Model,
        quote!(),
        quote!(
            struct P {
                #[col(default = "now()")]
                a: morm::OrDefault<Option<i64>>,
                #[col(not_null, default = "now()")]
                b: OrDefault<Option<i64>>,
                #[col(default = "gen_random_uuid()")]
                c: OrDefault<String>,
                e: String,
            }
        ),
    )
    .unwrap();
    let def = parse(&ir).unwrap();
    let nullable: Vec<bool> = def.cols.iter().map(|c| c.nullable()).collect();
    assert_eq!(nullable, [true, false, false, false]);
    let required: Vec<bool> = def.cols.iter().map(|c| c.required()).collect();
    assert_eq!(required, [false, false, false, true]);
    let out = crate::attribute(
        Kind::Model,
        quote!(),
        quote!(
            struct P {
                #[col(default = "now()")]
                a: OrDefault<Option<i64>>,
                #[col(default = "gen_random_uuid()")]
                c: OrDefault<String>,
                e: String,
            }
        ),
    )
    .to_string();
    for v in [
        "a : :: morm :: OrDefault :: Default",
        "c : :: morm :: OrDefault :: Default",
        "pub fn new (e : String) -> Self",
        "nullable : true",
    ] {
        assert!(out.contains(v), "missing {v} in {out}");
    }
    // Without the wrapper, the same default is refused (R-0367).
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(default = "gen_random_uuid()")]
                c: String,
            }
        ),
    );
    assert!(e.contains("or as `morm::OrDefault<T>`"), "{e}");
}

// covers: T-0001, R-1300
#[test]
fn a_write_only_field_is_refused() {
    // A model reads every field, and a WriteOnly has no reader: it's for
    // views. Wrapped in Option or OrDefault too.
    for ty in [
        quote!(WriteOnly<String>),
        quote!(morm::WriteOnly<Option<String>>),
        quote!(Option<WriteOnly<String>>),
        quote!(OrDefault<WriteOnly<i64>>),
    ] {
        let e = one_error(
            quote!(),
            quote!(
                struct P {
                    #[col(pk)]
                    id: i64,
                    hash: #ty,
                }
            ),
        );
        assert!(e.starts_with("`hash` is a `morm::WriteOnly`"), "{e}");
        assert!(e.contains("belongs in a view"), "{e}");
        assert!(e.contains("`read_hide`"), "{e}");
    }
}

// covers: T-0001, R-0775
#[test]
fn numeric_scales_are_read_from_sql() {
    use Stores::{AsWritten, Numeric, Unread};
    // Every spelling Postgres 17.11 and 18.6 took for numeric(12,2), and
    // each type modifier form they read as 2 (S4-11).
    for sql in [
        "numeric(12,2)",
        "NUMERIC ( 12 , 2 )",
        "decimal(12,2)",
        "dec(12,2)",
        "DEC(12,2)",
        "\"numeric\"(12,2)",
        "pg_catalog.numeric(12,2)",
        "\"pg_catalog\".numeric(12,2)",
        "\"pg_catalog\".\"numeric\"(12,2)",
        "pg_catalog.\"numeric\"(12,2)",
        "pg_catalog . numeric (12,2)",
        "numeric/*x /* nested */ y*/(12,2)",
        "numeric -- a comment\n(12,2)",
        "U&\"numeric\"(12,2)",
        "U&\"\\006eumeric\"(12,2)",
        "U&\"!006eumeric\" UESCAPE '!'(12,2)",
        "numeric('12','2')",
        "numeric(12, ' 2 ')",
        "numeric(12,' +2')",
        "numeric(12,E'2')",
        "numeric(12,E'\\x32')",
        "numeric(12,$q$2$q$)",
        "numeric(12,$$2$$)",
        "numeric(12,0x2)",
        "numeric(12,0o2)",
        "numeric(12,0b10)",
        "numeric(1_2,2)",
        "numeric(12,'0x2')",
        "numeric(012,02)",
        "numeric(12, - -2)",
    ] {
        assert_eq!(stores(sql), Numeric(2), "{sql}");
    }
    for (sql, read) in [
        ("decimal(6,3)", Numeric(3)),
        ("numeric(4)", Numeric(0)),
        ("dec(5)", Numeric(0)),
        ("numeric(5,-2)", Numeric(-2)),
        ("numeric(12,'-2')", Numeric(-2)),
        ("numeric(3,5)", Numeric(5)),
        ("numeric(12,'1_0')", Numeric(10)),
        // No scale, an array, or not numeric: Postgres keeps the literal.
        ("numeric", AsWritten),
        ("dec", AsWritten),
        ("pg_catalog.numeric", AsWritten),
        ("numeric(12,2)[]", AsWritten),
        ("numeric(12,2) array", AsWritten),
        ("numeric(12,2) ARRAY[3]", AsWritten),
        ("numerics(12,2)", AsWritten),
        ("\"NUMERIC\"(12,2)", AsWritten),
        ("\"decimal\"(12,2)", AsWritten),
        ("pg_catalog.decimal(12,2)", AsWritten),
        ("float8", AsWritten),
        ("float(1)", AsWritten),
        ("int8", AsWritten),
        // A numeric whose modifiers morm can't read.
        ("numeric(a,2)", Unread(Family::Numeric)),
        ("numeric(12.0,2)", Unread(Family::Numeric)),
        ("numeric(12,+2)", Unread(Family::Numeric)),
        ("numeric(12,2,1)", Unread(Family::Numeric)),
        ("numeric(12,U&'2')", Unread(Family::Numeric)),
        ("numeric(12,'2'\n'0')", Unread(Family::Numeric)),
        ("numeric(12,2", Unread(Family::Numeric)),
        ("numeric(12,2) not null", Unread(Family::Numeric)),
        ("numeric()", Unread(Family::Numeric)),
    ] {
        assert_eq!(stores(sql), read, "{sql}");
    }
    let n = |s: &str| match literal(s) {
        Some(Literal::Number(n)) => n,
        other => panic!("{s}: {other:?}"),
    };
    for (lit, scale, fits) in [
        ("1.005", 2, false),
        ("1.01", 2, true),
        ("1.500", 2, true),
        ("1.25e-1", 2, false),
        ("125e-3", 3, true),
        ("2.5", 0, false),
        ("3", 0, true),
        ("-0.001", 2, false),
        ("150", -2, false),
        ("200", -2, true),
        ("-1e3", -3, true),
        ("1.5e3", -2, true),
        ("0", -2, true),
        ("0.5", -1, false),
    ] {
        assert_eq!(fits_scale(&n(lit), scale), fits, "{lit} in scale {scale}");
    }
}

// covers: T-0001, R-0775, R-0161
#[test]
fn a_literal_default_past_the_scale_is_refused() {
    // Postgres rounds it on the way in (1.005 is stored as 1.01 in
    // numeric(12,2), and 150 as 200 in numeric(5,-2), on Postgres 18.6), so
    // the model's default wouldn't be what it stores.
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "numeric(12,2)", default = "1.005")]
                price: Cents,
            }
        ),
    );
    assert!(
        e.starts_with(
            "`default = \"1.005\"` on `price` doesn't fit `numeric(12,2)`, which keeps 2 \
             digits after the point, so Postgres would store it rounded"
        ),
        "{e}"
    );
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "numeric(5,-2)", default = "150")]
                n: Cents,
            }
        ),
    );
    assert!(e.contains("which keeps only multiples of 100"), "{e}");
    // An Option field is refused too: the default is still the column's.
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "decimal(6,3)", default = "0.0005")]
                n: Option<Cents>,
            }
        ),
    );
    assert!(e.contains("doesn't fit `decimal(6,3)`"), "{e}");
    // What fits is taken: trailing zeros, a scale that holds it, an
    // unconstrained numeric, a non-literal default, and another type.
    let out = expand(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "numeric(12,2)", default = "1.500")]
                a: Cents,
                #[col(sql = "numeric(5,-2)", default = "200")]
                b: Cents,
                #[col(sql = "numeric", default = "1.005")]
                c: Cents,
                #[col(sql = "numeric(12,2)", default = "round(1.005, 2)")]
                d: Option<Cents>,
                #[col(sql = "float8", default = "1.005")]
                e: f64,
            }
        ),
    );
    assert!(!out.contains("compile_error"), "{out}");
}

// covers: T-0001, R-0775
#[test]
fn text_lengths_are_read_from_sql() {
    use Stores::{AsWritten, Char, Unread, Varchar};
    // Every spelling Postgres 17.11 and 18.6 took for char(n) and
    // varchar(n) (S4-12).
    for (sql, read) in [
        ("char(3)", Char(3)),
        ("CHARACTER(3)", Char(3)),
        ("nchar(3)", Char(3)),
        ("national character(3)", Char(3)),
        ("national char(3)", Char(3)),
        ("national/**/char(2)", Char(2)),
        ("bpchar(3)", Char(3)),
        ("\"bpchar\"(3)", Char(3)),
        ("pg_catalog.bpchar(3)", Char(3)),
        ("\"pg_catalog\".bpchar(0x2)", Char(2)),
        ("bpchar(' 3')", Char(3)),
        ("char", Char(1)),
        ("character", Char(1)),
        ("nchar", Char(1)),
        ("varchar(3)", Varchar(3)),
        ("character varying(3)", Varchar(3)),
        ("character/**/varying(3)", Varchar(3)),
        ("char varying(3)", Varchar(3)),
        ("nchar varying(3)", Varchar(3)),
        ("national character varying(3)", Varchar(3)),
        ("\"varchar\"(3)", Varchar(3)),
        ("\"varchar\"('3')", Varchar(3)),
        ("pg_catalog.varchar(3)", Varchar(3)),
        ("varchar(1_0)", Varchar(10)),
        // No length, an array, or another type: Postgres keeps the string.
        ("varchar", AsWritten),
        ("character varying", AsWritten),
        ("bpchar", AsWritten),
        ("pg_catalog.bpchar", AsWritten),
        ("char(3)[]", AsWritten),
        ("varchar(3) array", AsWritten),
        ("\"char\"", AsWritten),
        ("pg_catalog.char", AsWritten),
        ("\"character\"(3)", AsWritten),
        ("text", AsWritten),
        ("citext", AsWritten),
        // A length morm can't read.
        ("varchar(n)", Unread(Family::Text)),
        ("char(3", Unread(Family::Text)),
        ("varchar(3) collate \"C\"", Unread(Family::Text)),
    ] {
        assert_eq!(stores(sql), read, "{sql}");
    }
}

// covers: T-0001, R-0775
#[test]
fn a_quoted_default_char_or_varchar_would_change_is_refused() {
    // On Postgres 18.6 and 17.11, char(3) stores 'a' as 'a  ' and 'abc   '
    // as 'abc', varchar(3) stores 'abc   ' as 'abc', and both refuse 'abcd'.
    let lit = |s: &str| literal(s).unwrap();
    let why = |sql: &str, s: &str| changed_on_the_way_in(sql, &lit(s));
    let pads = why("char(3)", "'a'").unwrap();
    assert!(
        pads.starts_with(
            "is 1 character, and `char(3)` pads it with spaces to 3, so Postgres \
             would store 'a  '"
        ),
        "{pads}"
    );
    assert!(
        why("char(3)", "'abc   '")
            .unwrap()
            .contains("would cut it to 3")
    );
    assert!(why("char", "'ab'").is_some(), "bare char is char(1)");
    assert!(why("character", "''").is_some());
    assert!(why("char(2)", "'it''s'").is_some());
    assert!(
        why("varchar(3)", "'abc   '")
            .unwrap()
            .contains("more than the 3")
    );
    assert!(why("national character varying(3)", "'abcd'").is_some());
    assert!(
        why("varchar(n)", "'a'")
            .unwrap()
            .contains("whose length morm can't read")
    );
    // Characters, not bytes, are counted, and what Postgres keeps passes.
    for (sql, s) in [
        ("char(3)", "'a  '"),
        ("char(3)", "'ééé'"),
        ("char(3)", "'   '"),
        ("char", "'a'"),
        ("varchar(3)", "'abc'"),
        ("varchar(3)", "'a'"),
        ("varchar(2)", "'é '"),
        ("varchar", "'abc   '"),
        ("bpchar", "'a  '"),
        ("text", "'a  '"),
        ("char(3)", "1"),
    ] {
        assert_eq!(why(sql, s), None, "{s} on {sql}");
    }
    // At the default, on any field, as the scale check is.
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "char(3)", default = "'a'")]
                code: Option<String>,
            }
        ),
    );
    assert!(
        e.starts_with("`default = \"'a'\"` on `code` is 1 character, and `char(3)` pads it"),
        "{e}"
    );
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "dec(12,2)", default = "1.005")]
                n: Option<Cents>,
            }
        ),
    );
    assert!(
        e.contains("doesn't fit `dec(12,2)`, which keeps 2 digits"),
        "{e}"
    );
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "numeric(12, x)", default = "1")]
                n: Option<Cents>,
            }
        ),
    );
    assert!(
        e.contains("whose precision and scale morm can't read"),
        "{e}"
    );
}

/// The fields of `Address`, as its macro hands them back.
fn address() -> TokenStream {
    quote!({
        /// The city.
        city: String,
        #[col(name = "zip", sql = "varchar(10)", was = "postcode")]
        code: Option<String>,
        #[col(default = "1")]
        floor: i32,
    })
}

// covers: T-0001, R-0169
#[test]
fn a_model_asks_each_set_for_its_fields() {
    let item = quote!(
        struct Order {
            #[col(pk)]
            id: i64,
            #[col(flatten)]
            shipping: shop::Address,
            #[col(flatten)]
            billing: shop::Address,
        }
    );
    let out = expand(quote!(table = "orders"), item.clone());
    assert!(
        out.starts_with(
            "shop :: Address ! { @ morm_flatten shipping [table = \"orders\"] struct Order"
        ),
        "{out}"
    );
    // Once a set has handed back its fields, the next is asked.
    let a = address();
    let out = expand(quote!(__flatten(shipping, #a), table = "orders"), item);
    assert!(
        out.starts_with("shop :: Address ! { @ morm_flatten billing [__flatten (shipping , {"),
        "{out}"
    );
}

// covers: T-0001, R-0169, R-0120, R-0214, R-0216, R-0218, R-0223
#[test]
fn a_flattened_set_is_expanded_inline_with_prefixed_names() {
    let a = address();
    let out = expand(
        quote!(__flatten(shipping, #a), __flatten(billing, #a)),
        quote!(
            struct Order {
                #[col(pk)]
                id: i64,
                #[col(flatten)]
                shipping: Address,
                #[col(flatten)]
                billing: Address,
            }
        ),
    );
    let has = |s: &str| assert!(out.contains(s), "missing {s} in {out}");
    has("struct Order { id : i64 , shipping : Address , billing : Address , }");
    has(
        "\"INSERT INTO \\\"order\\\" (\\\"id\\\", \\\"shipping_city\\\", \\\"shipping_zip\\\", \
         \\\"shipping_floor\\\", \\\"billing_city\\\", \\\"billing_zip\\\", \\\"billing_floor\\\")",
    );
    // Each column its own marker, in a module for its field (proof 8).
    has("pub mod shipping {");
    has(
        "pub city : :: morm :: Column < Order , < Address as :: morm :: __private :: FlatColumn < 0usize > > :: Ty , __morm_Order :: shipping :: city >",
    );
    has("pub billing : __OrderColumns_billing");
    has("Column :: new (\"billing_zip\" ,");
    // The set is built through its constructor, read in order.
    has("shipping : Address :: __morm_new (row . try_get (1usize)");
    has("billing : Address :: __morm_new (row . try_get (\"billing_city\")");
    // The literal default, and the metadata's names.
    has(
        "< < Address as :: morm :: __private :: FlatColumn < 2usize > > :: Ty as :: morm :: __private :: DefaultLiteral > :: int (false , 1u128)",
    );
    has("name : \"shipping_zip\" , field : \"shipping.code\"");
    has("was : & [\"billing_postcode\"]");
    has("comment : :: core :: option :: Option :: Some (\"The city.\")");
    // A set with a column only new can fill is an argument whole.
    has("pub fn new (id : i64 , shipping : Address , billing : Address) -> Self");
    has(". field (\"shipping\" , & self . shipping)");
}

// covers: T-0001, R-0169, R-0121, R-0122, R-0128
#[test]
fn flattened_names_are_checked_like_any_other() {
    let a = address();
    let long = format_ident(&"s".repeat(60));
    let city = quote!({ city: String, });
    for (args, item, message) in [
        (
            quote!(__flatten(#long, #city)),
            quote!(
                struct P {
                    #[col(flatten)]
                    #long: Address,
                }
            ),
            "column name `ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss_city` is 65 bytes",
        ),
        (
            quote!(__flatten(Ship, #a)),
            quote!(
                struct P {
                    #[col(flatten)]
                    Ship: Address,
                }
            ),
            "the flattened field's prefix `Ship` has an uppercase letter",
        ),
        (
            quote!(__flatten(s, #a)),
            quote!(
                struct P {
                    #[col(flatten, name = "Ship")]
                    s: Address,
                }
            ),
            "the flattened field's prefix `Ship` has an uppercase letter",
        ),
        (
            quote!(__flatten(shipping, #a)),
            quote!(
                struct P {
                    ship_city: String,
                    #[col(flatten, name = "ship")]
                    shipping: Address,
                }
            ),
            "two columns are named `ship_city`: `ship_city` and `shipping.city`",
        ),
        (
            quote!(__flatten(shipping, #a)),
            quote!(
                struct P {
                    shipping_city: String,
                    #[col(flatten)]
                    shipping: Address,
                }
            ),
            "two columns are named `shipping_city`: `shipping_city` and `shipping.city`",
        ),
        (
            quote!(__flatten(shipping, #a)),
            quote!(
                struct P {
                    #[col(flatten, sql = "text")]
                    shipping: Address,
                }
            ),
            "`flatten` takes only `name` and `was` beside it",
        ),
        (
            quote!(__flatten(shipping, #a)),
            quote!(
                struct P {
                    #[col(flatten, keep_case)]
                    shipping: Address,
                }
            ),
            "`flatten` takes only `name` and `was` beside it",
        ),
        (
            quote!(),
            quote!(
                struct P {
                    #[col(flatten)]
                    shipping: Option<Address>,
                }
            ),
            "`flatten` takes a `#[morm::columns]` struct",
        ),
        (
            quote!(__flatten(shipping, { #[col(pk)] city: String, })),
            quote!(
                struct P {
                    #[col(flatten)]
                    shipping: Address,
                }
            ),
            "a `#[morm::columns]` set's field takes only `sql`, `default`",
        ),
    ] {
        let all = errors(args, item);
        assert!(
            all.iter().any(|e| e.starts_with(message)),
            "{all:?} should hold {message}"
        );
    }
    // The 63-byte check counts the prefix: 63 fits, 64 doesn't.
    let fits = format_ident(&"s".repeat(58));
    assert!(
        errors(
            quote!(__flatten(#fits, #city)),
            quote!(
                struct P {
                    #[col(flatten)]
                    #fits: Address,
                }
            )
        )
        .is_empty()
    );
    let over = format_ident(&"s".repeat(59));
    let e = errors(
        quote!(__flatten(#over, #city)),
        quote!(
            struct P {
                #[col(flatten)]
                #over: Address,
            }
        ),
    );
    assert!(
        e[0].contains("is 64 bytes, over Postgres's 63-byte limit"),
        "{e:?}"
    );
    assert!(e[0].contains("flattens the set's column `city`"), "{e:?}");
    // A field marked flatten whose set handed nothing back.
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(flatten)]
                shipping: Address,
            }
        ),
    );
    assert!(
        e.contains("is `Address` a `#[morm::columns]` struct?"),
        "{e}"
    );
}

// covers: T-0001, R-0169, R-0183, R-0185
#[test]
fn a_flattened_field_takes_a_prefix_and_its_old_one() {
    // S4-14 (b): `name` beside `flatten` is the columns' prefix, and `was`
    // the prefix they had, so renaming the field can be a rename.
    let a = address();
    let out = expand(
        quote!(__flatten(ship_to, #a)),
        quote!(
            struct Order {
                #[col(pk)]
                id: i64,
                #[col(flatten, was = "shipping")]
                ship_to: Address,
            }
        ),
    );
    let has = |out: &str, s: &str| assert!(out.contains(s), "missing {s} in {out}");
    has(&out, "name : \"ship_to_city\" , field : \"ship_to.city\"");
    // Each column's old name under the old prefix, and the set's own `was`
    // under both prefixes.
    has(
        &out,
        "name : \"ship_to_city\" , field : \"ship_to.city\" , sql_type",
    );
    has(&out, "was : & [\"shipping_city\"]");
    has(
        &out,
        "was : & [\"ship_to_postcode\" , \"shipping_postcode\" , \"shipping_zip\"]",
    );
    has(&out, "was : & [\"shipping_floor\"]");
    // F and the Rust paths keep the field's name; the columns take the
    // prefix.
    let out = expand(
        quote!(__flatten(shipping, #a)),
        quote!(
            struct Order {
                #[col(pk)]
                id: i64,
                #[col(flatten, name = "ship")]
                shipping: Address,
            }
        ),
    );
    has(&out, "Column :: new (\"ship_city\" ,");
    has(&out, "name : \"ship_zip\" , field : \"shipping.code\"");
    has(&out, "was : & [\"ship_postcode\"]");
    has(&out, "pub shipping : __OrderColumns_shipping");
    has(&out, "row . try_get (\"ship_city\")");
    // The old prefix through the length check; it may have uppercase
    // letters, as any old name may.
    let long = "s".repeat(60);
    let e = errors(
        quote!(__flatten(shipping, #a)),
        quote!(
            struct P {
                #[col(flatten, was = #long)]
                shipping: Address,
            }
        ),
    );
    assert!(e.iter().any(|e| e.contains("is 65 bytes")), "{e:?}");
    assert!(
        errors(
            quote!(__flatten(shipping, #a)),
            quote!(
                struct P {
                    #[col(flatten, was = "Shipping")]
                    shipping: Address,
                }
            ),
        )
        .is_empty()
    );
    // The prefix through the 63-byte check, on its own and with a column.
    let e = errors(
        quote!(__flatten(s, #a)),
        quote!(
            struct P {
                #[col(flatten, name = #long)]
                s: Address,
            }
        ),
    );
    assert!(e.iter().any(|e| e.contains("is 65 bytes")), "{e:?}");
    let e = one_error(
        quote!(__flatten(s, #a)),
        quote!(
            struct P {
                #[col(flatten, name = "")]
                s: Address,
            }
        ),
    );
    assert!(e.contains("`name` can't be empty"), "{e}");
}

fn format_ident(s: &str) -> proc_macro2::Ident {
    proc_macro2::Ident::new(s, proc_macro2::Span::call_site())
}

// covers: T-0001, R-0169
#[test]
fn a_column_set_writes_its_macro_and_constructor() {
    let out = crate::column_set(
        quote!(),
        quote!(
            pub struct Address {
                /// The city.
                pub city: String,
                #[col(sql = "varchar(10)")]
                pub zip: Option<String>,
            }
        ),
        "s1",
    )
    .to_string();
    let has = |s: &str| assert!(out.contains(s), "missing {s} in {out}");
    has(
        "pub struct Address { # [doc = r\" The city.\"] pub city : String , pub zip : Option < String > , }",
    );
    has("impl :: morm :: __private :: FlatColumn < 0usize > for Address { type Ty = String ; }");
    has(
        "impl :: morm :: __private :: FlatColumn < 1usize > for Address { type Ty = Option < String > ; }",
    );
    has(
        "pub fn __morm_new (city : String , zip : Option < String >) -> Self { Address { city , zip } }",
    );
    has(
        "macro_rules ! __morm_columns_Address_s1 { (@ morm_flatten $ field : ident [$ ($ args : tt) *] $ ($ item : tt) *) => { # [:: morm :: model (__flatten ($ field , { # [doc = r\" The city.\"] city : String , # [col (sql = \"varchar(10)\")] zip : Option < String > , }) , $ ($ args) *)] $ ($ item) * } ; }",
    );
    has("pub use __morm_columns_Address_s1 as Address ;");
    has("impl :: core :: fmt :: Debug for Address");
    has("impl :: morm :: __private :: serde :: Serialize for Address");
    for (args, item, message) in [
        (
            quote!(table = "x"),
            quote!(
                struct A {
                    a: i64,
                }
            ),
            "#[morm::columns] takes no arguments",
        ),
        (
            quote!(),
            quote!(
                struct A<T> {
                    a: T,
                }
            ),
            "a column set can't be generic",
        ),
        (
            quote!(),
            quote!(
                struct A {}
            ),
            "a column set needs at least one column",
        ),
        (
            quote!(),
            quote!(
                struct A {
                    #[col(expr = "1")]
                    a: i64,
                }
            ),
            "a `#[morm::columns]` set's field takes only",
        ),
        (
            quote!(),
            quote!(
                struct A {
                    #[col(name = "Zip")]
                    a: i64,
                }
            ),
            "column name `Zip` has an uppercase letter",
        ),
        (
            quote!(),
            quote!(
                struct A {
                    a: i64,
                    #[col(name = "a")]
                    b: i64,
                }
            ),
            "two columns of the set are named `a`",
        ),
    ] {
        let out = crate::column_set(args, item, "s1").to_string();
        assert!(out.contains(message), "{out} should hold {message}");
    }
    // Two sets of one name in one crate get different macro names.
    assert_ne!(crate::salt("a.rs:1:1"), crate::salt("b.rs:1:1"));
    assert_eq!(crate::salt("a.rs:1:1").len(), 16);
}
