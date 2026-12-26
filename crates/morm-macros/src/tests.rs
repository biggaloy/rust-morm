//! Unit tests of `#[model]`'s output and refusals (T-0001).

use proc_macro2::TokenStream;
use quote::quote;

use crate::attribute;
use crate::ir::{Kind, StructIr};
use crate::model_core::{
    Literal, Number, changed_on_the_way_in, fits_scale, literal, non_decimal_number, parse,
    quote_ident, snake_case,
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
        "impl :: morm :: HasPk for Order { const __GET",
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
        "s : < String as :: morm :: __private :: DefaultText > :: text (\"x\")",
        "b : < bool as :: morm :: __private :: DefaultBool > :: boolean (true)",
        "o : :: core :: option :: Option :: None",
    ] {
        assert!(out.contains(v), "missing {v} in {out}");
    }
    // Question 7: with no `sql`, the column the field's type maps to must
    // keep the text as written.
    assert!(
        out.contains(
            ":: morm :: __private :: keeps_text (< String as :: morm :: SqlType > :: CAST)"
        ),
        "{out}"
    );
    // Every field has a value, so new takes none.
    assert!(out.contains("pub fn new () -> Self"), "{out}");
}

// covers: R-0166, R-0168, R-0170, R-0163, R-0173
#[test]
fn contradictory_options_are_refused() {
    // `not_null` on a type not written as `Option<..>` is a const assertion
    // now, since an alias may hide an `Option` (S5-23):
    // `ui/fail/model_option_alias_nullability.rs`.
    for (item, message) in [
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
        ":: morm :: __private :: takes_decimal :: < Dec > \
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
    use Stores::{Float4, Float8, Numeric, NumericAny, Other, Unread};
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
        // No scale: Postgres keeps the number.
        ("numeric", NumericAny),
        ("dec", NumericAny),
        ("pg_catalog.numeric", NumericAny),
        // An array, or not numeric.
        ("numeric(12,2)[]", Other),
        ("numeric(12,2) array", Other),
        ("numeric(12,2) ARRAY[3]", Other),
        ("numerics(12,2)", Other),
        ("\"NUMERIC\"(12,2)", Other),
        ("\"decimal\"(12,2)", Other),
        ("pg_catalog.decimal(12,2)", Other),
        ("float8", Float8),
        ("float(1)", Float4),
        ("int8", Other),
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
    use Stores::{Char, KeepsText, Other, Unread, Varchar};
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
        // No length: Postgres keeps the string (S4-16).
        ("varchar", KeepsText),
        ("character varying", KeepsText),
        ("bpchar", KeepsText),
        ("pg_catalog.bpchar", KeepsText),
        // An array, or another type.
        ("char(3)[]", Other),
        ("varchar(3) array", Other),
        ("\"char\"", Other),
        ("pg_catalog.char", Other),
        ("\"character\"(3)", Other),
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
            .contains("a text type whose length, or what follows it, morm can't read")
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

// covers: T-0001, R-0775, R-0367
#[test]
fn float_and_text_types_are_read_from_sql() {
    use Stores::{Float4, Float8, KeepsText, Other, Unread};
    // What Postgres 18.6 and 17.11 made of each spelling: `real`, `double
    // precision`, the types that keep text as written (S4-16, S4-17), and
    // the spellings each refused, which morm needn't read.
    for (sql, read) in [
        ("real", Float4),
        ("REAL", Float4),
        ("float4", Float4),
        ("\"float4\"", Float4),
        ("pg_catalog.float4", Float4),
        ("pg_catalog.\"float4\"", Float4),
        ("\"pg_catalog\".float4", Float4),
        ("float(1)", Float4),
        ("float(24)", Float4),
        ("float(1_0)", Float4),
        ("float", Float8),
        ("float(25)", Float8),
        ("float(53)", Float8),
        ("float(0x19)", Float8),
        ("FLOAT ( 30 )", Float8),
        ("double precision", Float8),
        ("double /*x*/ precision", Float8),
        ("float8", Float8),
        ("Float8", Float8),
        ("\"float8\"", Float8),
        ("pg_catalog.float8", Float8),
        ("U&\"float8\"", Float8),
        // Refused by Postgres, or an array.
        ("\"real\"", Other),
        ("pg_catalog.real", Other),
        ("\"float\"", Other),
        ("pg_catalog.float", Other),
        ("\"double precision\"", Other),
        ("double", Other),
        ("float8[]", Other),
        ("real[]", Other),
        ("double precision array", Other),
        ("float(25)[]", Other),
        ("float(0)", Unread(Family::Float)),
        ("float(54)", Unread(Family::Float)),
        ("float('25')", Unread(Family::Float)),
        ("float(-1)", Unread(Family::Float)),
        ("float8(3)", Unread(Family::Float)),
        ("real not null", Unread(Family::Float)),
        // Text kept as written.
        ("text", KeepsText),
        ("TEXT", KeepsText),
        ("\"text\"", KeepsText),
        ("pg_catalog.text", KeepsText),
        ("\"pg_catalog\".\"text\"", KeepsText),
        ("json", KeepsText),
        ("\"json\"", KeepsText),
        ("pg_catalog.json", KeepsText),
        ("citext", KeepsText),
        ("\"citext\"", KeepsText),
        ("public.citext", KeepsText),
        ("ext.\"citext\"", KeepsText),
        ("varchar", KeepsText),
        ("\"varchar\"", KeepsText),
        ("pg_catalog.varchar", KeepsText),
        ("national character varying", KeepsText),
        ("bpchar", KeepsText),
        ("\"bpchar\"", KeepsText),
        // Text Postgres reads as a value of its own type first, or an
        // array.
        ("jsonb", Other),
        ("pg_catalog.jsonb", Other),
        ("hstore", Other),
        ("\"char\"", Other),
        ("pg_catalog.char", Other),
        ("code3", Other),
        ("public.code3", Other),
        ("ltree", Other),
        ("xml", Other),
        ("\"Text\"", Other),
        ("pg_catalog.citext_x", Other),
        ("text[]", Other),
        ("json array", Other),
        ("text(3)", Unread(Family::Text)),
        ("json(2)", Unread(Family::Text)),
        ("text collate \"C\"", Unread(Family::Text)),
    ] {
        assert_eq!(stores(sql), read, "{sql}");
    }
}

// covers: T-0001, R-0775
#[test]
fn a_literal_of_the_other_kind_is_refused() {
    // Question 6 (b): a bare number on a text column, or a quoted literal
    // on a `numeric` column, whatever the field. On Postgres 18.6 and
    // 17.11, `text default 1.50` stores '1.50', `char(3) default 1` stores
    // '1  ', and `numeric(12,2) default '1.005'` stores 1.01.
    let lit = |s: &str| literal(s).unwrap();
    let why = |sql: &str, s: &str| changed_on_the_way_in(sql, &lit(s));
    for sql in [
        "text",
        "citext",
        "json",
        "varchar",
        "bpchar",
        "char(3)",
        "char",
        "varchar(5)",
        "character varying(5)",
        "varchar(n)",
    ] {
        let e = why(sql, "1.50").unwrap_or_default();
        assert!(
            e.starts_with(&format!("is a bare number on `{sql}`, a text column")),
            "{sql}: {e}"
        );
        // S4-23: the reason holds on `json` too, where Postgres 18.6 and
        // 17.11 refuse `default 1` at `CREATE TABLE`.
        assert!(
            e.contains(
                "where Postgres turns the number into text by its own rules, or refuses it \
                 (as `json` does)"
            ),
            "{sql}: {e}"
        );
    }
    for sql in ["numeric", "numeric(12,2)", "dec(4)", "numeric(12, x)"] {
        let e = why(sql, "'1.005'").unwrap_or_default();
        assert!(
            e.starts_with(&format!(
                "is a quoted string on `{sql}`, a `numeric` column"
            )),
            "{sql}: {e}"
        );
    }
    // Each kind on its own column, booleans, and other types are left to
    // the other checks.
    for (sql, s) in [
        ("numeric", "1.005"),
        ("text", "'1.50'"),
        ("text", "true"),
        ("float8", "0.5"),
        ("int4", "1"),
        ("jsonb", "1.50"),
        ("jsonb", "'{}'"),
        ("float8", "'0.5'"),
    ] {
        assert_eq!(why(sql, s), None, "{s} on {sql}");
    }
    // At the default, on an `Option` field too.
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "varchar(5)", default = "1")]
                code: Option<Code>,
            }
        ),
    );
    assert!(
        e.starts_with("`default = \"1\"` on `code` is a bare number on `varchar(5)`"),
        "{e}"
    );
    let e = one_error(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "numeric(12,2)", default = "'1.005'")]
                price: Option<Cents>,
            }
        ),
    );
    assert!(
        e.starts_with("`default = \"'1.005'\"` on `price` is a quoted string on `numeric(12,2)`"),
        "{e}"
    );
}

// covers: T-0001, R-0775, R-0367, T-0011
#[test]
fn a_quoted_default_is_read_only_where_postgres_keeps_text() {
    // S4-16 (a): on Postgres 18.6 and 17.11, `jsonb default '{"b":1,
    // "a":2}'` stores `{"a": 2, "b": 1}`, `"char" default 'ab'` stores `a`,
    // `hstore default 'a=>1, b=>x'` stores `"a"=>"1", "b"=>"x"`, and a
    // domain over char(3) stores 'a' as 'a  ', so a quoted default there is
    // a non-literal one (R-0367).
    for (sql, d) in [
        ("jsonb", r#"'{"b":1,  "a":2}'"#),
        ("\"char\"", "'ab'"),
        ("hstore", "'a=>1, b=>x'"),
        ("code3", "'a'"),
        ("public.code3", "'abc'"),
        ("float8", "'0.5'"),
        ("text[]", "'{a}'"),
    ] {
        let e = one_error(
            quote!(),
            quote!(
                struct P {
                    #[col(sql = #sql, default = #d)]
                    s: String,
                }
            ),
        );
        assert!(
            e.starts_with(&format!(
                "`default = \"{d}\"` on `s` is a quoted string on `{sql}`, a type Postgres \
                 may rewrite text of on the way in"
            )),
            "{sql}: {e}"
        );
        assert!(e.contains("or add `no_default` to the model"), "{e}");
        // Each way out compiles, and none of them reads the string.
        let out = expand(
            quote!(),
            quote!(
                struct P {
                    #[col(sql = #sql, default = #d)]
                    a: Option<String>,
                    #[col(sql = #sql, not_null, default = #d)]
                    b: Option<String>,
                    #[col(sql = #sql, default = #d)]
                    c: morm::OrDefault<String>,
                    #[col(sql = #sql, db_set, default = #d)]
                    e: String,
                }
            ),
        );
        assert!(!out.contains("compile_error"), "{sql}: {out}");
        assert!(!out.contains("DefaultText"), "{sql}: {out}");
        assert!(!out.contains("keeps_text"), "{sql}: {out}");
        let out = expand(
            quote!(no_default),
            quote!(
                struct P {
                    #[col(sql = #sql, default = #d)]
                    s: String,
                }
            ),
        );
        assert!(
            out.contains("pub fn new (s : String) -> Self"),
            "{sql}: {out}"
        );
    }
    // Where Postgres keeps the text, or with no `sql`, the string is read.
    let out = expand(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "text", default = "'a  '")]
                a: String,
                #[col(sql = "citext", default = "'AbC'")]
                b: String,
                #[col(sql = "json", default = r#"'{"b":1,  "a":2}'"#)]
                c: String,
                #[col(sql = "varchar", default = "'x  '")]
                d: String,
                #[col(sql = "bpchar", default = "'x  '")]
                e: String,
                #[col(sql = "char(3)", default = "'abc'")]
                f: String,
                #[col(sql = "varchar(5)", default = "'ab'")]
                g: String,
                #[col(default = "'z'")]
                h: String,
            }
        ),
    );
    for v in [
        "a : < String as :: morm :: __private :: DefaultText > :: text (\"a  \")",
        "b : < String as :: morm :: __private :: DefaultText > :: text (\"AbC\")",
        "c : < String as :: morm :: __private :: DefaultText > :: text (\"{\\\"b\\\":1,  \\\"a\\\":2}\")",
        "d : < String as :: morm :: __private :: DefaultText > :: text (\"x  \")",
        "e : < String as :: morm :: __private :: DefaultText > :: text (\"x  \")",
        "f : < String as :: morm :: __private :: DefaultText > :: text (\"abc\")",
        "g : < String as :: morm :: __private :: DefaultText > :: text (\"ab\")",
        "h : < String as :: morm :: __private :: DefaultText > :: text (\"z\")",
    ] {
        assert!(out.contains(v), "missing {v} in {out}");
    }
    assert!(out.contains("pub fn new () -> Self"), "{out}");
    // Question 7: only `h`, with no `sql`, has its inferred column checked.
    assert_eq!(out.matches("keeps_text").count(), 1, "{out}");
    // With no `sql`, the inferred column is checked only where `Default`
    // and `new` hold the string: the ways out don't read it.
    let out = expand(
        quote!(),
        quote!(
            struct P {
                #[col(default = "'{}'")]
                a: Option<String>,
                #[col(not_null, default = "'{}'")]
                b: Option<String>,
                #[col(default = "'{}'")]
                c: morm::OrDefault<String>,
                #[col(db_set, default = "'{}'")]
                e: String,
            }
        ),
    );
    assert!(!out.contains("compile_error"), "{out}");
    assert!(!out.contains("DefaultText"), "{out}");
    assert!(!out.contains("keeps_text"), "{out}");
}

// covers: T-0001, R-0367, R-0775
#[test]
fn a_float_on_the_other_floats_column_is_checked_by_both_roundings() {
    // S4-17: on Postgres 18.6 and 17.11, `float8 default 0.1` stores 0.1,
    // which isn't `0.1::real::float8`, and `float8 default 16777217` stores
    // 16777217, where an `f32` holds 16777216. The macro tells the field's
    // type whether the two roundings agree.
    let check = |sql: &str, ty: TokenStream, d: &str| {
        expand(
            quote!(),
            quote!(
                struct P {
                    #[col(sql = #sql, default = #d)]
                    x: #ty,
                }
            ),
        )
    };
    let call = |rounds: &str, ty: &str, same: bool| {
        format!(
            "rounds_as_column :: < {ty} > (:: morm :: __private :: Rounds :: {rounds} , {same})"
        )
    };
    // S4-25: a field that doesn't hold the literal rounds as its type's
    // `SqlType::CAST`, so its type needn't implement `DefaultLiteral`.
    let by_cast = |rounds: &str, ty: &str, same: bool| {
        format!(
            "cast_rounds_as_column (< {ty} as :: morm :: SqlType > :: CAST , :: morm :: __private \
             :: Rounds :: {rounds} , {same})"
        )
    };
    for sql in [
        "double precision",
        "float8",
        "float",
        "float(53)",
        "pg_catalog.\"float8\"",
    ] {
        let out = check(sql, quote!(f32), "0.1");
        assert!(out.contains(&call("ToF64", "f32", false)), "{sql}: {out}");
    }
    let out = check("double precision", quote!(f32), "0.1");
    assert!(
        out.contains(
            "`default = \\\"0.1\\\"` on `x`: the column is `double precision`, which holds it \
             as `0.1`, and a field that rounds to `f32` holds it as `0.10000000149011612`, so \
             the model's default wouldn't be what the database holds. Write the default as an \
             `f32` holds it, `default = \\\"0.10000000149011612\\\"`, or make the field `f64`"
        ),
        "{out}"
    );
    let out = check("float8", quote!(Float4), "16777217");
    assert!(out.contains(&call("ToF64", "Float4", false)), "{out}");
    assert!(out.contains("default = \\\"16777216\\\""), "{out}");
    // Where the two agree, or past f32's range, which the range check
    // refuses on an f32 field.
    for (d, same) in [
        ("0.5", true),
        ("16777216", true),
        ("0.10000000149011612", true),
        ("-2.25e3", true),
        ("0", true),
        ("0.3", false),
    ] {
        let out = check("float8", quote!(f32), d);
        assert!(out.contains(&call("ToF64", "f32", same)), "{d}: {out}");
    }
    // Past f32's range, they agree where the field holds the literal, which
    // its type decides: an `Option` behind an alias doesn't (S6-9).
    let out = check("float8", quote!(f32), "1e39");
    assert!(
        out.contains(
            "rounds_as_column :: < f32 > (:: morm :: __private :: Rounds :: ToF64 , (! { # \
             [allow (unused_imports)] use :: morm :: __private :: NotNullable as _ ; :: morm :: \
             __private :: Probe :: < f32 > :: NULLABLE }))"
        ),
        "{out}"
    );
    // A type that rounds to f64 on `real`: Postgres rounds to f32, and
    // refuses a number past its range.
    let out = check("real", quote!(Wide), "0.1");
    assert!(out.contains(&call("ToF32", "Wide", false)), "{out}");
    assert!(out.contains("make the field `f32`"), "{out}");
    let out = check("real", quote!(Wide), "1e39");
    assert!(out.contains(&call("ToF32", "Wide", false)), "{out}");
    assert!(out.contains("is past the range of `real`"), "{out}");
    let out = check("float4", quote!(Wide), "0.5");
    assert!(out.contains(&call("ToF32", "Wide", true)), "{out}");
    // No float column: no such check.
    assert!(!check("numeric", quote!(f64), "0.1").contains("rounds_as_column"));
    // S4-22: on every field, as the scale and length checks, through
    // `Option` and `OrDefault` to the type inside. Where the range check
    // doesn't run, a literal past `f32`'s range is refused here too.
    let opt = "< Option < f32 > as :: morm :: __private :: Wrapper > :: Inner";
    let or_opt = "< < morm :: OrDefault < Option < f32 > > as :: morm :: __private :: Wrapper > \
                  :: Inner as :: morm :: __private :: Wrapper > :: Inner";
    let or = "< morm :: OrDefault < f32 > as :: morm :: __private :: Wrapper > :: Inner";
    for (ty, inner) in [
        (quote!(Option<f32>), opt),
        (quote!(morm::OrDefault<Option<f32>>), or_opt),
        (quote!(morm::OrDefault<f32>), or),
    ] {
        for (d, same) in [
            ("0.1", false),
            ("0.5", true),
            ("1e39", false),
            ("1e-50", false),
        ] {
            let out = check("float8", ty.clone(), d);
            assert!(out.contains(&by_cast("ToF64", inner, same)), "{d}: {out}");
            assert!(!out.contains(":: rounds_as_column"), "{d}: {out}");
            assert!(!out.contains("takes_"), "{d}: {out}");
        }
        let out = check("double precision", ty.clone(), "1e39");
        assert!(
            out.contains("is past the range of `f32`, or so small it would be zero as one"),
            "{out}"
        );
        let out = check("real", ty.clone(), "1e39");
        assert!(
            out.contains(
                ":: core :: panic ! (\"`default = \\\"1e39\\\"` on `x` is past the range of `real`"
            ),
            "{out}"
        );
    }
    let out = expand(
        quote!(),
        quote!(
            struct P {
                #[col(sql = "float8", db_set, default = "0.1")]
                x: f32,
            }
        ),
    );
    assert!(out.contains(&by_cast("ToF64", "f32", false)), "{out}");
    assert!(!out.contains("takes_"), "{out}");
    assert!(!out.contains("DefaultLiteral"), "{out}");
    let out = expand(
        quote!(),
        quote!(
            struct P {
                #[col(default = "0.1")]
                x: f32,
            }
        ),
    );
    assert!(!out.contains("rounds_as_column"), "{out}");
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
            "shop :: Address ! { @ morm_flatten model shipping [table = \"orders\"] struct Order"
        ),
        "{out}"
    );
    // Once a set has handed back its fields, the next is asked.
    let a = address();
    let out = expand(quote!(__flatten(shipping, #a), table = "orders"), item);
    assert!(
        out.starts_with(
            "shop :: Address ! { @ morm_flatten model billing [__flatten (shipping , {"
        ),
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
    // Each flattened column is read through its decoder (step 05), by
    // position or by its prefixed name.
    has("shipping : Address :: __morm_new (:: morm :: __private :: Probe :: <");
    has("(row , 1usize , \"shipping_city\")");
    has("(row , \"billing_city\" , \"billing_city\")");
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
            "`flatten` takes only `name`, `was`, `groups` and `sudo` beside it",
        ),
        (
            quote!(__flatten(shipping, #a)),
            quote!(
                struct P {
                    #[col(flatten, keep_case)]
                    shipping: Address,
                }
            ),
            "`flatten` takes only `name`, `was`, `groups` and `sudo` beside it",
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
    has(&out, "(row , \"ship_city\" , \"ship_city\")");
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
        "macro_rules ! __morm_columns_Address_s1 { (@ morm_flatten $ kind : ident $ field : ident [$ ($ args : tt) *] $ ($ item : tt) *) => { # [:: morm :: $ kind (__flatten ($ field , { # [doc = r\" The city.\"] city : String , # [col (sql = \"varchar(10)\")] zip : Option < String > , }) , $ ($ args) *)] $ ($ item) * } ; }",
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
                    #[col(secret)]
                    a: String,
                }
            ),
            "a `#[morm::columns]` set's field can't be `secret`",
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

// covers: R-0201, R-0203, R-1131, R-1208
#[test]
fn an_integer_column_is_read_in_every_spelling() {
    use crate::sql_type::{IntCol, int_column};
    for (sql, col, list) in [
        ("smallint", IntCol::Int2, false),
        ("INT2", IntCol::Int2, false),
        ("integer", IntCol::Int4, false),
        ("int", IntCol::Int4, false),
        ("pg_catalog.int4", IntCol::Int4, false),
        ("\"int4\"", IntCol::Int4, false),
        ("BigInt", IntCol::Int8, false),
        ("pg_catalog.\"int8\"", IntCol::Int8, false),
        ("numeric", IntCol::NumericAny, false),
        ("decimal(20)", IntCol::Numeric { whole: 20 }, false),
        ("numeric ( 20 , 0 )", IntCol::Numeric { whole: 20 }, false),
        // S5-1: a scale above 0 stores fractions.
        ("numeric(12, 2)", IntCol::NumericScaled, false),
        ("numeric(12, 0)", IntCol::Numeric { whole: 12 }, false),
        ("numeric(1, 1)", IntCol::NumericScaled, false),
        ("dec('39')", IntCol::Numeric { whole: 39 }, false),
        ("numeric(10, -2)", IntCol::NumericRounds, false),
        ("numeric(2, 5)", IntCol::NumericRounds, false),
        ("numeric(p)", IntCol::NumericRounds, false),
        ("uuid", IntCol::Uuid, false),
        ("int8[]", IntCol::Int8, true),
        ("bigint array", IntCol::Int8, true),
        ("integer[3][]", IntCol::Int4, true),
        ("/* id */ bigint -- the key", IntCol::Int8, false),
        ("\"integer\"", IntCol::Other, false),
        ("text", IntCol::Other, false),
        ("int16", IntCol::Other, false),
        ("bigint not null", IntCol::Other, false),
        ("myschema.int8", IntCol::Other, false),
        // S13-18: an array's own `_` name is a list of its element, as
        // step 13's type check reads it.
        ("_int2", IntCol::Int2, true),
        ("_INT4", IntCol::Int4, true),
        ("pg_catalog._int4", IntCol::Int4, true),
        ("\"_int4\"", IntCol::Int4, true),
        ("_int8", IntCol::Int8, true),
        ("_numeric", IntCol::NumericAny, true),
        ("_numeric(20,0)", IntCol::Numeric { whole: 20 }, true),
        ("_numeric(12,2)", IntCol::NumericScaled, true),
        ("_uuid", IntCol::Uuid, true),
        ("\"_INT4\"", IntCol::Other, false),
        ("myschema._int4", IntCol::Other, false),
        ("_integer", IntCol::Other, false),
        ("_text", IntCol::Other, false),
        // S13-24: `serial` and its kin, bare or quoted in lower case, as
        // Postgres reads them; in capitals or after `pg_catalog.` they're
        // no type.
        ("serial", IntCol::Int4, false),
        ("SERIAL4", IntCol::Int4, false),
        ("\"serial\"", IntCol::Int4, false),
        ("\"serial4\"", IntCol::Int4, false),
        ("\"bigserial\"", IntCol::Int8, false),
        ("\"serial8\"", IntCol::Int8, false),
        ("\"smallserial\"", IntCol::Int2, false),
        ("\"serial2\"", IntCol::Int2, false),
        ("\"SERIAL\"", IntCol::Other, false),
        ("pg_catalog.serial", IntCol::Other, false),
        ("pg_catalog.\"serial\"", IntCol::Other, false),
    ] {
        assert_eq!(int_column(sql), (col, list), "{sql}");
    }
    assert!(IntCol::Int2.takes_identity() && IntCol::Int8.takes_identity());
    assert!(!IntCol::NumericAny.takes_identity() && !IntCol::Uuid.takes_identity());
}

// covers: R-0199, R-0201
#[test]
fn a_text_column_is_read_in_every_spelling() {
    use crate::sql_type::{TextCol, text_column};
    for (sql, col, list) in [
        ("text", TextCol::Text, false),
        ("varchar", TextCol::Text, false),
        ("VARCHAR(1)", TextCol::Text, false),
        ("character varying(10)", TextCol::Text, false),
        ("national char varying", TextCol::Text, false),
        ("pg_catalog.\"varchar\"(4)", TextCol::Text, false),
        ("text[]", TextCol::Text, true),
        // S5-3: a one-character bpchar, in each spelling.
        ("char", TextCol::Bpchar1, false),
        ("character", TextCol::Bpchar1, false),
        ("nchar", TextCol::Bpchar1, false),
        ("national character", TextCol::Bpchar1, false),
        ("char(1)", TextCol::Bpchar1, false),
        ("character('1')", TextCol::Bpchar1, false),
        ("bpchar(1)", TextCol::Bpchar1, false),
        ("pg_catalog.bpchar(1)", TextCol::Bpchar1, false),
        ("char[]", TextCol::Bpchar1, true),
        ("char(1) array", TextCol::Bpchar1, true),
        // Anything else: a longer or unbounded bpchar, citext, json, the
        // one-byte "char", and what morm can't read.
        ("bpchar", TextCol::Other, false),
        ("char(2)", TextCol::Other, false),
        ("\"char\"", TextCol::Other, false),
        ("pg_catalog.char", TextCol::Other, false),
        ("citext", TextCol::Other, false),
        ("json", TextCol::Other, false),
        ("int4", TextCol::Other, false),
        ("varchar(0)", TextCol::Other, false),
        ("varchar(n)", TextCol::Other, false),
        ("text collate \"C\"", TextCol::Other, false),
    ] {
        assert_eq!(text_column(sql), (col, list), "{sql}");
    }
}

// covers: R-0215
#[test]
fn bytea_is_read_in_every_spelling() {
    use crate::sql_type::is_bytea;
    for sql in [
        "bytea",
        "BYTEA",
        "\"bytea\"",
        "pg_catalog.bytea",
        "pg_catalog . \"bytea\"",
    ] {
        assert!(is_bytea(sql), "{sql}");
        // What fit reads to let a Vec<u8> on it compile (check 4).
        let tokens = crate::sql_type::column_tokens(sql).to_string();
        assert!(tokens.contains("bytea : true"), "{sql}: {tokens}");
    }
    for sql in ["bytea[]", "int2[]", "text", "public.bytea", "\"BYTEA\""] {
        assert!(!is_bytea(sql), "{sql}");
        let tokens = crate::sql_type::column_tokens(sql).to_string();
        assert!(tokens.contains("bytea : false"), "{sql}: {tokens}");
    }
}

// covers: R-0200, R-0763, T-0024
#[test]
fn usize_and_isize_are_refused_naming_the_field() {
    for (ty, machine) in [
        (quote!(usize), "usize"),
        (quote!(Option<isize>), "isize"),
        (quote!(Vec<usize>), "usize"),
        (quote!(core::primitive::usize), "usize"),
        (quote!(morm::OrDefault<isize>), "isize"),
    ] {
        let e = one_error(
            quote!(),
            quote!(
                struct S {
                    #[col(pk)]
                    id: i64,
                    n: #ty,
                }
            ),
        );
        assert!(
            e.starts_with(&format!(
                "`n` is an `{machine}`, whose size depends on the machine"
            )),
            "{e}"
        );
    }
}

// covers: R-1131, T-0237
#[test]
fn identity_with_an_sql_needs_one_of_three_types() {
    for sql in ["numeric(20,0)", "text", "uuid", "int8[]", "numeric"] {
        let e = one_error(
            quote!(),
            quote!(
                struct S {
                    #[col(pk, identity, sql = #sql)]
                    id: i64,
                }
            ),
        );
        assert_eq!(
            e,
            format!(
                "`identity` on `id` needs a `smallint`, `integer` or `bigint` column, the three \
                 types Postgres allows identity on, but its `sql` is `{sql}`"
            )
        );
    }
    for sql in ["smallint", "integer", "bigint", "int4", "int8", "int2"] {
        assert!(
            errors(
                quote!(),
                quote!(
                    struct S {
                        #[col(pk, identity, sql = #sql)]
                        id: i64,
                    }
                )
            )
            .is_empty(),
            "{sql}"
        );
    }
    // With no `sql`, a const assertion on the type's column.
    let out = expand(
        quote!(),
        quote!(
            struct S {
                #[col(pk, identity)]
                id: u64,
            }
        ),
    );
    assert!(
        out.contains(":: morm :: __private :: identity_column"),
        "{out}"
    );
}

// covers: R-0201, R-0202, R-0215, R-0925, T-0023
#[test]
fn step_05_writes_its_checks_readers_and_product_ref() {
    let out = expand(
        quote!(table = "t"),
        quote!(
            pub struct T {
                #[col(pk)]
                pub id: i64,
                #[col(sql = "bigint")]
                pub n: i32,
                pub name: String,
                pub blob: Option<Vec<u8>>,
            }
        ),
    );
    let has = |s: &str| assert!(out.contains(s), "missing {s} in {out}");
    // R-0201: an `sql` gets the fit assertion, naming the field.
    has(":: morm :: __private :: fit (");
    has(":: morm :: __private :: IntColumn :: Int8");
    has(":: morm :: __private :: TextColumn :: Other");
    has("list : false");
    has("bytea : false");
    has("`n: i32`'s column `bigint` is narrower than its Rust type");
    // The decoder is built against the column `sql` names.
    has(
        "Probe :: < i32 > :: read :: < _ , { :: morm :: __private :: col :: INT8 } > (row , \
         1usize , \"n\")",
    );
    has(
        "Probe :: < i64 > :: read :: < _ , { :: morm :: __private :: col :: OWN } > (row , \
         0usize , \"id\")",
    );
    has("use :: morm :: __private :: ReadFromSql as _ ;");
    // ProductRef<'r>, borrowing text and bytes.
    has("pub struct TRef < 'r >");
    has("pub name : & 'r str");
    has("pub blob : :: core :: option :: Option < & 'r [u8] >");
    has("pub fn from_row_named (row : & 'r :: morm :: __private :: tokio_postgres :: Row)");
    has("decoders : & :: morm :: Decoders < T >");
    has("impl :: morm :: __private :: serde :: Serialize for TRef < '_ >");
    // The range CHECK, by name, and a shape CHECK beside each.
    has("\"__CHK_t_n_range__\"");
    has("\"__CHK_t_n_shape__\"");
}

// covers: R-0367
// S6-17: a number in hex, octal or binary, or with `_`, which Postgres 16
// and later read and Postgres 15 doesn't, is told apart from a decimal one
// and from anything that isn't a number.
#[test]
fn non_decimal_numbers_are_told_apart() {
    for sql in [
        "0x186A0",
        "0X1f",
        "-0x10",
        "+0o17",
        "0O17",
        "0b101",
        "0B11",
        " 100_000 ",
        "1_0e4",
        "1_000.5",
        ".5_0",
    ] {
        assert!(non_decimal_number(sql), "{sql}");
    }
    for sql in [
        "100000", "-1", "1e10", "1.5E5", ".5", "0", "007", "0e5", "0x", "'0x10'", "now()", "x_1",
        "a_b()", "0x10 + 1", "true", "",
    ] {
        assert!(!non_decimal_number(sql), "{sql}");
    }
}
