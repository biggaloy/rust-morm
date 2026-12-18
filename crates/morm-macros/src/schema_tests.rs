//! Unit tests of step 06's expansion: bases, indexes, keys and names.

use proc_macro2::TokenStream;
use quote::quote;

use crate::ir::{Kind, StructIr};
use crate::model_core::parse;
use crate::schema;

/// The messages `#[model]` refuses `args` and `item` with, through the whole
/// attribute, bases included.
fn errors(args: TokenStream, item: TokenStream) -> Vec<String> {
    let out = crate::attribute(Kind::Model, args, item).to_string();
    out.split("compile_error ! {")
        .skip(1)
        .map(|s| {
            let s = s.trim_start();
            let end = s.find("\" }").unwrap_or(s.len());
            s[1..end].replace("\\\"", "\"").replace("\\\\", "\\")
        })
        .collect()
}

fn schema_of(args: TokenStream, item: TokenStream) -> schema::SchemaDef {
    let ir = StructIr::parse(Kind::Model, args, item).unwrap();
    let def = parse(&ir).unwrap();
    schema::parse(&ir, &def).unwrap()
}

// covers: R-0224
#[test]
fn generic_structs_and_unknown_columns_are_refused() {
    let e = errors(
        quote!(),
        quote!(
            struct P<T> {
                a: T,
            }
        ),
    );
    assert!(
        e.iter().any(|m| m.starts_with("a model can't be generic")),
        "{e:?}"
    );
    let e = errors(
        quote!(
            ordering = "-nope",
            indexes(index(cols = "a", include = "zz"))
        ),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                a: i32,
            }
        ),
    );
    assert!(
        e.iter().any(|m| m.contains("`ordering` names `nope`")),
        "{e:?}"
    );
    assert!(
        e.iter().any(|m| m.contains("`include` names `zz`")),
        "{e:?}"
    );
}

// covers: R-0330, R-0313, R-0327, R-0221
#[test]
fn explicit_names_are_used_as_written() {
    let s = schema_of(
        quote!(indexes(
            index(name = "My_Index", cols = "a"),
            index(expr = "lower(b)", unique),
            index(cols = "a, b", unique, name = "ab_key"),
        )),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                a: i32,
                b: String,
            }
        ),
    );
    let names: Vec<&str> = s.indexes.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["My_Index", "__UNQ_p_lower_b__", "ab_key"]);
    let parts: Vec<&str> = s.indexes.iter().map(|i| i.part.as_str()).collect();
    assert_eq!(parts, ["My_Index", "lower_b", "ab_key"]);
    assert_eq!(s.indexes[1].conflict(), "((lower(b)))");
    assert!(s.indexes[2].is_constraint());
    assert!(
        !s.indexes[1].is_constraint(),
        "an expression is an index only"
    );
    // A key whose UK name isn't a Rust name is refused.
    let e = errors(
        quote!(indexes(index(name = "has-dash", cols = "a", unique))),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                a: i32,
            }
        ),
    );
    assert!(e.iter().any(|m| m.contains("`UK.has-dash`")), "{e:?}");
    // A deferrable unique key is no upsert target: no UK constant.
    let out = crate::attribute(
        Kind::Model,
        quote!(),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                #[col(unique, deferrable)]
                a: i32,
            }
        ),
    )
    .to_string();
    assert!(
        out.contains("pub const UK : __PKeys = __PKeys { pkey : :: morm :: Key :: new () , }"),
        "{out}"
    );
}

// covers: R-0142, R-0141, R-0148
#[test]
fn bases_are_called_back_and_checked() {
    // A model with a base first asks the base's macro for its fields.
    let out = crate::attribute(
        Kind::Model,
        quote!(base = Tenanted),
        quote!(
            struct P {
                a: i32,
            }
        ),
    )
    .to_string();
    assert!(
        out.starts_with("Tenanted ! { @ morm_base model [base = Tenanted]"),
        "{out}"
    );
    let out = crate::attribute(
        Kind::Model,
        quote!(base = "common"),
        quote!(
            struct P {
                a: i32,
            }
        ),
    )
    .to_string();
    assert!(
        out.starts_with(":: morm :: __private :: bases :: Common ! { @ morm_base model"),
        "{out}"
    );
    // Its fields come back in front, typed through the base.
    let out = crate::attribute(
        Kind::Model,
        quote!(
            __base_fields({ #[col(pk)] pub id: i64, } { ordering = "id" }),
            base = B
        ),
        quote!(
            struct P {
                a: i32,
            }
        ),
    )
    .to_string();
    assert!(
        out.contains(
            "pub id : < B as :: morm :: __private :: BaseField < 0usize > > :: Ty , a : i32"
        ),
        "{out}"
    );
    assert!(out.contains("ORDER BY \\\"id\\\""), "{out}");
    let e = errors(
        quote!(__base_fields({ pub a: i64, } {}), base = B),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                a: i32,
            }
        ),
    );
    assert!(
        e[0].starts_with("`a` is a field of the base `B` too"),
        "{e:?}"
    );
    let e = errors(
        quote!(base = "nope"),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
            }
        ),
    );
    assert!(e[0].starts_with("`base` takes \"common\""), "{e:?}");
    // `bare` adds nothing.
    assert!(
        errors(
            quote!(base = "bare"),
            quote!(
                struct P {
                    #[col(pk)]
                    id: i64,
                }
            )
        )
        .is_empty()
    );
    // A base's own refusals.
    let out = crate::bases::base(
        quote!(table = "x"),
        quote!(
            struct B<T> {
                a: Vec<T>,
                #[col(colour)]
                b: i32,
            }
        ),
        "0",
    )
    .to_string();
    for m in [
        "#[morm::base] takes `base`, `indexes` and `ordering`",
        "a base can't be generic",
        "#[col] doesn't take this argument",
    ] {
        assert!(out.contains(m), "missing {m} in {out}");
    }
    // S6-6: a base flattens a set where it's written, asking the set for its
    // fields, then carries them to its models with its own.
    let item = quote!(
        struct B {
            #[col(flatten)]
            ship: shop::Address,
        }
    );
    let out = crate::bases::base(quote!(), item.clone(), "0").to_string();
    assert!(
        out.starts_with("shop :: Address ! { @ morm_flatten base ship [] struct B"),
        "{out}"
    );
    let out =
        crate::bases::base(quote!(__flatten(ship, { pub city: String, })), item, "0").to_string();
    for m in [
        "impl :: morm :: __private :: BaseField < 0usize > for B { type Ty = shop :: Address ; }",
        "{ # [col (flatten)] ship : shop :: Address , } { __flatten (ship , { pub city : String , }) }",
    ] {
        assert!(out.contains(m), "missing {m} in {out}");
    }
}

// covers: R-0316, R-0164, R-0165
#[test]
fn field_shortcuts_make_their_objects() {
    let s = schema_of(
        quote!(),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                #[col(unique, deferrable = "initially deferred")]
                a: i32,
                #[col(index = "hash, btree")]
                b: i32,
                #[col(index(using = "brin", name = "b_brin"))]
                c: i32,
                #[col(index(unique, filter = "c > 0"))]
                d: i32,
            }
        ),
    );
    let names: Vec<&str> = s.indexes.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "__UNQ_p_a__",
            "__IDX_p_b_hash__",
            "__IDX_p_b_btree__",
            "b_brin",
            "__UNQ_p_d__"
        ]
    );
    assert!(s.indexes[0].is_constraint());
    assert!(
        !s.indexes[4].is_constraint(),
        "a partial unique key is an index"
    );
}
