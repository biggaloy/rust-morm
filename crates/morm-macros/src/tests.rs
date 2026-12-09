//! Unit tests of `#[model]`'s output and refusals (T-0001).

use proc_macro2::TokenStream;
use quote::quote;

use crate::attribute;
use crate::ir::{Kind, StructIr};
use crate::model_core::{Literal, Number, literal, parse, quote_ident, snake_case};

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
