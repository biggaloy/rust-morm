//! Step 05, type inference and decoding: the compile-time rules on a field's
//! Rust type and its column, and the borrowed `ProductRef<'r>`.
//!
//! - `usize` and `isize` are refused, naming the field (R-0200); through a
//!   type alias, they have no `SqlType`, so they don't compile either.
//! - An explicit `sql` can only widen an integer type (R-0201, R-0763), never
//!   onto a `numeric` with a scale above 0 (S5-1); a `char` sits only on
//!   `text`, `varchar` or a one-character `bpchar` (S5-3); and a list field
//!   needs an array `sql`, a single value one that isn't (S5-2). A const
//!   assertion reads the field's type through `morm::__private::Probe`, so it
//!   sees through a type alias, and names the field.
//! - `identity` needs a `smallint`, `integer` or `bigint` column (R-1131): an
//!   `sql` the macro reads, or a const assertion on the column the field's
//!   type maps to.
//! - `ProductRef<'r>` (R-0215, proof 6): the model with `String` read as
//!   `&'r str` and `Vec<u8>` on `bytea` as `&'r [u8]`, and `Option` of either
//!   as `Option` of the borrowed form, other types kept, decoded from a row
//!   with no allocation of its own.
//!
//! `model_core` takes this feature's two hooks (`expand::Feature`): the row
//! reader, [`read`], and the range and shape CHECKs, [`constraints`].

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::{GenericArgument, Ident, PathArguments, Type};

use crate::expand::{Feature, Reader};
use crate::ir::{Kind, StructIr};
use crate::model_core::{
    ColDef, ItemDef, Literal, ModelDef, Wrapper, default_value, parse, quote_ident,
};
use crate::sql_type::{IntCol, column_tokens, column_type, int_column, is_bytea};

/// The feature's entry in [`crate::expand::FEATURES`]. It reads the keys
/// `model_core` owns, through [`parse`], and gives `model_core` the row
/// reader and the range and shape CHECKs.
pub(crate) const FEATURE: Feature = Feature {
    name: "model types",
    kinds: &[Kind::Model],
    args: &[],
    col: &[],
    expand,
    constraints,
    reader: Some(Reader {
        read,
        scope: read_scope,
    }),
};

/// The type a field holds inside its wrapper: `T` of `OrDefault<T>`.
fn value_ty(col: &ColDef) -> TokenStream {
    let ty = &col.emit_ty;
    match col.wrapper {
        Wrapper::None => ty.to_token_stream(),
        Wrapper::OrDefault => quote!(<#ty as ::morm::__private::Wrapper>::Inner),
    }
}

/// `Probe::<T>::<item>` for the field's value type, with the fallback trait
/// in scope, as a block.
pub(crate) fn probe(col: &ColDef, item: &str) -> TokenStream {
    probe_ty(&value_ty(col), item)
}

/// `Probe::<ty>::<item>`, as [`probe`].
fn probe_ty(ty: &TokenStream, item: &str) -> TokenStream {
    let item = format_ident!("{item}");
    quote!({
        #[allow(unused_imports)]
        use ::morm::__private::NotRanged as _;
        ::morm::__private::Probe::<#ty>::#item
    })
}

/// Reads `col`'s field, of type `ty`, from the row at `at` (a position or a
/// name), through the decoder its type picks, built against the column its
/// `sql` names (R-0925, R-1302), or with `family`, for `from_row_as`, the
/// decoder for whichever column type in that column's family the row holds
/// (R-1103). `ReadFromSql` must be in scope: see [`read_scope`].
/// The column a field was built against, as `Read`'s const parameter.
pub(crate) fn read_code(col: &ColDef) -> TokenStream {
    match col.sql.as_deref() {
        Some(sql) => column_type(sql).read_code(),
        None => IntCol::Other.code(),
    }
}

pub(crate) fn read(col: &ColDef, ty: &TokenStream, at: &TokenStream, family: bool) -> TokenStream {
    let code = read_code(col);
    let name = &col.name;
    let how = if family {
        quote!(read_as)
    } else {
        quote!(read)
    };
    quote!(::morm::__private::Probe::<#ty>::#how::<_, { #code }>(row, #at, #name)?)
}

/// What a reader's body starts with, so [`read`] finds the `FromSql` path
/// for a type with no decoder of morm's own.
pub(crate) fn read_scope() -> TokenStream {
    quote!(
        #[allow(unused_imports)]
        use ::morm::__private::ReadFromSql as _;
    )
}

/// The column a field's `sql` names, or with none the column its type maps
/// to, as a `morm::__private::SqlColumn` expression; `KIND` must be the
/// field's kind.
fn column(col: &ColDef) -> TokenStream {
    match &col.sql {
        Some(sql) => column_tokens(sql),
        None => quote!(::morm::__private::own_column(KIND)),
    }
}

/// Each stored column's range CHECK and, for a list, its shape CHECK, for
/// `model_core`'s metadata (`Feature::constraints`).
fn constraints(def: &ModelDef) -> Vec<TokenStream> {
    def.cols
        .iter()
        .filter(|c| c.stored())
        .flat_map(|c| {
            [
                range_check(&def.table, c),
                shape_check(&def.table, c),
                enum_check(&def.table, c),
            ]
        })
        .collect()
}

/// `Some` CHECK named `name` with the text `TEXT` holds, or `None` when it's
/// empty, as an `Option<ConstraintMeta>` expression's tail.
fn some_check(name: &str) -> TokenStream {
    let p = quote!(::morm::__private);
    quote!(
        const LEN: usize = TEXT.text_len();
        const BYTES: &[u8] = &TEXT.text::<LEN>();
        if LEN == 0 {
            ::core::option::Option::None
        } else {
            ::core::option::Option::Some(#p::meta::ConstraintMeta {
                name: #name,
                kind: #p::meta::ConstraintKind::Check,
                definition: #p::utf8(BYTES),
            })
        }
    )
}

/// The shape CHECK a list field's array column needs,
/// `__CHK_{table}_{column}_shape__` (R-0190, S5-14): one dimension, and no
/// `NULL` element unless the element is an `Option`. Every list gets it,
/// whatever its `sql` spells, `_text` and a domain over an array included
/// (S5-16): a list on an `sql` that isn't an array is refused at compile
/// time, by R-0201 or by step 13. The one exception is a `Vec<u8>` on
/// `bytea`, with no `sql` or one naming it, where it isn't a list.
fn shape_check(table: &str, col: &ColDef) -> TokenStream {
    let ty = value_ty(col);
    let q = quote_ident(&col.name);
    let name = format!("__CHK_{table}_{}_shape__", col.name);
    let p = quote!(::morm::__private);
    let bytea = col.sql.as_deref().is_none_or(is_bytea);
    let array = quote!(!(#bytea && ::core::matches!(KIND, #p::Kind::Bytes)));
    let kind = probe(col, "KIND");
    let tail = some_check(&name);
    quote!({
        #[allow(unused_imports)]
        use #p::ListOf as _;
        const KIND: #p::Kind = #kind;
        const LIST: bool = #p::Probe::<#ty>::IS_LIST && #array;
        const TEXT: #p::CheckText =
            #p::shape_text(LIST, #p::Probe::<#ty>::NULL_ELEMS, #q);
        #tail
    })
}

/// A `TextEnum` field's CHECK, `__CHK_{table}_{column}_enum__` (R-1055),
/// listing its labels, which it reads through its type's
/// `morm::__private::TextEnumCheck`, as an `Option<ConstraintMeta>`
/// expression: `None` for any other type.
fn enum_check(table: &str, col: &ColDef) -> TokenStream {
    let ty = value_ty(col);
    let q = quote_ident(&col.name);
    let name = format!("__CHK_{table}_{}_enum__", col.name);
    let p = quote!(::morm::__private);
    let tail = some_check(&name);
    quote!({
        #[allow(unused_imports)]
        use #p::NotTextEnum as _;
        const TEXT: #p::CheckText = #p::enum_text(
            #p::Probe::<#ty>::ENUM_IN,
            #p::Probe::<#ty>::ENUM_LIST,
            #p::Probe::<#ty>::ENUM_OPTION,
            #q,
        );
        #tail
    })
}

/// The range CHECK a stored column needs, `__CHK_{table}_{column}_range__`,
/// as an `Option<ConstraintMeta>` expression (R-0190, R-0198, R-0199,
/// R-0202, and each element's for an integer or `char` list): `None` when
/// the column holds exactly its field's type.
fn range_check(table: &str, col: &ColDef) -> TokenStream {
    let kind = probe(col, "KIND");
    let column = column(col);
    let q = quote_ident(&col.name);
    let name = format!("__CHK_{table}_{}_range__", col.name);
    let p = quote!(::morm::__private);
    let tail = some_check(&name);
    quote!({
        const KIND: #p::Kind = #kind;
        const TEXT: #p::CheckText = #p::check_text(#p::check(KIND, #column), #q);
        #tail
    })
}

/// `usize` or `isize` anywhere in `ty`, as in `Option<usize>` or
/// `Vec<isize>`.
fn machine_sized(ty: &Type) -> Option<&Ident> {
    match ty {
        Type::Path(p) => {
            if let Some(q) = &p.qself
                && let Some(found) = machine_sized(&q.ty)
            {
                return Some(found);
            }
            for segment in &p.path.segments {
                if segment.ident == "usize" || segment.ident == "isize" {
                    return Some(&segment.ident);
                }
                if let PathArguments::AngleBracketed(args) = &segment.arguments {
                    for arg in &args.args {
                        if let GenericArgument::Type(inner) = arg
                            && let Some(found) = machine_sized(inner)
                        {
                            return Some(found);
                        }
                    }
                }
            }
            None
        }
        Type::Array(a) => machine_sized(&a.elem),
        Type::Slice(s) => machine_sized(&s.elem),
        Type::Reference(r) => machine_sized(&r.elem),
        Type::Group(g) => machine_sized(&g.elem),
        Type::Paren(p) => machine_sized(&p.elem),
        Type::Tuple(t) => t.elems.iter().find_map(machine_sized),
        _ => None,
    }
}

/// The compile-time rules on one column: errors the macro finds, and const
/// assertions for what only the type knows.
fn rules(col: &ColDef, errors: &mut Option<syn::Error>, out: &mut TokenStream) {
    let mut refuse = |span: Span, message: String| {
        let e = syn::Error::new(span, message);
        match errors {
            Some(all) => all.combine(e),
            None => *errors = Some(e),
        }
    };
    let field = &col.path;
    // R-0200.
    if let Some(machine) = machine_sized(&col.ty) {
        refuse(
            machine.span(),
            format!(
                "`{field}` is an `{machine}`, whose size depends on the machine, so a value \
                 could fit on one build and not another. Use a fixed-width type, such as \
                 `u32`, `u64` or `i64`"
            ),
        );
        return;
    }
    let column = col.sql.as_deref().map(int_column);
    // R-1131, with an `sql`: read here.
    if col.identity
        && let (Some(sql), Some((c, list))) = (&col.sql, column)
        && (list || !c.takes_identity())
    {
        refuse(
            col.ty_span,
            format!(
                "`identity` on `{field}` needs a `smallint`, `integer` or `bigint` column, the \
                 three types Postgres allows identity on, but its `sql` is `{sql}`"
            ),
        );
        return;
    }
    // R-1131, with no `sql`: the column the field's type maps to.
    if col.identity && col.sql.is_none() {
        let inferred = probe(col, "COLUMN");
        let message = format!(
            "`identity` on `{field}` needs a `smallint`, `integer` or `bigint` column, the \
             three types Postgres allows identity on, but `{field}`'s Rust type maps to \
             another: `u64`, `i128` and `u128` map to `numeric`. Use `i64`, `i32` or `i16`, \
             or a type that maps to one of the three"
        );
        out.extend(respan(
            quote!(
                const _: () = ::core::assert!(
                    ::morm::__private::identity_column(#inferred),
                    #message
                );
            ),
            col.ty_span,
        ));
    }
    // R-1208: a field's type is one morm can store, an `SqlType`, through a
    // type alias too, or the error names the field.
    out.extend(sql_type_check(col));
    // R-0186: `Decimal` and `morm::Numeric` need their precision stated.
    if col.sql.is_none() && col.expr.is_none() {
        let ty = value_ty(col);
        let written = written(&col.ty);
        let message = format!(
            "`{field}` is a `{written}`, whose `numeric` column needs its precision stated: write \
             an explicit `sql`, such as `#[col(sql = \"numeric(12, 2)\")]`, or \
             `sql = \"numeric\"` for any precision"
        )
        .replace('{', "{{")
        .replace('}', "}}");
        out.extend(respan(
            quote!(
                const _: () = {
                    #[allow(unused_imports)]
                    use ::morm::__private::NotDecimal as _;
                    if ::morm::__private::Probe::<#ty>::NEEDS_SQL {
                        ::core::panic!(#message)
                    }
                };
            ),
            col.ty_span,
        ));
    }
    // R-0201, R-0763, R-0199, S5-1 to S5-3, S5-6: the field's `sql` holds
    // its whole type, in the same shape; and then, R-1208, the type carries
    // the `sql`'s type without loss.
    if let Some(sql) = &col.sql {
        out.extend(sql_fits(
            field,
            &value_ty(col),
            &col.ty,
            sql,
            col.ty_span,
            false,
        ));
    }
}

/// Step 05's and step 13's checks of a field's `sql` against its type, as
/// const assertions at `span`: `field` names it, `ty` is the type the
/// column holds (inside any wrapper), `rust` the field's type as written.
/// `#[model]`'s and `#[view]`'s columns take them, and so does a
/// `PgComposite` field with `#[pg_composite(sql = "..")]` (S56-12), with
/// `composite` set: its `sql` describes an attribute that already exists and
/// its value is written as text, so a type whose text form the attribute
/// reads as another value is refused too, an integer on `uuid` and an `f32`
/// on `float8` (S56-15), and each message is worded for an attribute
/// (S56-16).
pub(crate) fn sql_fits(
    field: &str,
    ty: &TokenStream,
    rust: &Type,
    sql: &str,
    span: Span,
    composite: bool,
) -> TokenStream {
    let mut out = TokenStream::new();
    {
        let kind = probe_ty(ty, "KIND");
        let column = column_tokens(sql);
        let (carries, decimal) = carries_check(field, ty, rust, sql, span, composite);
        // R-1208: each message names the field, its Rust type as written and
        // the `sql`.
        let field = format!("{field}: {}", written(rust));
        // S56-16: an attribute's `sql` must be the type it was created with,
        // and leaving it out turns the check off, so a composite's remedy is
        // always the field's type, or the attribute itself.
        let must = "The `sql` must be the attribute's type as created";
        let composite_messages = [
            format!(
                "`{field}` is an integer type, so its attribute must be an integer type that \
                 holds every value of it, or `numeric`, but its `sql` is `{sql}`. {must}: \
                 change the field's type to one that carries it, or the attribute to one of \
                 those"
            ),
            format!(
                "`{field}`'s attribute `{sql}` doesn't hold every value of its Rust type: a \
                 negative scale rounds an integer with no error, a scale past the precision \
                 holds none, and morm can't read modifiers that aren't integers. {must}: \
                 change the attribute to an integer type or a `numeric(p)` with enough digits"
            ),
            format!(
                "`{field}`'s attribute `{sql}` has a scale above 0, so it holds fractions, such \
                 as `1.5`, that its integer Rust type can't hold. {must}: change the field's \
                 type to one that carries it, such as `Decimal` or `morm::Numeric`, or the \
                 attribute to an integer type or a `numeric(p)` with enough digits"
            ),
            format!(
                "`{field}`'s attribute `{sql}` is narrower than its Rust type: an attribute \
                 must hold every value of the type, so no value can fail at run time. {must}: \
                 change the field's type to one the attribute holds whole, such as `i32` on \
                 `int4`, or widen the attribute"
            ),
            format!(
                "`{field}` holds integers, but its `sql` is `{sql}`, a `uuid`: inside a \
                 composite an integer is written as decimal text, which `uuid` reads as hex digits, so a \
                 value is stored as another UUID with no error, or refused. {must}: change the \
                 field's type to `Uuid` (the `uuid` feature), or the attribute to `numeric`"
            ),
            format!(
                "`{field}` holds a single value, but its `sql` `{sql}` is an array. {must}: \
                 make the field a `Vec`, or change the attribute to a single value"
            ),
            format!(
                "`{field}` is a list, but its `sql` `{sql}` isn't an array. {must}: make the \
                 field a single value, or change the attribute to an array"
            ),
            format!(
                "`{field}` is a `Vec<u8>`, which morm maps to `bytea`, and a `PgComposite` \
                 field can't be one, since its text form inside a composite would be stored as \
                 other bytes. Use a list of `i16` for a `smallint[]` attribute, or keep the \
                 bytes in a `bytea` column of the table"
            ),
            format!(
                "`{field}` is a `Vec<u8>`, which morm maps to `bytea`, and a `PgComposite` \
                 field can't be one, since its text form inside a composite would be stored as \
                 other bytes. Use a list of `i16` for a `smallint[]` attribute, or keep the \
                 bytes in a `bytea` column of the table"
            ),
            format!(
                "`{field}` holds a `char`, so its attribute must hold one character: `text`, \
                 `varchar` or `char(1)`, but its `sql` is `{sql}`. {must}: change the field's \
                 type to `String`"
            ),
        ];
        // A literal format string: braces in the `sql` are doubled.
        let model_messages = [
            format!(
                "`{field}` is an integer type, so its column must be an integer column that \
                 holds every value of it, or `numeric` (and for `u128`, `uuid`), but its `sql` \
                 is `{sql}`. Write `sql` as one of those, or leave it out for the smallest \
                 column that holds the type"
            ),
            format!(
                "`{field}`'s column `{sql}` doesn't hold every value of its Rust type: a \
                 negative scale rounds an integer, a scale past the precision holds none, and \
                 morm can't read modifiers that aren't integers. Write `numeric(p)` with \
                 enough digits, or leave `sql` out"
            ),
            format!(
                "`{field}`'s column `{sql}` has a scale above 0, so it stores fractions, such \
                 as `1.5`, that its integer Rust type can't hold. Write `numeric(p)` or \
                 `numeric(p, 0)` with enough digits, or leave `sql` out for the smallest column \
                 that holds the type"
            ),
            format!(
                "`{field}`'s column `{sql}` is narrower than its Rust type: a column must hold \
                 every value of the type, so an explicit `sql` can only widen (`u32` on \
                 `numeric` compiles, `u64` on `bigint` doesn't), and no value can wrap or \
                 fail at run time. Write a column that holds the whole type, or leave `sql` \
                 out for the smallest one that does, or use a narrower Rust type"
            ),
            format!(
                "`{field}` sits on `uuid`, which only `u128` and `NonZeroU128` may: a `uuid` \
                 is 16 bytes, which they fill exactly, with no arithmetic in SQL. Use `u128`, \
                 or an integer column, or `numeric`"
            ),
            format!(
                "`{field}` holds a single value, but its `sql` `{sql}` is an array. Write the \
                 column's own type, or make the field a `Vec`"
            ),
            format!(
                "`{field}` is a list, but its `sql` `{sql}` isn't an array. Write an array \
                 type, such as `{sql}[]`, or make the field a single value"
            ),
            format!(
                "`{field}` is a `Vec<u8>`, which sits on `bytea`, or as a list of numbers on an \
                 integer array, but its `sql` `{sql}` is a single number. Write `bytea`, or an \
                 array such as `int2[]`"
            ),
            format!(
                "`{field}` is a `Vec<u8>`, which sits only on `bytea`, or as a list of numbers \
                 on an integer array such as `int2[]`, but its `sql` is `{sql}`, which is \
                 neither. An `sql` naming a domain doesn't say what the domain is over, so \
                 it's refused, as is every other type. Use `int2[]` (or Postgres's `_int2`) \
                 or `bytea`, or leave `sql` out for `bytea`"
            ),
            format!(
                "`{field}` holds a `char`, so its column must hold one character: `text` or \
                 `varchar` (morm adds a CHECK that it holds one), or `char(1)`, which holds \
                 exactly one, but its `sql` is `{sql}`. A longer `char(n)` pads a `char` with \
                 spaces, and no other type holds text as it's written. Write one of those, or \
                 leave `sql` out for `text`"
            ),
        ];
        let messages = if composite {
            composite_messages
        } else {
            model_messages
        }
        .map(|m| m.replace('{', "{{").replace('}', "}}"));
        let [
            not_int,
            rounds,
            fraction,
            narrower,
            uuid,
            scalar,
            list,
            bytes,
            not_bytea,
            text,
        ] = messages;
        let p = quote!(::morm::__private);
        // S56-15: inside a composite an integer is decimal text, which
        // `uuid` reads as hex, so `u128` on `uuid` is refused there too.
        let ok = if composite {
            quote!(#p::Fit::Ok if #p::int_on_uuid(#kind, #column) => ::core::panic!(#uuid),)
        } else {
            TokenStream::new()
        };
        out.extend(respan(
            quote!(
                const _: () = match #p::fit(#kind, #column) {
                    #ok
                    #p::Fit::Ok => #carries,
                    #p::Fit::NotInt => ::core::panic!(#not_int),
                    #p::Fit::Rounds => ::core::panic!(#rounds),
                    #p::Fit::Fraction => ::core::panic!(#fraction),
                    #p::Fit::Narrower => ::core::panic!(#narrower),
                    #p::Fit::NotOnUuid => ::core::panic!(#uuid),
                    #p::Fit::ScalarOnList => ::core::panic!(#scalar),
                    #p::Fit::ListOnScalar => ::core::panic!(#list),
                    #p::Fit::BytesOnScalar => ::core::panic!(#bytes),
                    #p::Fit::BytesNotBytea => ::core::panic!(#not_bytea),
                    #p::Fit::NotText => ::core::panic!(#text),
                };
            ),
            span,
        ));
        out.extend(decimal);
    }
    out
}

/// The Rust type as written, for a message: `Vec<f32>`, not `Vec < f32 >`.
fn written(ty: &Type) -> String {
    let mut s = ty.to_token_stream().to_string();
    for (from, to) in [
        (" < ", "<"),
        ("< ", "<"),
        (" >", ">"),
        (" :: ", "::"),
        (":: ", "::"),
        (" ,", ","),
        ("& ", "&"),
        ("' ", "'"),
        (" [", "["),
        ("[ ", "["),
        (" ]", "]"),
    ] {
        s = s.replace(from, to);
    }
    s
}

/// R-1208: a const assertion that the field's type implements `SqlType`,
/// through a trait of its own whose message names the field, so a type with
/// none, through a type alias too, is refused saying which field.
fn sql_type_check(col: &ColDef) -> TokenStream {
    let ty = value_ty(col);
    let field = &col.path;
    let written = written(&col.ty);
    let message = format!(
        "`{field}`'s type `{written}` isn't a type morm can store in a column: it doesn't \
         implement `morm::SqlType`"
    )
    .replace('{', "{{")
    .replace('}', "}}");
    let label = "this field's type has no `SqlType`";
    let note = "morm maps Rust's integers and floats, `bool`, `char`, the string types, \
                `Vec<u8>`, `Decimal`, `morm::Numeric`, the timestamp types, `Uuid`, \
                `serde_json::Value`, `IpAddr`, `morm::Range<T>` and lists of them; a type of \
                your own implements `morm::SqlType` to declare its cast, its carrier and the \
                column types it carries";
    respan(
        quote!(
            const _: () = {
                #[diagnostic::on_unimplemented(message = #message, label = #label, note = #note)]
                trait MormField {}
                impl<T: ::morm::SqlType + ?Sized> MormField for T {}
                const fn field<T: MormField + ?Sized>() {}
                field::<#ty>();
            };
        ),
        col.ty_span,
    )
}

/// R-1208's check of a field's `sql`, the `Fit::Ok` arm of step 05's
/// assertion: the field's type carries the column's type without loss, by
/// `SqlType::CARRIES`, or, on a type morm doesn't know, has a text form.
/// And R-0425's: `Decimal` on a `numeric` whose precision or scale is past
/// its 28 digits, a negative scale's digits counted with the precision's.
fn carries_check(
    field: &str,
    ty: &TokenStream,
    rust: &Type,
    sql: &str,
    span: Span,
    composite: bool,
) -> (TokenStream, TokenStream) {
    let written = written(rust);
    // S13-4: an `sql` is one column type; a constraint, a default or a
    // collation after it would be written into every cast.
    if !morm_core::cast::is_one_type(sql) {
        let message = if composite {
            format!(
                "`{field}`'s type `{written}` can't sit on its `sql` `{sql}`: that isn't one \
                 type. Write the attribute's type alone, as it was created, such as `text`, \
                 `varchar(5)[]` or `numeric(12,2)`; a constraint, a default or a collation \
                 isn't part of its type"
            )
        } else {
            format!(
                "`{field}`'s type `{written}` can't sit on its `sql` `{sql}`: that isn't one \
                 column type, and morm writes the `sql` into every cast as it is. Write the type \
                 alone, such as `text`, `varchar(5)[]` or `numeric(12,2)`; a constraint, a \
                 default or a collation isn't part of a column's type"
            )
        };
        let error = quote!({ ::core::compile_error!(#message) });
        return (respan(error, span), TokenStream::new());
    }
    let ct = column_type(sql);
    let key = ct.key();
    // S13-4: one of Postgres's own types that morm maps nothing to, whose
    // text input cuts or rounds, sits only on a type whose `SqlType` lists
    // it; any other type morm doesn't know takes a type with a text form.
    let refused = ct.refused_built_in();
    let unknown = !ct.known() && !refused;
    let p = quote!(::morm::__private);
    // The one-byte `"char"` keeps its quotes, so it isn't read as `char(1)`.
    let shown = if ct.element == "char" {
        key.replacen("char", "\"char\"", 1)
    } else {
        key.clone()
    };
    let why = if refused && composite {
        // S56-16: no `sql` the field could take instead; the attribute
        // changes, or nothing in morm holds it.
        let key = &shown;
        format!(
            "`{key}` is a Postgres built-in type morm maps no Rust type to, and its text input \
             cuts or rounds some values with no error (`'abc'::\"char\"` is `a`, a `name` keeps \
             63 bytes, `money` and `interval` round), so no field type sits on it. Change the \
             attribute to a type morm maps, such as `time` or `timestamptz` for `timetz`, or \
             `text`, `varchar(n)` or `numeric(p,s)`"
        )
    } else if refused {
        let key = &shown;
        format!(
            "`{key}` is a Postgres built-in type morm maps no Rust type to, and its text input \
             cuts or rounds some values with no error (`'abc'::\"char\"` is `a`, a `name` keeps \
             63 bytes, `money` and `interval` round), so a string can't be sent as `text` cast to \
             it as for a type morm doesn't know. Use a column type morm maps, such as `text`, \
             `varchar(n)` or `numeric(p,s)`, or a type of your own whose `morm::SqlType` lists \
             `{key}` in `CARRIES`"
        )
    } else if unknown && composite {
        format!(
            "`{key}` is a type morm doesn't know, which only a type with a text form (`String`, \
             `Box<str>`, or a list of one) sits on; morm's enum, domain and composite types sit \
             only on their own type"
        )
    } else if unknown {
        format!(
            "`{key}` is a type morm doesn't know, which only a type with a text form (`String`, \
             `&str`, `Box<str>`, `Cow<str>`, or a list of one) sits on, sent as `text` cast to \
             it; morm's enum, domain and composite types sit only on their own type"
        )
    } else if composite {
        format!(
            "its `morm::SqlType` lists the types it carries without loss, and `{key}` isn't one \
             of them"
        )
    } else {
        format!(
            "its `morm::SqlType` lists the column types it carries without loss, and `{key}` \
             isn't one of them"
        )
    };
    let message = |why: &str| {
        if composite && refused {
            format!("`{field}`'s type `{written}` can't sit on its `sql` `{sql}`: {why}")
        } else if composite {
            format!(
                "`{field}`'s type `{written}` can't sit on its `sql` `{sql}`: {why}. The `sql` \
                 must be the attribute's type as created: change the field's type to one that \
                 carries it"
            )
        } else {
            format!(
                "`{field}`'s type `{written}` can't sit on its `sql` `{sql}`: {why}. Write a \
                 column type the field's type carries, or change the field's type"
            )
        }
        .replace('{', "{{")
        .replace('}', "}}")
    };
    let general = message(&why);
    // R-0425: a float on `numeric` says why.
    let float = message(
        "a float can't hold a decimal fraction exactly, so `f32` and `f64` are refused on \
         `numeric`; use `Decimal`, or `morm::Numeric` for a value past its 28 digits",
    );
    let numeric = ct.element == "numeric";
    // S56-15: inside a composite an `f32` is written as its shortest decimal
    // text, which a `float8` attribute reads as the nearest `float8`, not the
    // `f32`'s own value, as a column of it would store.
    let narrow_float = if composite && ct.element == "float8" {
        let message = format!(
            "`{field}`'s type `{written}` can't sit on its `sql` `{sql}`: inside a composite an \
             `f32` is written as its shortest decimal text, such as `0.1`, which a `float8` \
             attribute reads as the nearest `float8`, not the `f32`'s own value \
             (`0.10000000149011612`), so another value is stored than a column of it holds. The \
             `sql` must be the attribute's type as created: change the field's type to `f64`, \
             or the attribute to `float4`"
        )
        .replace('{', "{{")
        .replace('}', "}}");
        quote!(
            if #p::same_text(<#ty as ::morm::SqlType>::CAST, "float4")
                || #p::same_text(<#ty as ::morm::SqlType>::CAST, "float4[]")
            {
                ::core::panic!(#message)
            }
        )
    } else {
        TokenStream::new()
    };
    let carries = quote!({
        #narrow_float
        if !#p::carries::<#ty>(#key, #unknown) {
            if #numeric
                && (#p::same_text(<#ty as ::morm::SqlType>::CAST, "float4")
                    || #p::same_text(<#ty as ::morm::SqlType>::CAST, "float8"))
            {
                ::core::panic!(#float)
            }
            ::core::panic!(#general)
        }
    });
    let mut decimal = TokenStream::new();
    if ct.element == "numeric"
        && let Some(&precision) = ct.mods.first()
        && let scale = ct.mods.get(1).copied().unwrap_or(0)
        // S13-3: a negative scale holds whole numbers of `precision - scale`
        // digits, so `numeric(28,-5)` holds 33.
        && (precision - scale.min(0) > 28 || scale > 28)
    {
        let message = format!(
            "`{field}` is a `Decimal` on `{sql}`, whose values may have more than the 28 \
             significant digits `Decimal` holds exactly (a negative scale adds its digits \
             before the point), so a value read back could only be refused. Use \
             `morm::Numeric`, which holds every `numeric` value, or {}a `numeric` whose \
             precision, less a negative scale, and scale are 28 or less",
            if composite {
                "change the attribute to "
            } else {
                ""
            }
        )
        .replace('{', "{{")
        .replace('}', "}}");
        decimal = respan(
            quote!(
                const _: () = {
                    #[allow(unused_imports)]
                    use #p::NotDecimal as _;
                    if #p::Probe::<#ty>::DECIMAL {
                        ::core::panic!(#message)
                    }
                };
            ),
            span,
        );
    }
    (carries, decimal)
}

/// `tokens` with every span set to `span`, so an assertion points at the
/// field's type.
fn respan(tokens: TokenStream, span: Span) -> TokenStream {
    tokens
        .into_iter()
        .map(|mut tree| {
            if let proc_macro2::TokenTree::Group(g) = &tree {
                let mut group = proc_macro2::Group::new(g.delimiter(), respan(g.stream(), span));
                group.set_span(span);
                tree = proc_macro2::TokenTree::Group(group);
            } else {
                tree.set_span(span);
            }
            tree
        })
        .collect()
}

/// The single type argument of `ty` if its last segment is `name<..>`.
fn generic_arg<'a>(ty: &'a Type, name: &str) -> Option<&'a Type> {
    let Type::Path(p) = ty else { return None };
    if p.qself.is_some() {
        return None;
    }
    let segment = p.path.segments.last()?;
    if segment.ident != name {
        return None;
    }
    match &segment.arguments {
        PathArguments::AngleBracketed(args) if args.args.len() == 1 => match args.args.first() {
            Some(GenericArgument::Type(inner)) => Some(inner),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `ty` is a plain path whose last segment is `name`, with no
/// arguments.
fn is_plain(ty: &Type, name: &str) -> bool {
    matches!(ty, Type::Path(p) if p.qself.is_none() && p.path.segments.last().is_some_and(|s| {
        s.ident == name && matches!(s.arguments, PathArguments::None)
    }))
}

/// What `ProductRef<'r>` holds for a field of type `ty`: `&'r str` for
/// `String`, `&'r [u8]` for `Vec<u8>` when `bytes` (its column is `bytea`),
/// `Option` of either for `Option` of either, or `None` to keep the type
/// (proof 6). A `Vec<u8>` on an integer array stays owned: its elements are
/// numbers, not the row's bytes (question 4's note).
pub(crate) fn borrowed(ty: &Type, bytes: bool) -> Option<TokenStream> {
    if is_plain(ty, "String") {
        return Some(quote!(&'r str));
    }
    if bytes && generic_arg(ty, "Vec").is_some_and(|e| is_plain(e, "u8")) {
        return Some(quote!(&'r [u8]));
    }
    let inner = generic_arg(ty, "Option")?;
    let b = borrowed(inner, bytes)?;
    // Option<Option<..>> isn't a field type; only one level is read.
    (generic_arg(inner, "Option").is_none()).then(|| quote!(::core::option::Option<#b>))
}

/// The bare name of a field, without `r#`.
fn bare(ident: &Ident) -> String {
    let s = ident.to_string();
    s.strip_prefix("r#").unwrap_or(&s).to_owned()
}

/// `ProductRef<'r>` and its readers, `Debug` and `Serialize` (R-0215, R-0925,
/// proof 6).
fn product_ref(ir: &StructIr, def: &ModelDef) -> TokenStream {
    let ident = &ir.ident;
    let vis = &ir.vis;
    let ref_ident = format_ident!("{}Ref", ident);
    let row = quote!(::morm::__private::tokio_postgres::Row);
    let doc = format!(
        "`{ident}` borrowed from a row: each `String` field read as `&'r str` and each \
         `Vec<u8>` on `bytea` as `&'r [u8]`, and `Option` of either as `Option` of the borrowed \
         form, so \
         decoding it allocates nothing of its own. Read many rows and serialize each straight \
         out with it; read `{ident}` to keep a row past the row it came from."
    );
    // Each read column's position among the result columns.
    let mut positions = vec![None; def.cols.len()];
    let mut n = 0usize;
    for (i, c) in def.cols.iter().enumerate() {
        if c.read() {
            positions[i] = Some(n);
            n += 1;
        }
    }
    // A column field's type in the borrowed struct, and its value when the
    // model doesn't read it (a `deprecated` field).
    let col_ty = |c: &ColDef| -> (TokenStream, bool) {
        if c.flat.is_none()
            && let Some(b) = borrowed(&c.ty, c.sql.as_deref().is_none_or(is_bytea))
        {
            return (b, true);
        }
        (c.emit_ty.to_token_stream(), false)
    };
    let unread = |c: &ColDef, mapped: bool| -> TokenStream {
        if !mapped {
            return default_value(c);
        }
        if c.option {
            return quote!(::core::option::Option::None);
        }
        // A quoted literal default, as the model's `Default` holds it.
        if let Some((Literal::Str(s), _)) = &c.literal {
            return quote!(#s);
        }
        quote!(::core::default::Default::default())
    };
    // The model's field `f`: its visibility and doc comment, kept on the
    // borrowed struct's field.
    let declared = |f: &Ident| -> (TokenStream, TokenStream) {
        ir.fields
            .iter()
            .find(|x| x.ident == *f)
            .map(|x| {
                let docs = x
                    .attrs
                    .iter()
                    .filter(|a| a.path().is_ident("doc"))
                    .map(ToTokens::to_token_stream)
                    .collect();
                (x.vis.to_token_stream(), docs)
            })
            .unwrap_or_default()
    };
    let mut fields = Vec::new();
    let mut debug = Vec::new();
    let mut serialized = Vec::new();
    for item in &def.items {
        match *item {
            ItemDef::Col(i) => {
                let c = &def.cols[i];
                let (ty, _) = col_ty(c);
                let f = &c.field;
                let (field_vis, docs) = declared(f);
                fields.push(quote!(#docs #field_vis #f: #ty));
                // A secret prints as `***` and is never serialized, as in
                // the model's own `Debug` and `Serialize` (R-0260, R-0262).
                let secret = crate::views::secret(c);
                debug.push((f.clone(), secret));
                if !c.deprecated && !secret {
                    serialized.push(f.clone());
                }
            }
            ItemDef::Flat(j) => {
                let flat = &def.flats[j];
                let (f, path) = (&flat.field, &flat.path);
                let (field_vis, docs) = declared(f);
                fields.push(quote!(#docs #field_vis #f: #path));
                debug.push((f.clone(), false));
                serialized.push(f.clone());
            }
        }
    }
    let reads = |how: &dyn Fn(usize, &ColDef) -> TokenStream, family: bool| -> Vec<TokenStream> {
        def.items
            .iter()
            .map(|item| match *item {
                ItemDef::Col(i) => {
                    let c = &def.cols[i];
                    let f = &c.field;
                    let (ty, mapped) = col_ty(c);
                    let v = match positions[i] {
                        Some(at) => read(c, &ty, &how(at, c), family),
                        None => unread(c, mapped),
                    };
                    quote!(#f: #v)
                }
                ItemDef::Flat(j) => {
                    let flat = &def.flats[j];
                    let (f, path) = (&flat.field, &flat.path);
                    let values = flat.cols.clone().map(|i| {
                        let c = &def.cols[i];
                        match positions[i] {
                            Some(at) => read(c, &c.emit_ty.to_token_stream(), &how(at, c), family),
                            None => default_value(c),
                        }
                    });
                    quote!(#f: #path::__morm_new(#(#values),*))
                }
            })
            .collect()
    };
    let by_position = reads(&|at, _| quote!(#at), false);
    let by_name = reads(
        &|_, c| {
            let n = &c.name;
            quote!(#n)
        },
        false,
    );
    let by_decoder = reads(&|at, _| quote!(decoders.slot(#at).column), true);
    let scope = read_scope();
    let debug_fields = debug.iter().map(|(f, secret)| {
        let name = bare(f);
        if *secret {
            quote!(.field(#name, &::morm::__private::Redacted))
        } else {
            quote!(.field(#name, &self.#f))
        }
    });
    let rust_name = ref_ident.to_string();
    let n_serialized = serialized.len();
    let serialize_fields = serialized.iter().map(|f| {
        let name = bare(f);
        quote!(::morm::__private::serde::ser::SerializeStruct::serialize_field(&mut s, #name, &self.#f)?;)
    });
    quote!(
        #[doc = #doc]
        #vis struct #ref_ident<'r> {
            #(#fields,)*
            /// Ties the struct to the row it borrows from. Not public API.
            #[doc(hidden)]
            pub __morm_row: ::core::marker::PhantomData<&'r ()>,
        }

        impl<'r> #ref_ident<'r> {
            /// Reads a row whose columns are in `SELECT`'s order, by position.
            pub fn from_row(row: &'r #row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#by_position,)*
                    __morm_row: ::core::marker::PhantomData,
                })
            }

            /// Reads a row by column name, whatever the columns' order, as
            /// a raw query's rows are read.
            pub fn from_row_named(row: &'r #row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#by_name,)*
                    __morm_row: ::core::marker::PhantomData,
                })
            }

            /// Reads a row through the decoders a statement chose, once,
            /// when it was prepared.
            pub fn from_row_as(
                row: &'r #row,
                decoders: &::morm::Decoders<#ident>,
            ) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#by_decoder,)*
                    __morm_row: ::core::marker::PhantomData,
                })
            }
        }

        impl ::morm::__private::Borrowed for #ident {
            type Ref<'r> = #ref_ident<'r>;

            fn ref_from_row<'r>(row: &'r #row) -> ::morm::Result<#ref_ident<'r>> {
                #ref_ident::from_row(row)
            }

            fn ref_from_row_as<'r>(
                row: &'r #row,
                decoders: &::morm::Decoders<#ident>,
            ) -> ::morm::Result<#ref_ident<'r>> {
                #ref_ident::from_row_as(row, decoders)
            }
        }

        impl ::core::fmt::Debug for #ref_ident<'_> {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(#rust_name)
                    #(#debug_fields)*
                    .finish()
            }
        }

        impl ::morm::__private::serde::Serialize for #ref_ident<'_> {
            fn serialize<S: ::morm::__private::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                let mut s = ::morm::__private::serde::Serializer::serialize_struct(
                    serializer,
                    #rust_name,
                    #n_serialized,
                )?;
                #(#serialize_fields)*
                ::morm::__private::serde::ser::SerializeStruct::end(s)
            }
        }
    )
}

/// Step 15: one read column's reader on its `F` marker `marker`, for
/// `filter_cols` (R-0389): its select item, its owned read and, with the
/// type a `String` or a `bytea` `Vec<u8>` borrows as, its borrowed read.
pub(crate) fn column_read(marker: &TokenStream, c: &ColDef) -> TokenStream {
    let ty = c.emit_ty.to_token_stream();
    let ref_ty = if c.flat.is_none()
        && let Some(b) = borrowed(&c.ty, c.sql.as_deref().is_none_or(is_bytea))
    {
        b
    } else {
        ty.clone()
    };
    let mut item = crate::model_core::Sql::default();
    crate::model_core::result_column(&mut item, c);
    let item = item.tokens();
    let at = quote!(at);
    let owned = read(c, &ty, &at, false);
    let by_ref = read(c, &ref_ty, &at, false);
    let owned_as = read(c, &ty, &at, true);
    let by_ref_as = read(c, &ref_ty, &at, true);
    let code = read_code(c);
    let field = &c.path;
    let scope = read_scope();
    let row = quote!(::morm::__private::tokio_postgres::Row);
    quote!(
        impl ::morm::__private::ColumnRead<#ty> for #marker {
            const ITEM: &'static str = #item;
            const FIELD: &'static str = #field;
            type Ref<'r> = #ref_ty;

            fn accepts(ty: &::morm::__private::tokio_postgres::types::Type) -> bool {
                #scope
                ::morm::__private::Probe::<#ty>::accepts::<{ #code }>(ty)
            }

            fn read_as(row: &#row, at: usize) -> ::morm::Result<#ty> {
                #scope
                let value = #owned_as;
                ::core::result::Result::Ok(value)
            }

            fn read_ref_as<'r>(row: &'r #row, at: usize) -> ::morm::Result<#ref_ty> {
                #scope
                let value = #by_ref_as;
                ::core::result::Result::Ok(value)
            }

            fn read(row: &#row, at: usize) -> ::morm::Result<#ty> {
                #scope
                let value = #owned;
                ::core::result::Result::Ok(value)
            }

            fn read_ref<'r>(row: &'r #row, at: usize) -> ::morm::Result<#ref_ty> {
                #scope
                let value = #by_ref;
                ::core::result::Result::Ok(value)
            }
        }
    )
}

/// Appends step 05's items for `ir`. A model `parse` refuses is left to
/// `model_core`, which reports why.
fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    let Ok(def) = parse(ir) else {
        return Ok(());
    };
    let mut errors = None;
    let mut asserts = TokenStream::new();
    for col in &def.cols {
        rules(col, &mut errors, &mut asserts);
    }
    if let Some(e) = errors {
        return Err(e);
    }
    out.extend(asserts);
    out.extend(product_ref(ir, &def));
    Ok(())
}
