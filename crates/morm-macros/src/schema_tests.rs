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

// covers: R-0330, R-0327, T-0004
#[test]
fn postgres_own_names_are_computed_as_postgres_cuts_them() {
    // As Postgres 18.6 and 17.11 named them: a table's key, an identity's
    // and a `serial` column's sequence, cut a byte at a time from the longer
    // part, never inside a character.
    let long = "a_table_with_a_rather_long_name_for_testing_names_too_and_more";
    let e = "é".repeat(29) + "_t";
    for (name1, name2, label, want) in [
        ("inv", None, "pkey", "inv_pkey".to_owned()),
        ("inv", Some("id"), "seq", "inv_id_seq".to_owned()),
        (
            long,
            None,
            "pkey",
            "a_table_with_a_rather_long_name_for_testing_names_too_and__pkey".to_owned(),
        ),
        (
            long,
            Some("id"),
            "seq",
            "a_table_with_a_rather_long_name_for_testing_names_too_an_id_seq".to_owned(),
        ),
        (
            long,
            Some("a_column_with_a_long_name_too"),
            "seq",
            "a_table_with_a_rather_long_na_a_column_with_a_long_name_too_seq".to_owned(),
        ),
        // S6-13: Postgres 18's NOT NULL names, as 18.6 gives them
        // (`tests/schema.rs` checks the same names on the server).
        (
            long,
            Some("created_at_of_the_row"),
            "not_null",
            "a_table_with_a_rather_long_name__created_at_of_the_row_not_null".to_owned(),
        ),
        (
            long,
            Some("small_number_column"),
            "not_null",
            "a_table_with_a_rather_long_name_fo_small_number_column_not_null".to_owned(),
        ),
        (
            long,
            Some("id"),
            "not_null",
            "a_table_with_a_rather_long_name_for_testing_names_t_id_not_null".to_owned(),
        ),
        (&e, None, "pkey", "é".repeat(29) + "_pkey"),
        (&e, Some("id"), "seq", "é".repeat(28) + "_id_seq"),
    ] {
        assert_eq!(schema::pg_object_name(name1, name2, label), want);
    }
}

// covers: R-0330, T-0030
#[test]
fn an_explicit_name_postgres_already_holds_is_refused() {
    let e = errors(
        quote!(
            table = "inv",
            indexes(
                index(cols = "x", name = "inv"),
                index(cols = "y", name = "inv_pkey"),
                index(cols = "z", name = "inv_id_seq"),
                index(cols = "w", name = "inv_s_seq"),
                index(cols = "v", name = "inv_t_seq"),
            )
        ),
        quote!(
            struct P {
                #[col(pk, identity)]
                id: i64,
                #[col(sql = "serial")]
                s: i32,
                #[col(check = "x > 0", check_name = "inv_pkey")]
                x: i32,
                // A CHECK may share a relation's name: Postgres keeps
                // constraint names apart from relations, other than the
                // key's.
                #[col(check = "y > 0", check_name = "inv_id_seq")]
                y: i32,
                z: i32,
                w: i32,
                // S13-24: a quoted `"bigserial"` has a sequence too.
                #[col(sql = "\"bigserial\"")]
                t: i64,
                v: i32,
            }
        ),
    );
    for (name, held) in [
        ("inv", "the table `inv` itself"),
        ("inv_pkey", "table `inv`'s primary key"),
        ("inv_id_seq", "`id`'s sequence in table `inv`"),
        ("inv_s_seq", "`s`'s sequence in table `inv`"),
        ("inv_t_seq", "`t`'s sequence in table `inv`"),
    ] {
        let want = format!("is named `{name}`, which Postgres already gives {held}, so it would");
        assert!(e.iter().any(|m| m.contains(&want)), "{want}: {e:?}");
    }
    assert!(
        e.iter()
            .any(|m| m.starts_with("`#[col(check)]` on `x` is named `inv_pkey`")),
        "{e:?}"
    );
    // `y`'s CHECK isn't refused for the sequence's name, only, as any two
    // of the model's objects are, for sharing one with the index on `z`.
    assert!(
        e.iter()
            .any(|m| m.starts_with("the name `inv_id_seq` is used twice in this model")),
        "{e:?}"
    );
    assert_eq!(e.len(), 7, "{e:?}");
}

// covers: R-0330, T-0030
#[test]
fn postgres_18_not_null_names_are_refused_for_constraints() {
    let e = errors(
        quote!(
            table = "nn",
            checks(constraint = "nn_a_not_null", sql = "a > 0"),
            indexes(index(cols = "d", unique, name = "nn_id_not_null"),)
        ),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                #[col(not_null, default = "1")]
                a: Option<i32>,
                // A nullable column has no NOT NULL constraint, and an
                // index isn't a constraint.
                #[col(check = "b > 0", check_name = "nn_b_not_null")]
                b: Option<i32>,
                #[col(index(name = "nn_c_not_null"))]
                c: Option<i32>,
                d: Option<i32>,
            }
        ),
    );
    for (name, held) in [
        (
            "nn_a_not_null",
            "`a`'s NOT NULL constraint in table `nn` (on Postgres 18)",
        ),
        (
            "nn_id_not_null",
            "`id`'s NOT NULL constraint in table `nn` (on Postgres 18)",
        ),
    ] {
        let want = format!("is named `{name}`, which Postgres already gives {held}, so it would");
        assert!(e.iter().any(|m| m.contains(&want)), "{want}: {e:?}");
    }
    assert_eq!(e.len(), 2, "{e:?}");
}

// covers: R-0137, R-0158, R-0167, R-1297, R-0330
#[test]
fn foreign_keys_and_checks_take_explicit_names() {
    let s = schema_of(
        quote!(
            table = "orders",
            checks(constraint = "orders_total_check", sql = "total > 0"),
            checks(name = "plain", sql = "total < 100")
        ),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                #[col(fk = User::id, fk_name = "orders_user_id_fkey")]
                user_id: i64,
                #[col(check = "price >= 0", check_name = "orders_price_check")]
                price: i32,
                total: i32,
            }
        ),
    );
    assert_eq!(s.fks[0].name, "orders_user_id_fkey");
    let names: Vec<&str> = s.checks.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "orders_price_check",
            "orders_total_check",
            "__CHK_orders_plain__"
        ]
    );
    let long = "x".repeat(64);
    let e = errors(
        quote!(checks(name = "a", constraint = "b", sql = "true")),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                #[col(fk = User::id, fk_name = #long)]
                user_id: i64,
                #[col(check_name = "lonely")]
                a: i32,
                #[col(fk_name = "no_fk")]
                b: i32,
                #[col(check = "c > 0", check_name = "same")]
                c: i32,
                #[col(check = "d > 0", check_name = "same")]
                d: i32,
            }
        ),
    );
    for m in [
        "foreign key name `xxxx",
        "`check_name` on `a` goes with `check`",
        "`fk_name` on `b` goes with `fk`",
        "a table CHECK takes `name`, which morm makes",
        "the name `same` is used twice in this model, by `#[col(check)]` on `c` and by \
         `#[col(check)]` on `d`",
    ] {
        assert!(e.iter().any(|x| x.starts_with(m)), "missing {m}: {e:?}");
    }
}

// covers: R-0221
#[test]
fn every_primary_key_is_uk_pkey() {
    let out = crate::attribute(
        Kind::Model,
        quote!(),
        quote!(
            struct P {
                #[col(pk)]
                a: i64,
                #[col(pk)]
                b: i64,
            }
        ),
    )
    .to_string();
    assert!(
        out.contains("pub const UK : __PKeys = __PKeys { pkey : :: morm :: Key :: new () , }"),
        "{out}"
    );
    assert!(
        out.contains("const CONFLICT : & 'static str = \"(\\\"a\\\", \\\"b\\\")\" ;"),
        "{out}"
    );
    // A unique key whose name part is `pkey` would be `UK.pkey` too.
    let e = errors(
        quote!(),
        quote!(
            struct P {
                #[col(pk)]
                id: i64,
                #[col(unique)]
                pkey: i64,
            }
        ),
    );
    assert!(
        e.iter().any(|m| m.starts_with(
            "`#[col(unique)]` on `pkey` and the primary key are both the unique key `UK.pkey`"
        )),
        "{e:?}"
    );
    // With no key, `pkey` is free.
    assert!(
        errors(
            quote!(),
            quote!(
                struct P {
                    #[col(unique)]
                    pkey: i64,
                }
            )
        )
        .is_empty()
    );
}

// covers: R-0167, R-0224
#[test]
fn column_types_are_compared_as_postgres_names_them() {
    use crate::sql_type::canonical_type as c;
    for (sql, want) in [
        ("bigint", "int8"),
        ("BIGSERIAL", "int8"),
        ("pg_catalog.\"int8\"", "int8"),
        ("int", "int4"),
        ("serial", "int4"),
        ("smallint", "int2"),
        ("numeric(10, 2)", "numeric"),
        ("decimal", "numeric"),
        ("character varying(20)", "varchar"),
        ("char(3)", "bpchar"),
        ("\"char\"", "\"char\""),
        ("timestamp(3) with time zone", "timestamptz"),
        ("timestamp", "timestamp"),
        ("double precision", "float8"),
        ("float(10)", "float4"),
        ("float(30)", "float8"),
        ("float", "float8"),
        ("integer[]", "int4[]"),
        ("int4 array", "int4[]"),
        ("_int4", "int4[]"),
        ("text[][]", "text[][]"),
        ("UUID", "uuid"),
        ("citext", "citext"),
        ("MyDomain", "mydomain"),
        // S6-12: a quoted name Postgres would give unquoted is that name.
        ("\"email_d\"", "email_d"),
        ("\"email_d\"[]", "email_d[]"),
        ("\"Email_D\"", "\"Email_D\""),
        ("\"integer\"", "\"integer\""),
        ("\"my type\"", "\"my type\""),
        // S13-24: a quoted `"serial"` and its kin, as Postgres reads them.
        ("\"serial\"", "int4"),
        ("\"bigserial\"", "int8"),
        ("\"serial2\"", "int2"),
        ("\"SERIAL\"", "\"SERIAL\""),
    ] {
        assert_eq!(c(sql), want, "{sql}");
    }
    assert_eq!(c("\"email_d\""), c("email_d"));
    assert_eq!(c("\"email_d\""), c("EMAIL_D"));
}

// covers: R-0167
#[test]
fn only_built_in_types_are_known_to_the_foreign_key_check() {
    use crate::sql_type::{canonical_type as c, is_known_type};
    for sql in [
        "bigint",
        "int4[]",
        "\"char\"",
        "character varying(5)",
        "float",
        "_text",
    ] {
        assert!(is_known_type(&c(sql)), "{sql}");
    }
    for sql in [
        "email_d",
        "\"email_d\"",
        "citext",
        "public.email_d",
        "hstore[]",
        "\"integer\"",
    ] {
        assert!(!is_known_type(&c(sql)), "{sql}");
    }
}
