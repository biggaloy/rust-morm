//! Step 04, `#[model]`'s core: table and column names, the struct and field
//! options this step assigns, `F`, the SQL constants, `Default`, `new`,
//! `Model`, `HasPk` and the schema metadata; and `#[morm::columns]`, the
//! reusable column sets `#[col(flatten)]` embeds. A model's `Debug` and
//! `Serialize` are step 07's, in [`crate::views`], since `secret` changes
//! them.
//!
//! [`parse`] reads the options into a [`ModelDef`], refusing what can't work
//! at compile time; [`expand`] writes the items. Later model steps read the
//! same [`ModelDef`] through [`parse`] rather than re-reading these keys.
//!
//! **Flattening.** A macro can't read another struct's fields, so
//! `#[morm::columns]` writes a `macro_rules!` macro holding its fields as
//! tokens, at the set's own path (as `#[morm::base]` does, proof 2). A model
//! with a `#[col(flatten)] shipping: Address` field first expands to a call of
//! `Address!`, which calls `#[model]` back with the fields in a hidden
//! `__flatten(shipping, { .. })` argument; once every flattened field has its
//! fields, the model expands with the set's columns inline, each named
//! `<field>_<column>`. The set's field types are reached through
//! `morm::__private::FlatColumn<I>`, so they resolve where the set is
//! written, not where the model is.

use std::collections::HashMap;

use proc_macro2::{Group, Span, TokenStream, TokenTree};
use quote::{ToTokens, format_ident, quote};
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::{Expr, ExprLit, Ident, Lit, LitStr, Meta, Token, Type};

use crate::expand::{Feature, no_constraints};
use crate::ir::{FieldIr, Kind, StructIr, fields_ir, key};
use crate::sql_type::{Family, Stores, column_type, stores};

/// The feature's entry in [`crate::expand::FEATURES`].
pub(crate) const FEATURE: Feature = Feature {
    name: "model core",
    kinds: &[Kind::Model],
    args: &[
        "table",
        "schema",
        "keep_case",
        "ordering",
        "was",
        "no_default",
        FLATTENED,
    ],
    col: &[
        "sql",
        "sql_base",
        "default",
        "pk",
        "not_null",
        "expr",
        "generated",
        "identity",
        "deprecated",
        "help",
        "auto_now",
        "db_set",
        "name",
        "keep_case",
        "was",
        "flatten",
        UUID_V7,
    ],
    expand,
    constraints: no_constraints,
    reader: None,
};

/// The hidden argument a column set's macro calls `#[model]` back with.
pub(crate) const FLATTENED: &str = "__flatten";

/// The hidden `#[col]` key of `base = "common_uuid"`'s and
/// `"pk_uuid_only"`'s `id`: `Default` and `new` fill it with a new UUIDv7,
/// generated in the app (R-0131, R-0021). Not public API.
pub(crate) const UUID_V7: &str = "__uuid_v7";

/// The `#[col]` keys a `#[morm::columns]` set's fields take. The others
/// either need the model (`pk`, `identity`), or hold SQL that names columns,
/// which flattening renames (`expr`, `generated`), or belong on a base.
pub(crate) const SET_KEYS: &[&str] = &[
    "sql",
    "default",
    "not_null",
    "name",
    "keep_case",
    "help",
    "was",
];

/// The `#[col]` keys a `#[col(flatten)]` field takes: `name`, its columns'
/// prefix, `was`, the prefix it had (S4-14), and step 08's `groups` and
/// `sudo`, which put the whole field in groups.
const FLATTEN_KEYS: &[&str] = &["flatten", "name", "was", "groups", "sudo"];

/// Postgres's limit on a name, in bytes: a longer one is silently cut.
const MAX_NAME_BYTES: usize = morm_core::names::MAX_NAME_BYTES;

/// Primary keys are a value or a tuple of up to 12 (`PkValue`).
const MAX_PK_COLUMNS: usize = 12;

/// The largest exponent a numeric literal default may have: past it, the
/// number would be written out with thousands of digits.
const MAX_EXPONENT: i64 = 1000;

/// One model, its options read.
pub(crate) struct ModelDef {
    /// The table's name, unquoted.
    pub(crate) table: String,
    /// The table's schema, unquoted, or `None` for the `search_path`
    /// (R-0147).
    pub(crate) schema: Option<String>,
    /// The table's previous name.
    pub(crate) was: Option<String>,
    /// The default sort: each column, and whether it's descending.
    pub(crate) ordering: Vec<(String, bool)>,
    /// Whether `Default` is left out.
    pub(crate) no_default: bool,
    /// The columns, in field order, a flattened field's columns in its place.
    pub(crate) cols: Vec<ColDef>,
    /// The struct's fields, in order: each a column or a flattened set.
    pub(crate) items: Vec<ItemDef>,
    /// The flattened fields.
    pub(crate) flats: Vec<FlatDef>,
}

/// One field of the model's struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ItemDef {
    /// A column: an index into [`ModelDef::cols`].
    Col(usize),
    /// A flattened set: an index into [`ModelDef::flats`].
    Flat(usize),
}

/// One `#[col(flatten)]` field.
pub(crate) struct FlatDef {
    /// The field's name.
    pub(crate) field: Ident,
    /// The set's type, a path.
    /// The set's type, as generated code names it: its path, or for a base's
    /// field, `<Base as morm::__private::BaseField<I>>::Ty`, which resolves
    /// where the base is written.
    pub(crate) path: Type,
    /// Its columns, as indexes into [`ModelDef::cols`].
    pub(crate) cols: std::ops::Range<usize>,
}

/// What wraps a field's type, if anything: morm's wrapper takes its inner
/// type's nullability and defaults (S4-5, R-1208). A `WriteOnly<T>` field is
/// refused (R-1300).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wrapper {
    None,
    /// `morm::OrDefault<T>`: its `Default` state sends nothing.
    OrDefault,
}

/// One column, its options read.
pub(crate) struct ColDef {
    /// The field's name: for a flattened column, the set's field.
    pub(crate) field: Ident,
    /// The field's name in its own struct: the model's, or the set's.
    pub(crate) member: Ident,
    /// The field's type, as written: only read for its shape.
    pub(crate) ty: Type,
    /// The type generated code names: the field's own, or for a flattened
    /// column `<Set as morm::__private::FlatColumn<I>>::Ty`.
    pub(crate) emit_ty: Type,
    /// Where the field's type is written.
    pub(crate) ty_span: Span,
    /// `OrDefault<..>` around the type.
    pub(crate) wrapper: Wrapper,
    /// Whether the type is `Option<T>`, inside a wrapper or not.
    pub(crate) option: bool,
    /// The Rust path to the value: the field's name, or `shipping.city`.
    pub(crate) path: String,
    /// The flattened field it belongs to, as an index into
    /// [`ModelDef::flats`].
    pub(crate) flat: Option<usize>,
    /// The column's name, unquoted.
    pub(crate) name: String,
    /// An explicit SQL type.
    pub(crate) sql: Option<String>,
    /// `sql_base`: the built-in type a domain in `sql` is over, which the
    /// foreign key check compares it as (S6-11).
    pub(crate) sql_base: Option<String>,
    /// The SQL default, as written.
    pub(crate) default: Option<String>,
    /// Where the default is written.
    pub(crate) default_span: Option<Span>,
    /// The SQL default read as a Rust literal, when it is one.
    pub(crate) literal: Option<(Literal, Span)>,
    pub(crate) pk: bool,
    pub(crate) not_null: bool,
    /// A computed column's SQL expression.
    pub(crate) expr: Option<String>,
    /// A generated column's SQL expression.
    pub(crate) generated: Option<String>,
    pub(crate) identity: bool,
    pub(crate) deprecated: bool,
    /// The description: `help`, or else the doc comment.
    pub(crate) comment: Option<String>,
    pub(crate) auto_now: bool,
    pub(crate) db_set: bool,
    /// The column's previous names.
    pub(crate) was: Vec<String>,
    /// Filled with a new UUIDv7 by `Default` and `new` ([`UUID_V7`]).
    pub(crate) uuid_v7: bool,
    /// The field's `#[col]` arguments as written, for a feature that reads
    /// keys of its own, such as step 09's rules.
    pub(crate) metas: Vec<Meta>,
    /// For a base's field, the base's path and the field's position in it
    /// ([`FieldIr::base`](crate::ir::FieldIr)), through which what its
    /// options name resolves where the base is written: its `clean`.
    pub(crate) base: Option<(syn::Path, usize)>,
}

/// A SQL default the macro reads into `Default` and `new` (R-0367).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal {
    /// A number, written out in full.
    Number(Number),
    Bool(bool),
    /// A quoted string, its quotes undone.
    Str(String),
}

/// A numeric literal written out in full, with no exponent: `-1.5e2` is
/// `-150`, `0.050` is `0.05`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Number {
    /// Below zero; never for zero itself.
    pub(crate) negative: bool,
    /// The digits before the point, with no leading zeros: empty for zero.
    pub(crate) whole: String,
    /// The digits after the point, with no trailing zeros.
    pub(crate) fraction: String,
}

impl Number {
    /// The value as an integer's magnitude, when it's an integer that fits a
    /// `u128`.
    pub(crate) fn magnitude(&self) -> Option<u128> {
        if !self.fraction.is_empty() {
            return None;
        }
        if self.whole.is_empty() {
            return Some(0);
        }
        self.whole.parse().ok()
    }

    /// The number as text: `-150`, `0.05`.
    pub(crate) fn text(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        let whole = if self.whole.is_empty() {
            "0"
        } else {
            &self.whole
        };
        if self.fraction.is_empty() {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}.{}", self.fraction)
        }
    }

    /// Digits before the point, after it, and significant ones in all.
    pub(crate) fn digits(&self) -> (u32, u32, u32) {
        let count = |s: &str| u32::try_from(s.len()).unwrap_or(u32::MAX);
        let whole = count(&self.whole);
        let scale = count(&self.fraction);
        let total = if self.whole.is_empty() {
            count(self.fraction.trim_start_matches('0'))
        } else {
            whole.saturating_add(scale)
        };
        (whole, scale, total)
    }
}

impl ColDef {
    /// Read by `SELECT`, and so a field of `F`.
    pub(crate) fn read(&self) -> bool {
        !self.deprecated
    }

    /// Stored in the table, so it's in the schema metadata.
    pub(crate) fn stored(&self) -> bool {
        self.expr.is_none()
    }

    /// Sent by `INSERT`.
    pub(crate) fn inserted(&self) -> bool {
        self.stored()
            && self.generated.is_none()
            && !self.identity
            && !self.db_set
            && !self.deprecated
    }

    /// Set by Postgres on insert and read back by `RETURNING`.
    pub(crate) fn returned(&self) -> bool {
        self.stored()
            && !self.deprecated
            && (self.identity || self.db_set || self.generated.is_some())
    }

    /// Written by updates: `.set()` and `set_expr`.
    pub(crate) fn writable(&self) -> bool {
        self.stored() && self.generated.is_none()
    }

    /// An argument of `new`: nothing else gives it a value that agrees with
    /// the database.
    pub(crate) fn required(&self) -> bool {
        !self.uuid_v7
            && !self.option
            && self.wrapper != Wrapper::OrDefault
            && self.literal.is_none()
            && !self.db_set
            && !self.identity
            && self.generated.is_none()
            && self.expr.is_none()
            && !self.deprecated
    }

    /// Whether the column may hold `NULL`, as far as the type as written
    /// shows: an `Option` behind a type alias isn't seen here, so the
    /// metadata reads [`nullable_tokens`] instead (S5-23).
    pub(crate) fn nullable(&self) -> bool {
        self.option && !self.not_null
    }
}

/// `Probe::<T>::NULLABLE` for the field's value type, inside `OrDefault`: true
/// for every spelling of `Option<T>`, a type alias included (R-0186, S5-23).
fn probe_nullable(col: &ColDef) -> TokenStream {
    let ty = value_ty(col);
    quote!({
        #[allow(unused_imports)]
        use ::morm::__private::NotNullable as _;
        ::morm::__private::Probe::<#ty>::NULLABLE
    })
}

/// Whether the column may hold `NULL`, as a `bool` const expression: the
/// field's type is an `Option`, however it's spelled, and it isn't
/// `not_null` (S5-23).
pub(crate) fn nullable_tokens(col: &ColDef) -> TokenStream {
    if col.option {
        let n = col.nullable();
        return quote!(#n);
    }
    let probe = probe_nullable(col);
    let not_null = col.not_null;
    quote!((#probe && !#not_null))
}

/// The checks on a field whose type isn't written as `Option<..>` but may be
/// one behind a type alias (S5-23): `not_null` needs an `Option`, and a
/// primary key or identity column can't be one.
fn nullability_checks(col: &ColDef) -> Option<TokenStream> {
    if col.option {
        return None;
    }
    let field = &col.path;
    let probe = probe_nullable(col);
    let mut out = TokenStream::new();
    if col.not_null {
        let message = format!(
            "`not_null` is for an `Option<T>` field that's NOT NULL in the database; \
             `{field}` isn't an `Option`, so its column is NOT NULL already"
        );
        out.extend(quote!(
            const _: () = ::core::assert!(#probe, #message);
        ));
    }
    if col.pk {
        let message = format!("primary key `{field}` can't be an `Option`: a key is never NULL");
        out.extend(quote!(
            const _: () = ::core::assert!(!#probe, #message);
        ));
    }
    if col.identity {
        let message = format!("identity column `{field}` can't be an `Option`: it's never NULL");
        out.extend(quote!(
            const _: () = ::core::assert!(!#probe, #message);
        ));
    }
    (!out.is_empty()).then(|| respan(out, col.ty_span))
}

impl ModelDef {
    /// The table as generated SQL names it: `"billing"."invoices"` with a
    /// schema, `"invoices"` without (R-0147).
    pub(crate) fn qualified(&self) -> String {
        match &self.schema {
            Some(schema) => format!("{}.{}", quote_ident(schema), quote_ident(&self.table)),
            None => quote_ident(&self.table),
        }
    }
}

/// `name` quoted as an SQL identifier.
pub(crate) fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// The snake_case form of a struct's name: `OrderLine` to `order_line`,
/// `HTTPLog` to `http_log`.
pub(crate) fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let prev = i.checked_sub(1).map(|p| chars[p]);
            let next = chars.get(i + 1);
            let boundary = match prev {
                None | Some('_') => false,
                Some(p) if p.is_lowercase() || p.is_ascii_digit() => true,
                Some(p) => p.is_uppercase() && next.is_some_and(|n| n.is_lowercase()),
            };
            if boundary {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Refuses a table or column name Postgres would change or that breaks the
/// lowercase rule (R-0121, R-0122, R-0128).
pub(crate) fn check_name(name: &str, keep_case: bool, what: &str, span: Span) -> syn::Result<()> {
    if name.is_empty() {
        return Err(syn::Error::new(
            span,
            format!("a {what} name can't be empty"),
        ));
    }
    if name.contains('\0') {
        return Err(syn::Error::new(
            span,
            format!("a {what} name can't hold a NUL byte"),
        ));
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(syn::Error::new(
            span,
            format!(
                "{what} name `{name}` is {} bytes, over Postgres's 63-byte limit: \
                 Postgres would silently cut it, so morm refuses it",
                name.len()
            ),
        ));
    }
    if !keep_case && name.chars().any(char::is_uppercase) {
        return Err(syn::Error::new(
            span,
            format!(
                "{what} name `{name}` has an uppercase letter: names are lowercase only, \
                 because Postgres folds unquoted names to lowercase, so `{name}` in \
                 hand-written SQL would mean `{}`. Write it in lowercase, or add \
                 `keep_case` for an existing {what} whose name has uppercase letters",
                name.to_lowercase()
            ),
        ));
    }
    Ok(())
}

/// Refuses a flattened field's prefix that breaks the name rules on its
/// own (S4-14): `keep_case` doesn't go beside `flatten`, so a prefix is
/// lowercase only, whatever its set's columns allow.
fn check_prefix(prefix: &str, span: Span) -> syn::Result<()> {
    check_name(prefix, true, "flattened field's prefix", span)?;
    if prefix.chars().any(char::is_uppercase) {
        return Err(syn::Error::new(
            span,
            format!(
                "the flattened field's prefix `{prefix}` has an uppercase letter: its columns \
                 are named `{prefix}_<column>`, and names are lowercase only, because Postgres \
                 folds unquoted names to lowercase. Write it in lowercase, or give the field \
                 `name = \"{}\"` beside `flatten`",
                prefix.to_lowercase()
            ),
        ));
    }
    Ok(())
}

/// The `Meta` for `key` among `metas`, refusing it twice.
pub(crate) fn take<'a>(metas: &'a [Meta], k: &str) -> syn::Result<Option<&'a Meta>> {
    let mut found = None;
    for meta in metas {
        if key(meta).is_some_and(|i| i == k) {
            if found.is_some() {
                return Err(syn::Error::new_spanned(
                    meta,
                    format!("`{k}` is given twice"),
                ));
            }
            found = Some(meta);
        }
    }
    Ok(found)
}

/// A flag such as `pk`: present or not, with no value.
pub(crate) fn flag(metas: &[Meta], k: &str) -> syn::Result<bool> {
    match take(metas, k)? {
        None => Ok(false),
        Some(Meta::Path(_)) => Ok(true),
        Some(other) => Err(syn::Error::new_spanned(
            other,
            format!("`{k}` takes no value: write `{k}` on its own"),
        )),
    }
}

/// A string option such as `table = "products"`.
pub(crate) fn string(metas: &[Meta], k: &str) -> syn::Result<Option<LitStr>> {
    match take(metas, k)? {
        None => Ok(None),
        Some(Meta::NameValue(nv)) => match &nv.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(s), ..
            }) => Ok(Some(s.clone())),
            other => Err(syn::Error::new_spanned(
                other,
                format!("`{k}` takes a string, as in `{k} = \"..\"`"),
            )),
        },
        Some(other) => Err(syn::Error::new_spanned(
            other,
            format!("`{k}` takes a string, as in `{k} = \"..\"`"),
        )),
    }
}

/// A string option that must not be empty.
pub(crate) fn text(metas: &[Meta], k: &str) -> syn::Result<Option<(String, Span)>> {
    match string(metas, k)? {
        None => Ok(None),
        Some(s) if s.value().trim().is_empty() => {
            Err(syn::Error::new(s.span(), format!("`{k}` can't be empty")))
        }
        Some(s) => Ok(Some((s.value(), s.span()))),
    }
}

/// `ty`'s one type argument, if its last segment is `name<..>`.
fn wrapped<'a>(ty: &'a Type, name: &str) -> Option<&'a Type> {
    let segment = last_segment(ty)?;
    if segment.ident != name {
        return None;
    }
    match &segment.arguments {
        syn::PathArguments::AngleBracketed(args) if args.args.len() == 1 => {
            match args.args.first() {
                Some(syn::GenericArgument::Type(inner)) => Some(inner),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The wrapper around `ty`, and the type inside it.
fn unwrap(ty: &Type) -> (Wrapper, &Type) {
    if let Some(inner) = wrapped(ty, "OrDefault") {
        (Wrapper::OrDefault, inner)
    } else {
        (Wrapper::None, ty)
    }
}

/// Whether `ty` is `WriteOnly<T>`, alone or inside `Option` or `OrDefault`.
fn holds_write_only(ty: &Type) -> bool {
    wrapped(ty, "WriteOnly").is_some()
        || ["Option", "OrDefault"]
            .iter()
            .any(|w| wrapped(ty, w).is_some_and(holds_write_only))
}

/// `1 character`, `3 characters`.
fn characters(n: usize) -> String {
    if n == 1 {
        "1 character".to_owned()
    } else {
        format!("{n} characters")
    }
}

/// Why Postgres would store `lit` differently from how it's written, in a
/// column of type `sql`, or `None` when it stores it as written (R-0775).
pub(crate) fn changed_on_the_way_in(sql: &str, lit: &Literal) -> Option<String> {
    let differs = "and the model's default wouldn't be what the database holds";
    let stores = stores(sql);
    // Question 6: a literal of the other kind is refused, rather than read
    // through Postgres's rules for turning a number into text or text into
    // a number.
    match lit {
        Literal::Number(_) if stores.is_text() => {
            return Some(format!(
                "is a bare number on `{sql}`, a text column, where Postgres turns the number \
                 into text by its own rules, or refuses it (as `json` does), which a field's \
                 type may not read the same way. Write a text default quoted, as \
                 `default = \"'1'\"`"
            ));
        }
        Literal::Str(_) if stores.is_numeric() => {
            return Some(format!(
                "is a quoted string on `{sql}`, a `numeric` column, where Postgres reads the \
                 text as a number, which a field's type may not read the same way. Write a \
                 numeric default bare, as `default = \"1.5\"`"
            ));
        }
        _ => {}
    }
    match (stores, lit) {
        (Stores::Numeric(scale), Literal::Number(n)) if !fits_scale(n, scale) => {
            let keeps = if scale >= 0 {
                format!("keeps {scale} digits after the point")
            } else {
                let zeros = usize::try_from(scale.unsigned_abs()).unwrap_or(usize::MAX);
                format!("keeps only multiples of 1{}", "0".repeat(zeros))
            };
            Some(format!(
                "doesn't fit `{sql}`, which {keeps}, so Postgres would store it rounded {differs}. \
                 Write the default as Postgres stores it, or give the column a scale that holds it"
            ))
        }
        // Postgres counts characters, not bytes, in a UTF-8 database.
        (Stores::Char(n), Literal::Str(s)) => {
            let count = s.chars().count();
            let n_chars = usize::try_from(n).unwrap_or(0);
            if count == n_chars {
                return None;
            }
            let what = if count < n_chars {
                let padded = format!("{s}{}", " ".repeat(n_chars - count));
                format!(
                    "pads it with spaces to {n}, so Postgres would store '{}'",
                    padded.replace('\'', "''")
                )
            } else {
                format!(
                    "holds {n}, so Postgres would cut it to {n} if only spaces are past them, \
                     or refuse it"
                )
            };
            Some(format!(
                "is {}, and `{sql}` {what}, {differs}. Write the default as Postgres stores \
                 it, exactly {}, padded with spaces",
                characters(count),
                characters(n_chars)
            ))
        }
        (Stores::Varchar(n), Literal::Str(s)) => {
            let count = s.chars().count();
            let most = usize::try_from(n).unwrap_or(0);
            (count > most).then(|| {
                format!(
                    "is {}, more than the {n} `{sql}` holds, so Postgres would cut it to {n} \
                     if only spaces are past them, or refuse it, {differs}. Write the default \
                     in at most {}",
                    characters(count),
                    characters(most)
                )
            })
        }
        (Stores::Unread(Family::Numeric), Literal::Number(_)) => Some(format!(
            "is on `{sql}`, a `numeric` whose precision and scale morm can't read, so it can't \
             tell whether Postgres would store the default rounded. Write the type with integer \
             modifiers, as `numeric(12, 2)`"
        )),
        (Stores::Unread(Family::Text), Literal::Str(_)) => Some(format!(
            "is on `{sql}`, a text type whose length, or what follows it, morm can't read, so \
             it can't tell whether Postgres would pad, cut or keep the default. Write the type \
             alone, with an integer length where it takes one, as `varchar(20)`"
        )),
        (Stores::Unread(Family::Float), Literal::Number(_)) => Some(format!(
            "is on `{sql}`, a float whose precision, or what follows it, morm can't read, so it \
             can't tell how Postgres would round the default. Write the type alone, as `real`, \
             `double precision` or `float(p)` with an integer `p`"
        )),
        _ => None,
    }
}

/// A column of one of Postgres's floats, which rounds a number to its own
/// float on the way in (S4-17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FloatColumn {
    /// `real`: to the nearest `f32`.
    Real,
    /// `double precision`: to the nearest `f64`.
    Double,
}

impl FloatColumn {
    fn name(self) -> &'static str {
        match self {
            FloatColumn::Real => "real",
            FloatColumn::Double => "double precision",
        }
    }

    /// The Rust float of the other column.
    fn other(self) -> &'static str {
        match self {
            FloatColumn::Real => "f64",
            FloatColumn::Double => "f32",
        }
    }
}

/// The float column `sql` names, if it names one.
pub(crate) fn float_column(sql: &str) -> Option<FloatColumn> {
    match stores(sql) {
        Stores::Float4 => Some(FloatColumn::Real),
        Stores::Float8 => Some(FloatColumn::Double),
        _ => None,
    }
}

/// Whether Postgres keeps `n` as it is in a column of `scale`: no more
/// digits after the point than the scale, or below zero, a multiple of
/// `10^-scale`.
pub(crate) fn fits_scale(n: &Number, scale: i64) -> bool {
    let after = i64::try_from(n.fraction.len()).unwrap_or(i64::MAX);
    if scale >= 0 {
        return after <= scale;
    }
    let zeros = n.whole.len() - n.whole.trim_end_matches('0').len();
    after == 0 && (n.whole.is_empty() || i64::try_from(zeros).unwrap_or(i64::MAX) >= -scale)
}

/// Whether `ty` is `Option<T>`.
fn is_option(ty: &Type) -> bool {
    last_segment(ty).is_some_and(|s| {
        s.ident == "Option" && matches!(s.arguments, syn::PathArguments::AngleBracketed(_))
    })
}

fn last_segment(ty: &Type) -> Option<&syn::PathSegment> {
    match ty {
        Type::Path(p) if p.qself.is_none() => p.path.segments.last(),
        Type::Group(g) => last_segment(&g.elem),
        Type::Paren(p) => last_segment(&p.elem),
        _ => None,
    }
}

/// A SQL default read as a literal (numbers, `true`, `false`, quoted
/// strings), or `None` for anything else, such as `now()` (R-0367).
pub(crate) fn literal(sql: &str) -> Option<Literal> {
    let s = sql.trim();
    if s.eq_ignore_ascii_case("true") {
        return Some(Literal::Bool(true));
    }
    if s.eq_ignore_ascii_case("false") {
        return Some(Literal::Bool(false));
    }
    if let Some(inner) = s.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        if s.len() < 2 {
            return None;
        }
        // Inside, a quote is only ever doubled.
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\'' && chars.next() != Some('\'') {
                return None;
            }
            out.push(c);
        }
        return Some(Literal::Str(out));
    }
    number(s).map(Literal::Number)
}

/// Whether a default is a number in a form Postgres 16 and later read but
/// Postgres 15 doesn't: hex, octal or binary (`0x186A0`, `0o17`, `0b101`,
/// any case), or with `_` between digits (`100_000`). Such a default is
/// refused on every field, so it's written in decimal (S6-17, R-0367).
pub(crate) fn non_decimal_number(sql: &str) -> bool {
    let s = sql.trim();
    let body = s.strip_prefix(['-', '+']).unwrap_or(s);
    let starts_numeric = body
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_digit() || b == b'.');
    let numeric_chars = body
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'+' | b'-'));
    let radix = body.len() > 2
        && body.starts_with('0')
        && matches!(body.as_bytes()[1], b'x' | b'X' | b'o' | b'O' | b'b' | b'B');
    starts_numeric && numeric_chars && (radix || body.contains('_'))
}

/// A numeric literal, `-1.5e2` or `.5`, written out in full.
pub(crate) fn number(s: &str) -> Option<Number> {
    let (negative, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (mantissa, exponent) = match digits.find(['e', 'E']) {
        Some(at) => (&digits[..at], Some(&digits[at + 1..])),
        None => (digits, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || !all_digits(fraction) || (whole.is_empty() && fraction.is_empty()) {
        return None;
    }
    let exponent: i64 = match exponent {
        None => 0,
        Some(e) => {
            let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
            if unsigned.is_empty() || !all_digits(unsigned) {
                return None;
            }
            let value: i64 = e.parse().ok()?;
            if value.abs() > MAX_EXPONENT {
                return None;
            }
            value
        }
    };
    // Every digit, and where the point falls among them.
    let all = format!("{whole}{fraction}");
    let point = i64::try_from(whole.len()).ok()? + exponent;
    let (whole, fraction) = if point <= 0 {
        let zeros = usize::try_from(-point).ok()?;
        (String::new(), format!("{}{all}", "0".repeat(zeros)))
    } else {
        let at = usize::try_from(point).ok()?;
        if at >= all.len() {
            (
                format!("{all}{}", "0".repeat(at - all.len())),
                String::new(),
            )
        } else {
            (all[..at].to_owned(), all[at..].to_owned())
        }
    };
    let whole = whole.trim_start_matches('0').to_owned();
    let fraction = fraction.trim_end_matches('0').to_owned();
    let zero = whole.is_empty() && fraction.is_empty();
    Some(Number {
        negative: negative && !zero,
        whole,
        fraction,
    })
}

/// The doc comment in `attrs`, joined, or `None`.
pub(crate) fn doc_comment(attrs: &[syn::Attribute]) -> Option<String> {
    let mut lines = Vec::new();
    for attr in attrs {
        if !attr.path().is_ident("doc") {
            continue;
        }
        if let Meta::NameValue(nv) = &attr.meta
            && let Expr::Lit(ExprLit {
                lit: Lit::Str(s), ..
            }) = &nv.value
        {
            let line = s.value();
            lines.push(
                line.strip_prefix(' ')
                    .unwrap_or(&line)
                    .trim_end()
                    .to_owned(),
            );
        }
    }
    let text = lines.join("\n").trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Collects errors, so one expansion reports every mistake at once.
#[derive(Default)]
pub(crate) struct Errors(pub(crate) Option<syn::Error>);

impl Errors {
    pub(crate) fn push(&mut self, e: syn::Error) {
        match &mut self.0 {
            Some(all) => all.combine(e),
            None => self.0 = Some(e),
        }
    }

    pub(crate) fn check<T>(&mut self, r: syn::Result<T>) -> Option<T> {
        r.map_err(|e| self.push(e)).ok()
    }

    pub(crate) fn finish(self) -> syn::Result<()> {
        self.0.map_or(Ok(()), Err)
    }
}

/// Where a column's field is written.
enum Site<'a> {
    /// A model's own field.
    Model,
    /// A `#[morm::columns]` set's field, checked where the set is written:
    /// names unprefixed, and nothing that needs the model.
    Set,
    /// A set's field, flattened into a model by `flat`.
    Flat {
        /// The flattened field.
        field: &'a Ident,
        /// Its columns' prefix: `name` beside `flatten`, or the field's name.
        prefix: &'a str,
        /// Where the prefix is written.
        prefix_span: Span,
        /// The prefix it had, from `was` beside `flatten`.
        old: Option<&'a str>,
        /// The set's type.
        path: &'a Type,
        /// Which of the model's flattened fields it is.
        index: usize,
        /// The field's position in the set.
        position: usize,
    },
}

/// Reads one field's `#[col]` options.
fn parse_col(
    field: &FieldIr,
    site: &Site<'_>,
    no_default: bool,
    errors: &mut Errors,
) -> Option<ColDef> {
    let metas = &field.col;
    let span = field.ident.span();
    let mut e = Errors::default();
    if !matches!(site, Site::Model) {
        for meta in metas {
            if key(meta).is_some_and(|k| k == "secret") {
                e.push(syn::Error::new_spanned(
                    meta,
                    "a `#[morm::columns]` set's field can't be `secret`: a set has no hidden form, \
                     so its `Debug`, `Serialize` and schemas would show it. Make the secret a \
                     field of the model itself, where `Debug` prints `***` and JSON output \
                     leaves it out",
                ));
            } else if !key(meta).is_some_and(|k| SET_KEYS.iter().any(|s| k == s)) {
                e.push(syn::Error::new_spanned(
                    meta,
                    format!(
                        "a `#[morm::columns]` set's field takes only {}: the others need the \
                         model, or hold SQL that names columns, which flattening renames",
                        SET_KEYS
                            .iter()
                            .map(|k| format!("`{k}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
        }
    }
    let keep_case = e.check(flag(metas, "keep_case")).unwrap_or(false);
    let name_opt = e.check(text(metas, "name")).flatten();
    let field_name = field.ident.to_string();
    let field_name = field_name
        .strip_prefix("r#")
        .unwrap_or(&field_name)
        .to_owned();
    let (own, name_span) = name_opt.unwrap_or((field_name.clone(), span));
    let (name, path, name_span) = match site {
        Site::Flat {
            field: flat,
            prefix,
            prefix_span,
            ..
        } => (
            format!("{prefix}_{own}"),
            format!("{}.{field_name}", bare(flat)),
            *prefix_span,
        ),
        _ => (own.clone(), field_name.clone(), name_span),
    };
    if let Err(err) = check_name(&name, keep_case, "column", name_span) {
        match site {
            Site::Flat { field: flat, .. } => e.push(syn::Error::new(
                name_span,
                format!("{err} (`{flat}` flattens the set's column `{own}` as `{name}`)"),
            )),
            _ => e.push(err),
        }
    }
    let sql = e.check(text(metas, "sql")).flatten().map(|(s, _)| s);
    let sql_base = e.check(text(metas, "sql_base")).flatten();
    if let Some((base, span)) = &sql_base {
        use crate::sql_type::{canonical_type, is_known_type};
        let message = match &sql {
            None => Some(format!("`sql_base` on `{path}` goes with `sql`")),
            Some(s) if is_known_type(&canonical_type(s)) => Some(format!(
                "`sql = \"{s}\"` on `{path}` is a type morm knows, so it takes no `sql_base`"
            )),
            Some(_) if !is_known_type(&canonical_type(base)) => Some(format!(
                "`sql_base` on `{path}` names the built-in type its `sql` is over, such as \
                 `sql_base = \"text\"` for a domain over `text`; morm doesn't know `{base}`"
            )),
            Some(_) => None,
        };
        if let Some(message) = message {
            e.push(syn::Error::new(*span, message));
        }
    }
    let sql_base = sql_base.map(|(b, _)| b);
    let default = e.check(text(metas, "default")).flatten();
    let pk = e.check(flag(metas, "pk")).unwrap_or(false);
    let not_null = e.check(flag(metas, "not_null")).unwrap_or(false);
    let expr = e.check(text(metas, "expr")).flatten().map(|(s, _)| s);
    let generated = e.check(text(metas, "generated")).flatten().map(|(s, _)| s);
    let identity = e.check(flag(metas, "identity")).unwrap_or(false);
    let deprecated = e.check(flag(metas, "deprecated")).unwrap_or(false);
    let help = e.check(text(metas, "help")).flatten().map(|(s, _)| s);
    let auto_now = e.check(flag(metas, "auto_now")).unwrap_or(false);
    let db_set = e.check(flag(metas, "db_set")).unwrap_or(false);
    let uuid_v7 = e.check(flag(metas, UUID_V7)).unwrap_or(false);
    let own_was = e.check(text(metas, "was")).flatten();
    // The column's old names. A flattened column's are its set's `was` under
    // the prefix, and under the old prefix too, and its name under the old
    // prefix (S4-14).
    let mut was: Vec<(String, Span)> = Vec::new();
    match site {
        Site::Flat {
            prefix,
            prefix_span,
            old,
            ..
        } => {
            if let Some((w, _)) = &own_was {
                was.push((format!("{prefix}_{w}"), *prefix_span));
                if let Some(old) = old {
                    was.push((format!("{old}_{w}"), *prefix_span));
                }
            }
            if let Some(old) = old {
                was.push((format!("{old}_{own}"), *prefix_span));
            }
        }
        _ => was.extend(own_was),
    }
    let mut seen = Vec::new();
    was.retain(|(w, _)| {
        *w != name && !seen.contains(w) && {
            seen.push(w.clone());
            true
        }
    });
    for (old, old_span) in &was {
        // An old name may have uppercase letters: it's what the table has.
        e.check(check_name(old, true, "column", *old_span));
    }
    let (wrapper, inner) = unwrap(&field.ty);
    let option = is_option(inner);
    // R-1300: a model reads every field, and a `WriteOnly` has no reader.
    if holds_write_only(&field.ty) {
        e.push(syn::Error::new(
            field.ty.span(),
            format!(
                "`{path}` is a `morm::WriteOnly`, which has no reader, but a model reads \
                 every field. A write-only field belongs in a view: declare it here as its \
                 plain type and hide it from the view's reads with `read_hide`, which \
                 makes it `WriteOnly` in that view"
            ),
        ));
    }
    let where_ = |k: &str| {
        metas
            .iter()
            .find(|m| key(m).is_some_and(|i| i == k))
            .map_or(span, Spanned::span)
    };
    let mut refuse = |k: &str, message: String| e.push(syn::Error::new(where_(k), message));
    if pk && option {
        refuse(
            "pk",
            format!("primary key `{field_name}` can't be an `Option`: a key is never NULL"),
        );
    }
    if identity && option {
        refuse(
            "identity",
            format!("identity column `{field_name}` can't be an `Option`: it's never NULL"),
        );
    }
    if expr.is_some() {
        for k in [
            "default",
            "pk",
            "not_null",
            "generated",
            "identity",
            "deprecated",
            "auto_now",
            "db_set",
            "was",
        ] {
            if take(metas, k).ok().flatten().is_some() {
                refuse(
                    k,
                    format!(
                        "`{k}` doesn't go with `expr`: `{field_name}` is computed in SELECT, \
                         never stored or written"
                    ),
                );
            }
        }
    }
    if generated.is_some() {
        for k in ["default", "identity", "auto_now", "db_set"] {
            if take(metas, k).ok().flatten().is_some() {
                refuse(
                    k,
                    format!(
                        "`{k}` doesn't go with `generated`: Postgres computes `{field_name}` \
                         and it's never written"
                    ),
                );
            }
        }
    }
    if identity && default.is_some() {
        refuse(
            "default",
            format!("identity column `{field_name}` can't also have a `default`"),
        );
    }
    if deprecated && pk {
        refuse(
            "deprecated",
            format!("primary key `{field_name}` can't be `deprecated`"),
        );
    }
    // S6-17: Postgres 16 and later read hex, octal and binary integers and
    // `_` separators, Postgres 15 doesn't, and morm would skip the range
    // check on them; one spelling, decimal, on every field.
    let non_decimal = default.as_ref().filter(|(d, _)| non_decimal_number(d));
    if let Some((d, d_span)) = non_decimal {
        e.push(syn::Error::new(
            *d_span,
            format!(
                "`default = \"{d}\"` on `{path}` is a number in hex, octal or binary, or with \
                 `_` in it. Postgres 15, which morm supports, doesn't read these forms, and \
                 morm checks a number default only in decimal. Write it in decimal, without \
                 `_`"
            ),
        ));
    }
    let mut literal = default
        .as_ref()
        .and_then(|(d, s)| literal(d).map(|l| (l, *s)));
    // R-0775: Postgres rounds a number past a `numeric`'s scale, and pads
    // or cuts a string to a `char(n)`'s length or past a `varchar(n)`'s, so
    // the model's literal would differ from what it stores; and a literal
    // of the other kind on a text or `numeric` column is refused (question
    // 6).
    let mut refused = non_decimal.is_some();
    if let (Some(sql), Some((lit, d_span))) = (&sql, &literal)
        && let Some(why) = changed_on_the_way_in(sql, lit)
    {
        let written = default.as_ref().map_or("", |(d, _)| d.as_str());
        e.push(syn::Error::new(
            *d_span,
            format!("`default = \"{written}\"` on `{path}` {why}"),
        ));
        refused = true;
    }
    // S4-16: a quoted literal is read as written only on a column that keeps
    // text as written, or on the type the field's Rust type maps to when
    // there's no `sql`. On any other type (`jsonb`, the one-byte `"char"`, a
    // type morm doesn't know, a domain) Postgres may rewrite it on the way
    // in, so it counts as a non-literal default.
    let rewritten = match (&sql, &literal) {
        (Some(sql), Some((Literal::Str(_), _))) if !stores(sql).keeps_text() => Some(sql.clone()),
        _ => None,
    };
    if rewritten.is_some() {
        literal = None;
    }
    // R-0367, R-0775: a non-Option field is always sent, so a default
    // `Default` and `new` can't reproduce must be refused. An `OrDefault`
    // field's `Default` state sends nothing. A set leaves this to the model,
    // which knows whether it has `no_default`.
    if let Some((d, d_span)) = &default
        && !refused
        && literal.is_none()
        && !option
        && wrapper != Wrapper::OrDefault
        && !db_set
        && !no_default
        && !matches!(site, Site::Set)
    {
        let what = match &rewritten {
            Some(sql) => format!(
                "is a quoted string on `{sql}`, a type Postgres may rewrite text of on the way \
                 in (`jsonb` normalizes it, the one-byte `\"char\"` keeps its first byte, a \
                 domain applies its base type's rules), so morm reads a quoted default only on \
                 `text`, `citext`, `json`, `varchar`, `bpchar`, `char(n)` and `varchar(n)`, or \
                 with no `sql`. The generated `Default` and `new` can't agree with it"
            ),
            None => "isn't a literal (a number, `true`, `false` or a quoted string), so the \
                     generated `Default` and `new` can't agree with it"
                .to_owned(),
        };
        e.push(syn::Error::new(
            *d_span,
            format!(
                "`default = \"{d}\"` on `{path}` {what}, and a non-`Option` field is always \
                 sent. Mark the field `db_set` if Postgres always sets it, write it as \
                 `Option<T>` with `not_null` or as `morm::OrDefault<T>`, or add `no_default` \
                 to the model, so `new` takes it"
            ),
        ));
    }
    let comment = help.or_else(|| doc_comment(&field.attrs));
    let (emit_ty, flat) = match site {
        Site::Flat {
            path,
            index,
            position,
            ..
        } => (
            syn::parse_quote!(<#path as ::morm::__private::FlatColumn<#position>>::Ty),
            Some(*index),
        ),
        _ => (
            field.emit_ty.clone().unwrap_or_else(|| field.ty.clone()),
            None,
        ),
    };
    let field_ident = match site {
        Site::Flat { field: flat, .. } => (*flat).clone(),
        _ => field.ident.clone(),
    };
    let failed = e.0.is_some();
    if let Err(err) = e.finish() {
        errors.push(err);
    }
    (!failed).then(|| ColDef {
        field: field_ident,
        member: field.ident.clone(),
        ty: field.ty.clone(),
        emit_ty,
        ty_span: field.ty.span(),
        wrapper,
        option,
        path,
        flat,
        name,
        sql,
        sql_base,
        default_span: default.as_ref().map(|(_, s)| *s),
        default: default.map(|(d, _)| d),
        literal,
        pk,
        not_null,
        expr,
        generated,
        identity,
        deprecated,
        comment,
        auto_now,
        db_set,
        was: was.into_iter().map(|(w, _)| w).collect(),
        uuid_v7,
        metas: field.col.clone(),
        base: field.base.clone(),
    })
}

/// Whether `field` is `#[col(flatten)]`.
pub(crate) fn is_flatten(field: &FieldIr) -> bool {
    field
        .col
        .iter()
        .any(|m| key(m).is_some_and(|k| k == "flatten"))
}

/// A flattened field's set type: a plain path, such as `Address` or
/// `crate::shop::Address`.
fn flatten_path(field: &FieldIr) -> syn::Result<&syn::Path> {
    let refuse = || {
        syn::Error::new_spanned(
            &field.ty,
            format!(
                "`flatten` takes a `#[morm::columns]` struct, by its name or path, as in \
                 `{}: Address`; this type isn't one",
                field.ident
            ),
        )
    };
    match &field.ty {
        Type::Path(p)
            if p.qself.is_none()
                && p.path
                    .segments
                    .iter()
                    .all(|s| matches!(s.arguments, syn::PathArguments::None)) =>
        {
            Ok(&p.path)
        }
        _ => Err(refuse()),
    }
}

/// The fields a column set's macro handed back, by flattened field name.
fn flattened_args(ir: &StructIr) -> syn::Result<HashMap<String, Vec<FieldIr>>> {
    let mut out = HashMap::new();
    for meta in &ir.args {
        if !key(meta).is_some_and(|k| k == FLATTENED) {
            continue;
        }
        let Meta::List(list) = meta else {
            return Err(syn::Error::new_spanned(meta, "`__flatten` is morm's own"));
        };
        let (field, fields) = (|input: ParseStream<'_>| {
            let field: Ident = input.parse()?;
            input.parse::<Token![,]>()?;
            let named: syn::FieldsNamed = input.parse()?;
            let _ = input.parse::<Option<Token![,]>>()?;
            Ok((field, named))
        })
        .parse2(list.tokens.clone())?;
        out.insert(field.to_string(), fields_ir(fields)?);
    }
    Ok(out)
}

/// For a model or base with a flattened field whose set hasn't handed back
/// its fields yet, the call to the set's macro that does; `None` once every
/// one has, or when a flattened field's type isn't a path (which `parse`
/// refuses). A base asks where it's written, so its set's path resolves
/// there, and carries the fields to its models (S6-6).
pub(crate) fn flatten_callback(
    ir: &StructIr,
    args: &TokenStream,
    item: &TokenStream,
) -> Option<TokenStream> {
    let kind = match ir.kind {
        Kind::Model => quote::format_ident!("model"),
        Kind::Base => quote::format_ident!("base"),
        _ => return None,
    };
    let done = flattened_args(ir).ok()?;
    let field = ir
        .fields
        .iter()
        .find(|f| is_flatten(f) && !done.contains_key(&f.ident.to_string()))?;
    let path = flatten_path(field).ok()?;
    let name = &field.ident;
    Some(quote!(#path! { @morm_flatten #kind #name [#args] #item }))
}

/// Reads the model's options and its fields' (step 04's keys only).
pub(crate) fn parse(ir: &StructIr) -> syn::Result<ModelDef> {
    let mut errors = Errors::default();
    if !ir.generics.params.is_empty() || ir.generics.where_clause.is_some() {
        errors.push(syn::Error::new_spanned(
            &ir.generics,
            "a model can't be generic: it's one table's row type",
        ));
    }
    let args = &ir.args;
    let keep_case = errors.check(flag(args, "keep_case")).unwrap_or(false);
    let no_default = errors.check(flag(args, "no_default")).unwrap_or(false);
    let (table, table_span) = errors
        .check(text(args, "table"))
        .flatten()
        .unwrap_or_else(|| (snake_case(&ir.ident.to_string()), ir.ident.span()));
    errors.check(check_name(&table, keep_case, "table", table_span));
    let schema = errors.check(text(args, "schema")).flatten();
    if let Some((schema, span)) = &schema {
        errors.check(check_name(schema, keep_case, "schema", *span));
    }
    let was = errors.check(text(args, "was")).flatten();
    if let Some((old, span)) = &was {
        errors.check(check_name(old, true, "table", *span));
    }
    let mut ordering = Vec::new();
    if let Some((order, span)) = errors.check(text(args, "ordering")).flatten() {
        for item in order.split(',') {
            let item = item.trim();
            let (name, desc) = match item.strip_prefix('-') {
                Some(n) => (n.trim(), true),
                None => (item, false),
            };
            if name.is_empty() {
                errors.push(syn::Error::new(
                    span,
                    "`ordering` lists columns, each with `-` before it for descending, \
                     as in `ordering = \"name, -price\"`",
                ));
                break;
            }
            ordering.push((name.to_owned(), desc));
        }
    }
    let mut flattened = errors.check(flattened_args(ir)).unwrap_or_default();
    let mut cols = Vec::with_capacity(ir.fields.len());
    let mut items = Vec::with_capacity(ir.fields.len());
    let mut flats = Vec::new();
    for field in &ir.fields {
        if !is_flatten(field) {
            if let Some(col) = parse_col(field, &Site::Model, no_default, &mut errors) {
                items.push(ItemDef::Col(cols.len()));
                cols.push(col);
            }
            continue;
        }
        let mut ok = true;
        for meta in &field.col {
            let k = key(meta);
            if !k.is_some_and(|k| FLATTEN_KEYS.iter().any(|f| k == f)) {
                ok = false;
                errors.push(syn::Error::new_spanned(
                    meta,
                    "`flatten` takes only `name`, `was`, `groups` and `sudo` beside it: the set's columns take \
                     their options on the `#[morm::columns]` struct's fields",
                ));
            } else if k.is_some_and(|k| k == "flatten") && !matches!(meta, Meta::Path(_)) {
                ok = false;
                errors.push(syn::Error::new_spanned(
                    meta,
                    "`flatten` takes no value: write `flatten` on its own",
                ));
            }
        }
        // S4-14: the columns' prefix is `name`, or the field's own name, and
        // `was` is the prefix it had, so renaming the field can be a rename.
        let (prefix, prefix_span) = match errors.check(text(&field.col, "name")).flatten() {
            Some((p, span)) => (p, span),
            None => (bare(&field.ident), field.ident.span()),
        };
        if let Err(err) = check_prefix(&prefix, prefix_span) {
            ok = false;
            errors.push(err);
        }
        let old = errors.check(text(&field.col, "was")).flatten();
        if let Some((old, span)) = &old {
            // An old prefix may have uppercase letters: it's what the table has.
            if let Err(err) = check_name(old, true, "flattened field's old prefix", *span) {
                ok = false;
                errors.push(err);
            }
        }
        let Some(written) = errors.check(flatten_path(field)) else {
            continue;
        };
        // A base's set resolves where the base is written (S6-6).
        let path: Type = match &field.emit_ty {
            Some(ty) => ty.clone(),
            None => syn::parse_quote!(#written),
        };
        let path = &path;
        if !ok {
            continue;
        }
        let Some(set) = flattened.remove(&field.ident.to_string()) else {
            errors.push(syn::Error::new_spanned(
                &field.ty,
                format!(
                    "`{}`'s set didn't hand back its columns: is `{}` a `#[morm::columns]` \
                     struct?",
                    field.ident,
                    written.to_token_stream()
                ),
            ));
            continue;
        };
        if set.is_empty() {
            ok = false;
            errors.push(syn::Error::new_spanned(
                &field.ty,
                "a flattened set needs at least one column",
            ));
        }
        let start = cols.len();
        let index = flats.len();
        for (position, inner) in set.iter().enumerate() {
            let site = Site::Flat {
                field: &field.ident,
                prefix: &prefix,
                prefix_span,
                old: old.as_ref().map(|(o, _)| o.as_str()),
                path,
                index,
                position,
            };
            if let Some(col) = parse_col(inner, &site, no_default, &mut errors) {
                cols.push(col);
            } else {
                ok = false;
            }
        }
        if ok {
            items.push(ItemDef::Flat(index));
            flats.push(FlatDef {
                field: field.ident.clone(),
                path: path.clone(),
                cols: start..cols.len(),
            });
        } else {
            cols.truncate(start);
        }
    }
    // R-0120, R-0183: every result column has its own name, or a read by
    // name would take the first column of that name for both.
    for (i, col) in cols.iter().enumerate() {
        if let Some(other) = cols[..i].iter().find(|o| o.name == col.name) {
            errors.push(syn::Error::new(
                col.field.span(),
                format!(
                    "two columns are named `{}`: `{}` and `{}`. Every column a model reads, \
                     `expr` and `deprecated` ones included, needs its own name, or a read by \
                     name would give both fields one column's value",
                    col.name, other.path, col.path
                ),
            ));
        }
    }
    let pks = cols.iter().filter(|c| c.pk).count();
    if pks > MAX_PK_COLUMNS {
        errors.push(syn::Error::new(
            ir.ident.span(),
            format!("a primary key has at most {MAX_PK_COLUMNS} columns; this one has {pks}"),
        ));
    }
    errors.finish()?;
    Ok(ModelDef {
        table,
        schema: schema.map(|(s, _)| s),
        was: was.map(|(w, _)| w),
        ordering,
        no_default,
        cols,
        items,
        flats,
    })
}

/// One piece of SQL text: written out, or a constant known only once the
/// field's type is.
enum Part {
    Text(String),
    Const(TokenStream),
}

/// Builds SQL text from pieces, joined at compile time when any is a
/// constant.
#[derive(Default)]
pub(crate) struct Sql(Vec<Part>);

impl Sql {
    pub(crate) fn text(&mut self, s: &str) -> &mut Self {
        match self.0.last_mut() {
            Some(Part::Text(t)) => t.push_str(s),
            _ => self.0.push(Part::Text(s.to_owned())),
        }
        self
    }

    pub(crate) fn constant(&mut self, t: TokenStream) -> &mut Self {
        self.0.push(Part::Const(t));
        self
    }

    pub(crate) fn append(&mut self, other: &Sql) -> &mut Self {
        for part in &other.0 {
            match part {
                Part::Text(t) => self.text(t),
                Part::Const(c) => self.constant(c.clone()),
            };
        }
        self
    }

    /// A `&'static str` expression.
    pub(crate) fn tokens(&self) -> TokenStream {
        if self.0.iter().all(|p| matches!(p, Part::Text(_))) {
            let s: String = self
                .0
                .iter()
                .map(|p| match p {
                    Part::Text(t) => t.as_str(),
                    Part::Const(_) => "",
                })
                .collect();
            return quote!(#s);
        }
        let parts = self.0.iter().map(|p| match p {
            Part::Text(t) => quote!(#t),
            Part::Const(c) => c.clone(),
        });
        quote!({
            const PARTS: &[&str] = &[#(#parts),*];
            const LEN: usize = ::morm::__private::join_len(PARTS);
            const BYTES: &[u8] = &::morm::__private::join::<LEN>(PARTS);
            ::morm::__private::utf8(BYTES)
        })
    }
}

pub(crate) fn sql_type(col: &ColDef) -> TokenStream {
    let ty = &col.emit_ty;
    quote!(<#ty as ::morm::SqlType>)
}

/// The type a field's value has inside its wrapper.
pub(crate) fn value_ty(col: &ColDef) -> TokenStream {
    let ty = &col.emit_ty;
    match col.wrapper {
        Wrapper::None => ty.to_token_stream(),
        _ => quote!(<#ty as ::morm::__private::Wrapper>::Inner),
    }
}

/// A parameter bound through `col`'s field: `($n::cast)`, the cast its
/// column's type, an explicit `sql` included, with no length, precision or
/// scale (R-1207, R-1212).
fn param(sql: &mut Sql, n: usize, col: &ColDef) {
    let t = sql_type(col);
    sql.text(&format!("(${n}::"));
    match &col.sql {
        Some(s) => sql.text(&column_type(s).cast),
        None => sql.constant(quote!(#t::CAST)),
    };
    sql.text(")");
}

/// A result column's read cast, a constant expression: `READ_AS`, or `text`
/// for a type with a text form on a column type that isn't a Postgres
/// built-in, such as `citext`, `ltree` or a domain (R-1241), so the driver
/// never looks the type up.
fn read_as(col: &ColDef) -> TokenStream {
    let t = sql_type(col);
    match col.sql.as_deref().map(column_type) {
        Some(ct) if !morm_core::cast::is_built_in(&ct.element) => {
            let text = if ct.list { "text[]" } else { "text" };
            quote!(if #t::TEXT_FORM { #text } else { #t::READ_AS })
        }
        _ => quote!(#t::READ_AS),
    }
}

/// `Model::__LOOKUPS` (S15-14): each read column's type the driver must
/// know before an unnamed run reads rows, its column type when the column
/// has no read cast, else `""`; a built-in one is skipped when it's read.
pub(crate) fn lookups<'a>(cols: impl Iterator<Item = &'a ColDef>) -> TokenStream {
    let each = cols.map(|col| {
        let t = sql_type(col);
        let read_as = read_as(col);
        let cast = match &col.sql {
            Some(s) => {
                let cast = column_type(s).cast;
                quote!(#cast)
            }
            None => quote!(#t::CAST),
        };
        quote!(::morm::__private::lookup_type(#read_as, #cast))
    });
    quote!(::core::option::Option::Some(&[#(#each),*]))
}

/// One result column with its read cast, as `SELECT` and `RETURNING` list it.
pub(crate) fn result_column(sql: &mut Sql, col: &ColDef) {
    match &col.expr {
        Some(expr) => {
            sql.text(&format!("({expr})"));
            if let Some(ty) = &col.sql {
                sql.text(&format!("::{ty}"));
            }
        }
        None => {
            sql.text(&quote_ident(&col.name));
        }
    }
    let read_as = read_as(col);
    sql.constant(quote!(::morm::__private::cast_sep(#read_as)))
        .constant(read_as);
    if col.expr.is_some() {
        sql.text(&format!(" AS {}", quote_ident(&col.name)));
    }
}

pub(crate) fn column_list<'a>(sql: &mut Sql, cols: impl Iterator<Item = &'a ColDef>) {
    for (i, col) in cols.enumerate() {
        if i > 0 {
            sql.text(", ");
        }
        result_column(sql, col);
    }
}

/// `"a" = ($1::cast) AND "b" = ($2::cast)` over the primary key.
pub(crate) fn pk_condition(sql: &mut Sql, def: &ModelDef) {
    for (i, col) in def.cols.iter().filter(|c| c.pk).enumerate() {
        if i > 0 {
            sql.text(" AND ");
        }
        sql.text(&format!("{} = ", quote_ident(&col.name)));
        param(sql, i + 1, col);
    }
}

/// The SQL constants (R-0214).
struct Statements {
    select: Sql,
    get: Option<Sql>,
    insert: Sql,
    delete: Option<Sql>,
    returning: Sql,
    order_by: String,
    auto_now: String,
}

fn statements(def: &ModelDef) -> Statements {
    let table = def.qualified();
    let mut select = Sql::default();
    column_list(&mut select, def.cols.iter().filter(|c| c.read()));
    let has_pk = def.cols.iter().any(|c| c.pk);
    let get = has_pk.then(|| {
        let mut get = Sql::default();
        get.text("SELECT ")
            .append(&select)
            .text(&format!(" FROM {table} WHERE "));
        pk_condition(&mut get, def);
        get
    });
    let delete = has_pk.then(|| {
        let mut delete = Sql::default();
        delete.text(&format!("DELETE FROM {table} WHERE "));
        pk_condition(&mut delete, def);
        delete
    });
    let sent: Vec<&ColDef> = def.cols.iter().filter(|c| c.inserted()).collect();
    let mut insert = Sql::default();
    if sent.is_empty() {
        insert.text(&format!("INSERT INTO {table} DEFAULT VALUES"));
    } else {
        let names: Vec<String> = sent.iter().map(|c| quote_ident(&c.name)).collect();
        insert.text(&format!(
            "INSERT INTO {table} ({}) VALUES (",
            names.join(", ")
        ));
        for (i, col) in sent.iter().enumerate() {
            if i > 0 {
                insert.text(", ");
            }
            param(&mut insert, i + 1, col);
        }
        insert.text(")");
    }
    let mut returning = Sql::default();
    if def.cols.iter().any(ColDef::returned) {
        returning.text("RETURNING ");
        column_list(&mut returning, def.cols.iter().filter(|c| c.returned()));
    }
    let order_by = order_by(def);
    let auto_now: Vec<String> = def
        .cols
        .iter()
        .filter(|c| c.auto_now && c.writable() && !c.deprecated)
        .map(|c| format!("{} = now()", quote_ident(&c.name)))
        .collect();
    Statements {
        select,
        get,
        insert,
        delete,
        returning,
        order_by,
        auto_now: auto_now.join(", "),
    }
}

/// The model's default sort, `ORDER BY ..`, or empty when it has none.
pub(crate) fn order_by(def: &ModelDef) -> String {
    if def.ordering.is_empty() {
        return String::new();
    }
    let items: Vec<String> = def
        .ordering
        .iter()
        .map(|(name, desc)| {
            let dir = if *desc { " DESC" } else { "" };
            format!("{}{dir}", quote_ident(name))
        })
        .collect();
    format!("ORDER BY {}", items.join(", "))
}

/// Step 15's per-column read items (R-0217, R-1309): each read column's
/// name, its source in a select list (the quoted name, or `(expr)::type`
/// for a computed column) and its read cast (`::text` or empty), for
/// `__private::Reads`.
pub(crate) fn read_items<'a>(cols: impl Iterator<Item = &'a ColDef>) -> Vec<TokenStream> {
    cols.map(|c| {
        let name = &c.name;
        let source = match &c.expr {
            Some(expr) => match &c.sql {
                Some(ty) => format!("({expr})::{ty}"),
                None => format!("({expr})"),
            },
            None => quote_ident(&c.name),
        };
        let mut cast = Sql::default();
        let t = sql_type(c);
        let read_as = match c.sql.as_deref().map(column_type) {
            Some(ct) if !morm_core::cast::is_built_in(&ct.element) => {
                let text = if ct.list { "text[]" } else { "text" };
                quote!(if #t::TEXT_FORM { #text } else { #t::READ_AS })
            }
            _ => quote!(#t::READ_AS),
        };
        cast.constant(quote!(::morm::__private::cast_sep(#read_as)))
            .constant(read_as);
        let cast = cast.tokens();
        quote!((#name, #source, #cast))
    })
    .collect()
}

/// `__decoders`' body over the read columns in `cols`, in select order
/// (R-1309): `None` when each column's type is the one its field was built
/// against, else one slot per column, at its position, with its real type.
pub(crate) fn decoders_body<'a>(cols: impl Iterator<Item = &'a ColDef>) -> TokenStream {
    let checks: Vec<TokenStream> = cols
        .enumerate()
        .map(|(i, c)| {
            let ty = &c.emit_ty;
            let code = crate::model_types::read_code(c);
            quote!(::morm::__private::Probe::<#ty>::accepts::<{ #code }>(columns[#i].type_()))
        })
        .collect();
    let n = checks.len();
    quote!(
        #[allow(unused_imports)]
        use ::morm::__private::ReadFromSql as _;
        if columns.len() != #n || (true #(&& #checks)*) {
            return ::core::option::Option::None;
        }
        ::core::option::Option::Some(::morm::__private::decoders_of(columns))
    )
}

/// `__decoders_named`' body over the read columns in `cols`, in select order
/// (S15-5): each field's column found by name, in a row whose columns may be
/// in any order or more numerous (`SELECT *`). `None` when a column is
/// missing, which `from_row_named` then names, or when each found column's
/// type is the one its field was built against, so the row reads through
/// `from_row_named`; else one slot per field at its column's position, with
/// its real type, for `from_row_as`.
pub(crate) fn decoders_named_body<'a>(cols: impl Iterator<Item = &'a ColDef>) -> TokenStream {
    let mut finds = Vec::new();
    let mut slots = Vec::new();
    for (i, c) in cols.enumerate() {
        let at = format_ident!("at_{i}");
        let (ty, name) = (&c.emit_ty, &c.name);
        let code = crate::model_types::read_code(c);
        finds.push(quote!(
            let #at = columns.iter().position(|c| c.name() == #name)?;
            changed |= !::morm::__private::Probe::<#ty>::accepts::<{ #code }>(columns[#at].type_());
        ));
        slots.push(quote!(::morm::DecodeSlot {
            column: #at,
            ty: ::core::clone::Clone::clone(columns[#at].type_()),
        }));
    }
    quote!(
        #[allow(unused_imports)]
        use ::morm::__private::ReadFromSql as _;
        #[allow(unused_mut)]
        let mut changed = false;
        #(#finds)*
        if !changed {
            return ::core::option::Option::None;
        }
        ::core::option::Option::Some(::morm::Decoders::from_slots(::std::boxed::Box::new([
            #(#slots),*
        ])))
    )
}

/// The type a literal is checked against: the field's value type, inside
/// `OrDefault` and `Option` too.
fn held_ty(col: &ColDef) -> TokenStream {
    let ty = value_ty(col);
    if col.option {
        quote!(<#ty as ::morm::__private::Wrapper>::Inner)
    } else {
        ty
    }
}

/// Whether the literal is written into the field by `Default` and `new`, as
/// far as the type as written shows. An `Option` behind a type alias isn't
/// seen here: [`fills_tokens`] says it for the type itself.
fn fills(col: &ColDef) -> bool {
    !(col.option || col.db_set || col.wrapper == Wrapper::OrDefault)
}

/// Whether the literal is written into the field by `Default` and `new`, as
/// a `bool` const expression: not when the field's type is an `Option`,
/// however it's spelled, which leaves the literal to the database as an
/// `Option` written out does (S6-9).
fn fills_tokens(col: &ColDef) -> TokenStream {
    if fills(col) {
        let probe = probe_nullable(col);
        quote!((!#probe))
    } else {
        quote!(false)
    }
}

/// A literal default as a Rust expression of the field's value type,
/// spanned at the `default` so a type that can't take it points there. A
/// number goes through `DefaultLiteral` (S4-1), so it reaches any type that
/// implements it, not only Rust's own numbers, and a quoted string through
/// `DefaultText`, which only morm's text types implement (question 7).
fn literal_tokens(col: &ColDef) -> Option<TokenStream> {
    let (lit, span) = col.literal.as_ref()?;
    let tokens = match lit {
        Literal::Number(n) => {
            let ty = value_ty(col);
            match n.magnitude() {
                Some(m) => {
                    let negative = n.negative;
                    quote!(<#ty as ::morm::__private::DefaultLiteral>::int(#negative, #m))
                }
                None => {
                    let text = n.text();
                    quote!(<#ty as ::morm::__private::DefaultLiteral>::decimal(#text))
                }
            }
        }
        Literal::Bool(b) => {
            let ty = value_ty(col);
            quote!(<#ty as ::morm::__private::DefaultBool>::boolean(#b))
        }
        Literal::Str(s) => {
            let ty = value_ty(col);
            quote!(<#ty as ::morm::__private::DefaultText>::text(#s))
        }
    };
    Some(respan(tokens, *span))
}

/// S6-15: a literal default `Default` and `new` don't hold (on an `Option`
/// field, however it's spelled, an `OrDefault` one or a `db_set` one) is
/// still checked to be of its column's kind, as the field written without
/// `Option` is: a bare number on a numeric column, `true` or `false` on a
/// `boolean` one, quoted text on neither. The column is the `sql`, or the
/// type the field maps to; one morm doesn't know takes any literal, and
/// Postgres decides.
fn kind_check(col: &ColDef) -> Option<TokenStream> {
    let (lit, span) = col.literal.as_ref()?;
    let written = col.default.as_deref().unwrap_or_default().trim();
    let field = &col.path;
    let (kind, what) = match lit {
        Literal::Number(_) => (0u8, "a bare number, and its column isn't numeric"),
        Literal::Bool(_) => (1u8, "`true` or `false`, and its column isn't `boolean`"),
        Literal::Str(_) => (2u8, "quoted text, and its column is numeric or `boolean`"),
    };
    let message = format!(
        "`default = \"{written}\"` on `{field}` is {what}, so Postgres would refuse the table or \
         read the default by rules of its own. Write a default of the column's kind: a bare \
         number on a numeric column, `true` or `false` on a `boolean` one, and quoted text on \
         any other"
    );
    let column = match &col.sql {
        Some(sql) => {
            let canonical = crate::sql_type::canonical_type(sql);
            quote!(#canonical)
        }
        None => inferred_column(col),
    };
    let fills_now = fills_tokens(col);
    // The default's text may hold braces, so it isn't the format string.
    Some(respan(
        quote!(
            const _: () = ::core::assert!(
                #fills_now || ::morm::__private::default_kind_fits(#column, #kind),
                "{}",
                #message
            );
        ),
        *span,
    ))
}

/// Step 06's open question (a): an integer literal default `Default` and
/// `new` don't hold (on an `Option` field, however it's spelled, an
/// `OrDefault` one or a `db_set` one) is still checked against the range
/// Postgres stores, written in decimal (`100000`, `-1`, `1e10`; S6-17
/// refuses the other forms): its column's, for `int2`, `int4` and `int8`, and its
/// field type's own, which the column's range CHECK holds an integer type
/// to (`-1` on `Option<u8>`). The column is the `sql`, or the type the field
/// maps to; on one morm doesn't know, Postgres decides, as for S6-15. A
/// number with digits after the point is left to Postgres, where an
/// integer column rounds it; on a `numeric` column with a scale R-0775
/// refuses it at compile time, and on one with no scale the range CHECK
/// refuses the row.
fn int_range_check(col: &ColDef) -> Option<TokenStream> {
    let (Literal::Number(n), span) = col.literal.as_ref()? else {
        return None;
    };
    if !n.fraction.is_empty() {
        return None;
    }
    let written = col.default.as_deref().unwrap_or_default().trim();
    let field = &col.path;
    let (magnitude, huge) = match n.magnitude() {
        Some(m) => (m, false),
        None => (u128::MAX, true),
    };
    let negative = n.negative;
    let column = match &col.sql {
        Some(sql) => {
            let canonical = crate::sql_type::canonical_type(sql);
            quote!(#canonical)
        }
        None => inferred_column(col),
    };
    let kind = crate::model_types::probe(col, "KIND");
    let fills_now = fills_tokens(col);
    let message = format!(
        "`default = \"{written}\"` on `{field}` is past the range Postgres stores in its column: \
         its column type's, or the range CHECK that holds the column to the field type's \
         range, so the first insert that uses the default fails. Write a default within the \
         field type's range"
    );
    Some(respan(
        quote!(
            const _: () = ::core::assert!(
                #fills_now
                    || ::morm::__private::int_default_fits(
                        #column, #kind, #negative, #magnitude, #huge
                    ),
                "{}",
                #message
            );
        ),
        *span,
    ))
}

/// The compile-time checks on a literal default (R-0367, R-0775): for a
/// quoted one with no `sql` that `Default` and `new` hold, that the column
/// the field's type maps to keeps text as written (question 7); for a
/// number, that the field's type holds it exactly where it's written into
/// the field, and on any field, that a float column rounds it as the field's
/// type does (S4-17, S4-22).
fn literal_check(col: &ColDef) -> Option<TokenStream> {
    let written = col.default.as_deref().unwrap_or_default().trim();
    let field = &col.path;
    let (n, span) = match col.literal.as_ref()? {
        (Literal::Number(n), span) => (n, span),
        (Literal::Str(_), span) if col.sql.is_none() && fills(col) => {
            let cast = sql_type(col);
            let fills = fills_tokens(col);
            let message = format!(
                "`default = \"{written}\"` on `{field}` is a quoted string with no `sql`, so the \
                 column is the type `{field}`'s Rust type maps to, and that isn't one Postgres \
                 keeps text in as written (`text`, `citext`, `json`, `varchar` or `bpchar`), so \
                 the model's default wouldn't be what the database holds. Write the field as \
                 `Option<T>` with `not_null` or as `morm::OrDefault<T>`, so the database fills \
                 it, or mark it `db_set` if Postgres always sets it"
            );
            // The default's text may hold braces, so it isn't the format
            // string.
            return Some(respan(
                quote!(
                    const _: () = ::core::assert!(
                        !#fills || ::morm::__private::keeps_text(#cast::CAST),
                        "{}",
                        #message
                    );
                ),
                *span,
            ));
        }
        _ => return None,
    };
    let ty = held_ty(col);
    let fills_now = fills_tokens(col);
    // S4-11: a float's check is by value. The literal rounded to each
    // float, as Postgres's `float4in` and `float8in` round it, must be
    // finite, and not zero unless the literal is.
    let text = n.text();
    let zero = n.whole.is_empty() && n.fraction.is_empty();
    let as_f32 = text
        .parse::<f32>()
        .is_ok_and(|v| v.is_finite() && (zero || v != 0.0));
    let as_f64 = text
        .parse::<f64>()
        .is_ok_and(|v| v.is_finite() && (zero || v != 0.0));
    let fit = quote!(::morm::__private::FloatFit { f32: #as_f32, f64: #as_f64 });
    let check = match n.magnitude() {
        Some(m) => {
            let negative = n.negative;
            let message = format!(
                "`default = \"{written}\"` doesn't fit `{field}`'s type: it holds no such \
                 integer, or for a float, the number is past its range"
            );
            quote!(::core::assert!(
                !#fills_now || ::morm::__private::takes_int::<#ty>(#negative, #m, #fit),
                #message
            ))
        }
        None => {
            let (whole, scale, total) = n.digits();
            let message = format!(
                "`default = \"{written}\"` isn't held exactly by `{field}`'s type: it holds \
                 too few digits, before or after the point, or for a float, the number is past \
                 its range or so small it would be zero"
            );
            quote!(::core::assert!(
                !#fills_now
                    || ::morm::__private::takes_decimal::<#ty>(#whole, #scale, #total, #fit),
                #message
            ))
        }
    };
    // The check above only where the literal is written into the field.
    let check = fills(col).then(|| quote!(const _: () = #check;));
    // S4-17: on a `real` or `double precision` column, Postgres rounds the
    // literal to that float, so a type that rounds to the other one must
    // give the same value: the nearest `f32`, widened, must be the nearest
    // `f64`. A literal past `f32`'s range is left to the check above on an
    // `f32` field, and refused here on an `f64` one, as `real` refuses it.
    // S4-22: this runs on every field, as the scale and length checks do;
    // where the check above doesn't run, a literal past `f32`'s range is
    // refused here, on an `f32` field on `double precision` and on any
    // field on `real`. There, the field's type rounds as its `SqlType::CAST`
    // says (S4-25).
    let column = col.sql.as_deref().and_then(float_column).map(|column| {
        let narrow = text
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && (zero || *v != 0.0))
            .map(f64::from);
        let wide = text.parse::<f64>().ok();
        let differs = |narrow: f64| {
            format!(
                "the column is `{}`, which holds it as `{}`, and a field that rounds to `{}` \
                 holds it as `{}`, so the model's default wouldn't be what the database holds",
                column.name(),
                match column {
                    FloatColumn::Real => narrow,
                    FloatColumn::Double => wide.unwrap_or(narrow),
                },
                column.other(),
                match column {
                    FloatColumn::Real => wide.unwrap_or(narrow),
                    FloatColumn::Double => narrow,
                },
            )
        };
        let past_real = format!(
            "`default = \"{written}\"` on `{field}` is past the range of `real`, the column's \
             type, so Postgres refuses it. Write a default within `real`'s range"
        );
        if narrow.is_none() && column == FloatColumn::Real && !fills(col) {
            return quote!(
                const _: () = ::core::panic!(#past_real);
            );
        }
        // An `Option` behind an alias, as an `Option` written out (S6-9).
        let past_real_alias =
            (narrow.is_none() && column == FloatColumn::Real && fills(col)).then(|| {
                quote!(
                    const _: () = ::core::assert!(#fills_now, #past_real);
                )
            });
        let (rounds, same, message) = match (column, narrow) {
            // Past `f32`'s range: the range check refuses it on an `f32`
            // field that holds the literal, and an `f64` one holds it as
            // `double precision` does.
            (FloatColumn::Double, None) => (
                quote!(ToF64),
                fills_now.clone(),
                format!(
                    "`default = \"{written}\"` on `{field}` is past the range of `f32`, or so \
                     small it would be zero as one, so a field that rounds to `f32` can't hold \
                     what the `double precision` column does. Write a default within `f32`'s \
                     range, or make the field `f64`"
                ),
            ),
            (FloatColumn::Double, Some(narrow)) => (
                quote!(ToF64),
                same_tokens(Some(narrow) == wide),
                format!(
                    "`default = \"{written}\"` on `{field}`: {}. Write the default as an `f32` \
                     holds it, `default = \"{narrow}\"`, or make the field `f64`",
                    differs(narrow)
                ),
            ),
            (FloatColumn::Real, None) => (quote!(ToF32), quote!(false), past_real),
            (FloatColumn::Real, Some(narrow)) => (
                quote!(ToF32),
                same_tokens(Some(narrow) == wide),
                format!(
                    "`default = \"{written}\"` on `{field}`: {}. Write the default as `real` \
                     holds it, `default = \"{narrow}\"`, or make the field `f32`",
                    differs(narrow)
                ),
            ),
        };
        // S4-25: a field that doesn't hold the literal needn't take one, so
        // its type's rounding is read from its `SqlType::CAST`, not from
        // `DefaultLiteral`.
        // An `Option` behind an alias reads it from its `SqlType::CAST`
        // too, as an `Option` written out (S6-9).
        let by_cast = quote!(::morm::__private::cast_rounds_as_column(
            <#ty as ::morm::SqlType>::CAST,
            ::morm::__private::Rounds::#rounds,
            #same
        ));
        let agrees = if fills(col) {
            quote!(
                if #fills_now {
                    ::morm::__private::rounds_as_column::<#ty>(
                        ::morm::__private::Rounds::#rounds,
                        #same
                    )
                } else {
                    #by_cast
                }
            )
        } else {
            by_cast
        };
        quote!(
            #past_real_alias
            const _: () = ::core::assert!(#agrees, #message);
        )
    });
    Some(respan(quote!(#check #column), *span))
}

/// A `bool` the macro knows, as tokens.
fn same_tokens(b: bool) -> TokenStream {
    quote!(#b)
}

/// `tokens` with every span set to `span`.
pub(crate) fn respan(tokens: TokenStream, span: Span) -> TokenStream {
    tokens
        .into_iter()
        .map(|mut tree| {
            if let TokenTree::Group(g) = &tree {
                let mut group = Group::new(g.delimiter(), respan(g.stream(), span));
                group.set_span(span);
                tree = TokenTree::Group(group);
            } else {
                tree.set_span(span);
            }
            tree
        })
        .collect()
}

/// The value `Default` and `new` give a field that isn't an argument, and
/// reads give a `deprecated` one: `OrDefault::Default`, `None` for an
/// `Option`, the literal default, or the type's own `Default`. A `db_set`
/// field's value is never sent, so it takes the type's `Default`. The call
/// to `Default` is spanned at the field's type, so a type without one is
/// refused there, with why (S4-2).
pub(crate) fn default_value(col: &ColDef) -> TokenStream {
    let inner = if col.uuid_v7 {
        quote!(::morm::__private::uuid_v7())
    } else if col.option {
        quote!(::core::option::Option::None)
    } else if let Some(lit) = (!col.db_set).then(|| literal_tokens(col)).flatten() {
        lit
    } else {
        let ty = value_ty(col);
        let call = if col.required() {
            quote!(<#ty as ::morm::__private::DefaultForModel>::model_default())
        } else {
            quote!(<#ty as ::morm::__private::DefaultForUnsent>::unsent())
        };
        respan(call, col.ty_span)
    };
    match col.wrapper {
        Wrapper::None => inner,
        Wrapper::OrDefault => quote!(::morm::OrDefault::Default),
    }
}

pub(crate) fn opt_str(s: Option<&String>) -> TokenStream {
    match s {
        Some(s) => quote!(::core::option::Option::Some(#s)),
        None => quote!(::core::option::Option::None),
    }
}

fn names_slice(s: Option<&String>) -> TokenStream {
    match s {
        Some(s) => quote!(&[#s]),
        None => quote!(&[]),
    }
}

/// The column type a field with no `sql` maps to, as a const expression:
/// its `SqlType::CAST`, or for an integer type the smallest column that
/// holds it, such as `numeric(20,0)` for `u64` (R-0190), as
/// `morm::__private::Probe` gives it.
fn inferred_column(c: &ColDef) -> TokenStream {
    let ty = value_ty(c);
    quote!({
        #[allow(unused_imports)]
        use ::morm::__private::NotRanged as _;
        ::morm::__private::Probe::<#ty>::COLUMN
    })
}

/// The column's type for comparing it with another (R-0167, R-0224), as a
/// const expression: its `sql` as Postgres's catalog names it, or the type
/// its field maps to. An `sql` morm doesn't know is compared as its
/// `sql_base`, or with none is `?` and its name, which matches any type, so
/// Postgres decides when step 30 builds it (S6-11).
pub(crate) fn column_sql_tokens(c: &ColDef) -> TokenStream {
    use crate::sql_type::{canonical_type, is_known_type};
    match &c.sql {
        Some(s) => {
            let canonical = canonical_type(s);
            let compared = match &c.sql_base {
                _ if is_known_type(&canonical) => canonical,
                Some(base) => canonical_type(base),
                None => format!("?{canonical}"),
            };
            quote!(#compared)
        }
        // R-0961: a `PgDomain` compares as its base type.
        None => {
            let ty = value_ty(c);
            let column = inferred_column(c);
            quote!({
                #[allow(unused_imports)]
                use ::morm::__private::NotDomain as _;
                const DOMAIN: &str = ::morm::__private::Probe::<#ty>::COMPARED;
                if DOMAIN.is_empty() { #column } else { DOMAIN }
            })
        }
    }
}

/// The schema metadata (R-0223), kept only in `morm-mgr`'s build.
fn metadata(ir: &StructIr, def: &ModelDef) -> TokenStream {
    let ident = &ir.ident;
    let rust_name = ident.to_string();
    let table = &def.table;
    let meta = quote!(::morm::__private::meta);
    let columns = def.cols.iter().filter(|c| c.stored()).map(|c| {
        let name = &c.name;
        let field = &c.path;
        // With no `sql`, the column the field's type maps to: its
        // `SqlType::CAST`, or for an integer type the smallest column that
        // holds it, such as `numeric(20,0)` for `u64` (R-0190), as
        // `morm::__private::Probe` gives it.
        let sql_type = match &c.sql {
            Some(s) => quote!(#s),
            None => inferred_column(c),
        };
        let nullable = nullable_tokens(c);
        let default = opt_str(c.default.as_ref());
        let identity = c.identity;
        let generated = opt_str(c.generated.as_ref());
        let was = &c.was;
        let was = quote!(&[#(#was),*]);
        let comment = opt_str(c.comment.as_ref());
        // An enum's labels, from its field type (step 28's manifest).
        let labels = self::sql_type(c);
        // What `lint` reads: `#[col(secret)]` (R-0263), and whether the
        // field is a `Decimal` (R-0427).
        let secret = crate::views::secret(c);
        let ty = value_ty(c);
        let decimal = quote!({
            #[allow(unused_imports)]
            use ::morm::__private::NotDecimal as _;
            ::morm::__private::Probe::<#ty>::DECIMAL
        });
        quote!(#meta::ColumnMeta {
            name: #name,
            field: #field,
            sql_type: #sql_type,
            nullable: #nullable,
            default: #default,
            identity: #identity,
            generated: #generated,
            was: #was,
            comment: #comment,
            labels: #labels::LABELS,
            secret: #secret,
            decimal: #decimal,
        })
    });
    let pk = def.cols.iter().filter(|c| c.pk).map(|c| &c.name);
    let was = names_slice(def.was.as_ref());
    // Each feature's column constraints (`Feature::constraints`), then step
    // 06's: unique constraints, foreign keys and CHECKs, and its indexes,
    // options and comment.
    let checks = crate::expand::constraints(def);
    let schema_meta = crate::schema::meta(ir, def);
    let own = &schema_meta.constraints;
    let indexes = &schema_meta.indexes;
    let index_names = &schema_meta.index_names;
    let schema = opt_str(def.schema.as_ref());
    let comment = opt_str(doc_comment(&ir.attrs).as_ref());
    let extensions = &schema_meta.extensions;
    let storage = opt_str(schema_meta.storage.as_ref());
    quote!(::morm::__model_meta! {
        impl #ident {
            /// The model's schema metadata: built only into `morm-mgr`.
            #[doc(hidden)]
            pub const __MORM_META: #meta::ModelMeta = #meta::ModelMeta {
                rust_name: #rust_name,
                schema: #schema,
                table: #table,
                columns: &[#(#columns),*],
                primary_key: &[#(#pk),*],
                indexes: &[#(#indexes),*],
                // R-0328, R-0329: every CHECK name a feature generates is
                // fitted to 63 bytes here, and a name two constraints or
                // indexes share is a compile error naming both.
                constraints: {
                    const ALL: &[::core::option::Option<#meta::ConstraintMeta>] =
                        &[#(#checks,)* #(::core::option::Option::Some(#own)),*];
                    const N: usize = ::morm::__private::count_checks(ALL);
                    const RAW: [#meta::ConstraintMeta; N] = ::morm::__private::checks::<N>(ALL);
                    const FITTED: &[::morm::__private::Fitted; N] =
                        &::morm::__private::fit_all::<N>(&RAW);
                    const CHECKS: [#meta::ConstraintMeta; N] =
                        ::morm::__private::fitted::<N>(RAW, FITTED);
                    const _: () = ::morm::__private::no_shared_name(
                        #rust_name,
                        &CHECKS,
                        &[#(#index_names),*],
                    );
                    &CHECKS
                },
                was: #was,
                comment: #comment,
                extensions: &[#(#extensions),*],
                storage: #storage,
            };
        }
    }
    // R-0046: registers the model in morm-mgr's distributed list, which
    // morm expands to nothing outside morm-mgr's build (proof 10).
    ::morm::__morm_register!(model #ident);)
}

/// `field: value` for each of the struct's fields, a flattened set built
/// through its hidden constructor from its columns' values.
fn fields_of(def: &ModelDef, value: &dyn Fn(usize, &ColDef) -> TokenStream) -> Vec<TokenStream> {
    def.items
        .iter()
        .map(|item| match *item {
            ItemDef::Col(i) => {
                let col = &def.cols[i];
                let f = &col.field;
                let v = value(i, col);
                quote!(#f: #v)
            }
            ItemDef::Flat(j) => {
                let flat = &def.flats[j];
                let (f, path) = (&flat.field, &flat.path);
                let values = flat.cols.clone().map(|i| value(i, &def.cols[i]));
                quote!(#f: <#path>::__morm_new(#(#values),*))
            }
        })
        .collect()
}

/// The Rust name of a field, without `r#`.
pub(crate) fn bare(ident: &Ident) -> String {
    let s = ident.to_string();
    s.strip_prefix("r#").unwrap_or(&s).to_owned()
}

/// The path of `c`'s marker type in `F`, for model `ident`: one per column
/// `F` holds, so each column is its own type (proof 8). A flattened set's
/// markers sit in a module named for its field.
pub(crate) fn marker(ident: &Ident, def: &ModelDef, c: &ColDef) -> TokenStream {
    let markers_mod = format_ident!("__morm_{}", ident);
    let m = &c.member;
    match c.flat {
        None => quote!(#markers_mod::#m),
        Some(j) => {
            let set = &def.flats[j].field;
            quote!(#markers_mod::#set::#m)
        }
    }
}

/// A key column's carrier, as a `&'static Type` const expression: the one
/// its `Column` in `F` holds (R-1222).
pub(crate) fn key_carrier(c: &ColDef) -> TokenStream {
    let v = column_value(c);
    let ty = &c.emit_ty;
    quote!({
        const COLUMN: ::morm::Column<(), #ty, ()> = #v;
        COLUMN.carrier()
    })
}

/// `c`'s `Column` value in `F`: its name, casts and carriers (R-1207,
/// R-0186). A view's `F` builds its columns the same way.
pub(crate) fn column_value(c: &ColDef) -> TokenStream {
    let name = &c.name;
    let t = sql_type(c);
    let ty = quote!(::morm::__private::tokio_postgres::types::Type);
    // A const's own `&` lives for 'static; one in a call's argument
    // wouldn't, since a Type has a destructor.
    // A list field's column has list cast "" and list carrier
    // `unknown`, where its type's would refuse a list of lists
    // (`contracts.md`'s `Column`, R-0186).
    let field_ty = &c.emit_ty;
    let probe = quote!(::morm::__private::Probe::<#field_ty>);
    let Some(sql) = &c.sql else {
        return quote!({
            #[allow(unused_imports)]
            use ::morm::__private::ListOf as _;
            const CARRIER: &#ty = &#t::CARRIER;
            const LIST_CARRIER: &#ty = #probe::LIST_CARRIER;
            ::morm::Column::new(#name, #t::CAST, #probe::LIST_CAST, CARRIER, LIST_CARRIER)
        });
    };
    // R-1207: an explicit `sql`'s cast, and its type's built-in carrier;
    // a type with a text form goes as its own text carrier, cast to the
    // column's type, and so does any type on a type with no fixed OID.
    let ct = column_type(sql);
    let cast = &ct.cast;
    let list_cast = format!("{cast}[]");
    let builtin = |list: bool| match ct.carrier(list) {
        Some(name) => {
            let name = format_ident!("{name}");
            quote!(&#ty::#name)
        }
        None if list => quote!(#probe::LIST_CARRIER),
        None => quote!(&#t::CARRIER),
    };
    let (column_carrier, column_list_carrier) = (builtin(ct.list), builtin(true));
    quote!({
        #[allow(unused_imports)]
        use ::morm::__private::ListOf as _;
        const OWN: &#ty = &#t::CARRIER;
        const COLUMN: &#ty = #column_carrier;
        const CARRIER: &#ty = if #t::TEXT_FORM { OWN } else { COLUMN };
        const LIST_COLUMN: &#ty = #column_list_carrier;
        const LIST_CARRIER: &#ty = if #probe::LIST_CAST.is_empty() {
            #probe::LIST_CARRIER
        } else if #t::TEXT_FORM {
            &::morm::__private::tokio_postgres::types::Type::TEXT_ARRAY
        } else {
            LIST_COLUMN
        };
        // No list cast where the field's own has none: a list field, and a
        // `PgDomain` over a list, whose refused list `ListOf` turns into ""
        // (R-1241, S56-11).
        const LIST_CAST: &str = if #probe::LIST_CAST.is_empty() {
            ""
        } else {
            #list_cast
        };
        ::morm::Column::new(#name, #cast, LIST_CAST, CARRIER, LIST_CARRIER)
    })
}

/// Appends the core items for `ir`.
fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    let def = parse(ir)?;
    let ident = &ir.ident;
    let vis = &ir.vis;
    let markers_mod = format_ident!("__morm_{}", ident);
    let columns_ty = format_ident!("__{}Columns", ident);

    // F: one zero-sized marker per column, so each column is its own type
    // (proof 8), with the capability traits on it. A flattened set's markers
    // sit in a module named for its field.
    let marker = |c: &ColDef| marker(ident, &def, c);
    let own_markers = def
        .cols
        .iter()
        .filter(|c| c.read() && c.flat.is_none())
        .map(|c| &c.member);
    let flat_markers = def.flats.iter().map(|flat| {
        let set = &flat.field;
        let ms = def.cols[flat.cols.clone()].iter().map(|c| &c.member);
        quote!(
            pub mod #set {
                #(
                    /// The marker type of one column in `F`.
                    #[derive(Clone, Copy, Debug)]
                    pub struct #ms;
                )*
            }
        )
    });
    let caps = def.cols.iter().filter(|c| c.read()).map(|c| {
        let m = marker(c);
        let by = c.stored().then(|| quote!(impl ::morm::cap::By for #m {}));
        let set = c.writable().then(|| {
            quote!(
                impl ::morm::cap::Set for #m {}
                impl ::morm::cap::SetExpr for #m {}
            )
        });
        let read = crate::model_types::column_read(&m, c);
        quote!(#by #set #read)
    });
    let column_type = |c: &ColDef| {
        let ty = &c.emit_ty;
        let m = marker(c);
        quote!(::morm::Column<#ident, #ty, #m>)
    };
    let mut column_fields = Vec::new();
    let mut column_values = Vec::new();
    let mut flat_columns = Vec::new();
    for item in &def.items {
        match *item {
            ItemDef::Col(i) => {
                let c = &def.cols[i];
                if !c.read() {
                    continue;
                }
                let (f, t, v) = (&c.field, column_type(c), column_value(c));
                column_fields.push(quote!(pub #f: #t));
                column_values.push(quote!(#f: #v));
            }
            ItemDef::Flat(j) => {
                let flat = &def.flats[j];
                let f = &flat.field;
                let set_ty = format_ident!("__{}Columns_{}", ident, bare(f));
                let cols = &def.cols[flat.cols.clone()];
                let names: Vec<&Ident> = cols.iter().map(|c| &c.member).collect();
                let types = cols.iter().map(column_type);
                let values = cols.iter().map(column_value);
                flat_columns.push(quote!(
                    /// One flattened field's columns, as `F` holds them.
                    #[doc(hidden)]
                    #[allow(non_camel_case_types)]
                    #[derive(Clone, Copy, Debug)]
                    #vis struct #set_ty {
                        #(pub #names: #types,)*
                    }
                ));
                column_fields.push(quote!(pub #f: #set_ty));
                column_values.push(quote!(#f: #set_ty { #(#names: #values,)* }));
            }
        }
    }

    let st = statements(&def);
    let select = st.select.tokens();
    let insert = st.insert.tokens();
    let returning = st.returning.tokens();
    let order_by = &st.order_by;
    let auto_now = &st.auto_now;
    let get = st.get.as_ref().map(|get| {
        let get = get.tokens();
        quote!(
            /// Reads one row by primary key: `$1`, or `$1`, `$2`, .. for a
            /// composite key, in key order.
            pub const GET: &'static str = #get;
        )
    });
    let delete = st.delete.as_ref().map(|delete| {
        let delete = delete.tokens();
        quote!(
            /// Deletes one row by primary key, bound as `GET` binds it.
            pub const DELETE: &'static str = #delete;
        )
    });

    // Default and new (R-0218, R-0212, R-0367).
    let literal_checks = def
        .cols
        .iter()
        .flat_map(|c| [literal_check(c), kind_check(c), int_range_check(c)])
        .flatten()
        .chain(def.cols.iter().filter_map(nullability_checks));
    let defaults = fields_of(&def, &|_, c| default_value(c));
    let default_impl = (!def.no_default).then(|| {
        quote!(
            impl ::core::default::Default for #ident {
                fn default() -> Self {
                    #ident { #(#defaults),* }
                }
            }
        )
    });
    let mut args = Vec::new();
    let mut new_values = Vec::new();
    for item in &def.items {
        match *item {
            ItemDef::Col(i) => {
                let c = &def.cols[i];
                let (f, ty) = (&c.field, &c.emit_ty);
                if c.required() {
                    args.push(quote!(#f: #ty));
                    new_values.push(quote!(#f));
                } else {
                    let v = default_value(c);
                    new_values.push(quote!(#f: #v));
                }
            }
            ItemDef::Flat(j) => {
                // A set with a column only `new` can fill is an argument
                // whole; otherwise it's filled column by column.
                let flat = &def.flats[j];
                let (f, path) = (&flat.field, &flat.path);
                let cols = &def.cols[flat.cols.clone()];
                if cols.iter().any(ColDef::required) {
                    args.push(quote!(#f: #path));
                    new_values.push(quote!(#f));
                } else {
                    let values = cols.iter().map(default_value);
                    new_values.push(quote!(#f: <#path>::__morm_new(#(#values),*)));
                }
            }
        }
    }

    // Debug, Serialize and Deserialize are the views feature's (step 07),
    // since `secret` changes them.

    // Model and HasPk.
    let pk: Vec<&ColDef> = def.cols.iter().filter(|c| c.pk).collect();
    let pk_ty = match pk.as_slice() {
        [] => quote!(()),
        [one] => one.emit_ty.to_token_stream(),
        many => {
            let tys = many.iter().map(|c| &c.emit_ty);
            quote!((#(#tys,)*))
        }
    };
    let get_text = st.get.as_ref().map(Sql::tokens);
    let has_pk = (!pk.is_empty()).then(|| {
        let carriers = pk.iter().map(|c| key_carrier(c));
        quote!(
            impl ::morm::HasPk for #ident {
                const __GET: &'static str = #get_text;
                const __KEY: &'static [&'static ::morm::__private::tokio_postgres::types::Type] =
                    &[#(#carriers),*];
            }
        )
    });
    let table_quoted = def.qualified();
    let uniques = crate::schema::uniques(ir, &def);
    // Each read column's position among the result columns.
    let mut positions = vec![None; def.cols.len()];
    let mut n = 0;
    for (i, c) in def.cols.iter().enumerate() {
        if c.read() {
            positions[i] = Some(n);
            n += 1;
        }
    }
    // Each field through the reader a feature gives (`Feature::reader`):
    // step 05's decoder its type picks, built against its column (R-0925).
    let reads = |how: &dyn Fn(usize, &ColDef) -> TokenStream, family: bool| {
        fields_of(&def, &|i, c| match positions[i] {
            Some(at) => {
                let at = how(at, c);
                crate::expand::read(c, &c.emit_ty.to_token_stream(), &at, family)
            }
            None => default_value(c),
        })
    };
    let scope = crate::expand::read_scope();
    let by_position = reads(&|i, _| quote!(#i), false);
    let by_name = reads(
        &|_, c| {
            let n = &c.name;
            quote!(#n)
        },
        false,
    );
    let by_decoder = reads(&|i, _| quote!(decoders.slot(#i).column), true);
    let at_offset = reads(&|i, _| quote!(at + #i), false);
    let read_cols = || def.cols.iter().filter(|c| c.read());
    let decoders = decoders_body(read_cols());
    let decoders_named = decoders_named_body(read_cols());
    let items = read_items(read_cols());
    let lookups = lookups(read_cols());
    let meta = metadata(ir, &def);
    let row = quote!(::morm::__private::tokio_postgres::Row);
    // Step 08: the group masks' types, from the model's groups.
    let (global_ty, scoped_ty) = crate::groups::mask_types(ir);

    out.extend(quote!(
        #[doc(hidden)]
        #[allow(non_snake_case, non_camel_case_types)]
        #vis mod #markers_mod {
            #(
                /// The marker type of one column in `F`.
                #[derive(Clone, Copy, Debug)]
                pub struct #own_markers;
            )*
            #(#flat_markers)*
        }

        #(#caps)*

        /// The model's columns, as `F` holds them.
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Debug)]
        #vis struct #columns_ty {
            #(#column_fields,)*
        }

        #(#flat_columns)*

        #(#literal_checks)*

        impl #ident {
            /// The model's columns: typed, quoted column references.
            pub const F: #columns_ty = #columns_ty { #(#column_values,)* };
            /// The column list rows are read with, in field order.
            pub const SELECT: &'static str = #select;
            #get
            /// Inserts one row, each field bound in field order.
            pub const INSERT: &'static str = #insert;
            #delete
            /// What an insert reads back: the columns Postgres sets, or
            /// empty when there are none.
            pub const RETURNING: &'static str = #returning;
            /// The default sort, or empty when there's none.
            pub const ORDER_BY: &'static str = #order_by;
            /// `auto_now` columns as an update's assignments, or empty.
            #[doc(hidden)]
            pub const __MORM_AUTO_NOW: &'static str = #auto_now;

            /// A row with its required fields given and the others as
            /// `Default` gives them.
            #[allow(clippy::too_many_arguments)]
            pub fn new(#(#args),*) -> Self {
                #ident { #(#new_values),* }
            }
        }

        #default_impl

        impl ::morm::Model for #ident {
            type Pk = #pk_ty;
            type Global = #global_ty;
            type Scoped = #scoped_ty;
            const TABLE: &'static str = #table_quoted;
            const SELECT: &'static str = #ident::SELECT;
            const __UNIQUES: &'static [(&'static str, &'static [&'static str])] = #uniques;
            const __LOOKUPS: ::core::option::Option<&'static [&'static str]> = #lookups;

            fn from_row(row: &#row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ident { #(#by_position),* })
            }

            fn from_row_named(row: &#row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ident { #(#by_name),* })
            }

            fn from_row_as(
                row: &#row,
                decoders: &::morm::Decoders<Self>,
            ) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ident { #(#by_decoder),* })
            }

            fn __decoders(
                columns: &[::morm::__private::tokio_postgres::Column],
            ) -> ::core::option::Option<::morm::Decoders<Self>> {
                #decoders
            }

            fn __decoders_named(
                columns: &[::morm::__private::tokio_postgres::Column],
            ) -> ::core::option::Option<::morm::Decoders<Self>> {
                #decoders_named
            }
        }

        impl ::morm::__private::Reads for #ident {
            const ORDER_BY: &'static str = #ident::ORDER_BY;
            const ITEMS: &'static [(&'static str, &'static str, &'static str)] = &[#(#items),*];

            fn from_row_at(row: &#row, at: usize) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ident { #(#at_offset),* })
            }
        }

        impl #columns_ty {
            /// The model's columns under the table alias `prefix`, for a
            /// JOIN that reads two models in one row: `Product::F.alias("p")`
            /// (R-0217).
            pub const fn alias(&self, prefix: &'static str) -> ::morm::Alias<#ident> {
                ::morm::Alias::new(prefix)
            }
        }

        #has_pk

        #meta
    ));
    Ok(())
}

/// `#[morm::columns]`: the struct, its hidden constructor and field types,
/// `Debug`, `Serialize`, and the macro that hands its fields to a model that
/// flattens it. `salt` keeps the macro's crate-root name apart from another
/// set's of the same name (proof 2).
pub(crate) fn columns(ir: &StructIr, salt: &str) -> syn::Result<TokenStream> {
    let mut errors = Errors::default();
    if let Some(arg) = ir.args.first() {
        errors.push(syn::Error::new_spanned(
            arg,
            "#[morm::columns] takes no arguments",
        ));
    }
    if !ir.generics.params.is_empty() || ir.generics.where_clause.is_some() {
        errors.push(syn::Error::new_spanned(
            &ir.generics,
            "a column set can't be generic",
        ));
    }
    if ir.fields.is_empty() {
        errors.push(syn::Error::new(
            ir.ident.span(),
            "a column set needs at least one column",
        ));
    }
    let mut names: Vec<(String, Span)> = Vec::new();
    // Each field's `not_null` `Option`, whose column can't hold NULL.
    let mut not_null_options: Vec<bool> = Vec::new();
    for field in &ir.fields {
        if let Some(col) = parse_col(field, &Site::Set, false, &mut errors) {
            not_null_options.push(col.not_null && col.option && col.wrapper == Wrapper::None);
            if names.iter().any(|(n, _)| *n == col.name) {
                errors.push(syn::Error::new(
                    field.ident.span(),
                    format!("two columns of the set are named `{}`", col.name),
                ));
            }
            names.push((col.name, field.ident.span()));
        }
    }
    errors.finish()?;
    let ident = &ir.ident;
    let vis = &ir.vis;
    let rust_name = ident.to_string();
    let flat_types = ir.fields.iter().enumerate().map(|(i, f)| {
        let ty = &f.ty;
        quote!(
            impl ::morm::__private::FlatColumn<#i> for #ident {
                type Ty = #ty;
            }
        )
    });
    let params = ir.fields.iter().map(|f| {
        let (name, ty) = (&f.ident, &f.ty);
        quote!(#name: #ty)
    });
    let field_names: Vec<&Ident> = ir.fields.iter().map(|f| &f.ident).collect();
    let debug_fields = field_names.iter().map(|f| {
        let name = bare(f);
        quote!(.field(#name, &self.#f))
    });
    let n = field_names.len();
    let serialize_fields = field_names.iter().map(|f| {
        let name = bare(f);
        quote!(::morm::__private::serde::ser::SerializeStruct::serialize_field(&mut s, #name, &self.#f)?;)
    });
    let handed = ir.fields.iter().map(|f| {
        let (attrs, name, ty, metas) = (&f.attrs, &f.ident, &f.ty, &f.col);
        let col = (!metas.is_empty()).then(|| quote!(#[col(#(#metas),*)]));
        quote!(#(#attrs)* #col #name: #ty,)
    });
    let macro_name = format_ident!("__morm_columns_{}_{}", ident, salt);
    // A set parses as a nested object, refusing unknown fields: whole in an
    // `input` view and under `#[model(deserialize)]`, and in a `patch` view
    // through `SetPatch`, which takes it whole: every key must be sent, and
    // `null` is refused on a `not_null` `Option` field (step 07, question 1
    // (b)). A set can't hold a
    // `secret` field (`SET_KEYS`), so no value here is secret.
    let de_fields = |patch: bool| -> Vec<crate::views::DeField> {
        ir.fields
            .iter()
            .zip(&not_null_options)
            .map(|(f, &strip)| {
                let name = bare(&f.ident);
                let ty = &f.ty;
                let (store, finish) = if patch && strip {
                    (
                        quote!(<#ty as ::morm::__private::NotNullOption>::Inner),
                        crate::views::Finish::SomeRequired,
                    )
                } else if patch {
                    (ty.to_token_stream(), crate::views::Finish::Present)
                } else {
                    (ty.to_token_stream(), crate::views::Finish::Required)
                };
                crate::views::DeField {
                    ident: f.ident.clone(),
                    seed: crate::views::seed_for(&store, &name, false),
                    store,
                    finish,
                }
            })
            .collect()
    };
    // Each field's type must implement `Deserialize` only where the set is
    // parsed: a set of types without it still compiles, and a view or model
    // that parses it names the field's type.
    let bounds = |fields: &[crate::views::DeField]| {
        let tys = fields.iter().map(|f| &f.store);
        quote!(where #(#tys: ::morm::__private::serde::Deserialize<'de>,)*)
    };
    let (whole, patch) = (de_fields(false), de_fields(true));
    let (whole_bounds, patch_bounds) = (bounds(&whole), bounds(&patch));
    let deserialize = crate::views::deserialize_impl(
        ident,
        &crate::views::de_body(ident, &whole, &[], &whole_bounds),
        &whole_bounds,
    );
    let patch_body = crate::views::de_body(ident, &patch, &[], &patch_bounds);
    Ok(quote!(
        #deserialize

        impl<'de> ::morm::__private::SetPatch<'de> for #ident #patch_bounds {
            fn __morm_patch<__D: ::morm::__private::serde::Deserializer<'de>>(
                deserializer: __D,
            ) -> ::core::result::Result<Self, __D::Error> {
                #patch_body
            }
        }

        #(#flat_types)*

        impl #ident {
            /// Builds the set from its columns' values, in field order, as a
            /// model that flattens it reads them. Not public API.
            #[doc(hidden)]
            #[allow(clippy::too_many_arguments, dead_code)]
            pub fn __morm_new(#(#params),*) -> Self {
                #ident { #(#field_names),* }
            }
        }

        impl ::core::fmt::Debug for #ident {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(#rust_name)
                    #(#debug_fields)*
                    .finish()
            }
        }

        impl ::morm::__private::serde::Serialize for #ident {
            fn serialize<S: ::morm::__private::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                let mut s = ::morm::__private::serde::Serializer::serialize_struct(
                    serializer,
                    #rust_name,
                    #n,
                )?;
                #(#serialize_fields)*
                ::morm::__private::serde::ser::SerializeStruct::end(s)
            }
        }

        /// Hands the set's fields to a model that flattens it. Not public API.
        #[doc(hidden)]
        #[macro_export]
        macro_rules! #macro_name {
            (@morm_flatten $kind:ident $field:ident [$($args:tt)*] $($item:tt)*) => {
                #[::morm::$kind(__flatten($field, { #(#handed)* }), $($args)*)]
                $($item)*
            };
        }

        #[doc(hidden)]
        #[allow(unused_imports)]
        #vis use #macro_name as #ident;
    ))
}
