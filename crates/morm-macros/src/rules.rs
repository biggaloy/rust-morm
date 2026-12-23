//! Step 09, declarative rules and `clean` (R-0176, R-0291, R-0292, R-0295,
//! R-0302): `#[col(min = 1, max = 100)]`, `len = "3..=65"`,
//! `choices = "admin,user,system"`, `clean = "hash_password"` with
//! `blocking` beside a slow one, and `db_check`.
//!
//! Each field's rules and `clean` are written inline in
//! `morm::__private::FieldRules` on its column's marker type in `F`, so an
//! update, `changes.set` and a view reach one field's alone: a comparison
//! per `min` and `max`, a length check per `len`, a `match` per `choices`,
//! and a direct call of its `clean` function by its path, so nothing goes
//! through a function pointer. The model's `morm::__private::Rules` impl is
//! their sum, calling each directly. A field with no rules gets an empty
//! `FieldRules`, and a model with none an empty `Rules`. Every column but
//! one whose `clean` is `blocking` gets `CleanNow`, so a call that runs
//! `clean` as a value is set refuses that one at compile time.
//!
//! - `min` and `max` take a number, which a const assertion checks the
//!   field's type holds exactly (a float: as a finite value), as a literal
//!   `default` is checked (`DefaultLiteral`); `min` above `max` is refused.
//! - `len` takes a range, `"3..=65"`, `"3..65"`, `"3.."`, `"..=65"` or
//!   `"..65"`: a text's characters or a list's elements.
//! - `choices` takes text, its choices split at commas, each trimmed.
//! - `clean` takes a function's path, `fn(T) -> morm::Result<T>` with `T`
//!   the field's type; `blocking` beside it puts it in `clean_blocking`, for
//!   step 24 to run off the async threads.
//! - `db_check` also writes the field's `min`, `max`, `len` and `choices` as
//!   one CHECK, `__CHK_{table}_{column}_rules__`, into the metadata, with
//!   each bound as a quoted literal Postgres reads as the column's own type,
//!   so it rounds a float bound as the field's type does.
//!
//! Rules check what the app writes, so a field the app never writes, or
//! writes only as a placeholder the database replaces (`expr`, `generated`,
//! `identity`, `db_set`, `deprecated`), takes none (S9-1). A text rule is
//! refused where the column measures or compares text otherwise than the
//! app (`len` and `choices` on `bpchar`, `choices` on `citext`, S9-2), or
//! stores text otherwise than the app sends it (`jsonb`, the one-byte
//! `"char"`, `name`; review 2's question), and a `len` whose minimum is past
//! a `varchar(n)`'s `n`, with a collation after it or not (S9-11, S9-13).
//! A `min` or `max` finer than a `numeric(p, s)` column's scale is refused,
//! as Postgres rounds a value at the bound past it (S9-14). On a type morm
//! doesn't know, a domain or a collation, a text rule checks the text as
//! the app sends it. With
//! `db_check`, a rule is refused where its CHECK wouldn't be SQL Postgres
//! takes and reads as the app does (S9-3): `len` and `choices` on text only
//! over `text` and `varchar` (and `len` over `citext`), `min` and `max` only
//! over integer, `numeric` and float columns.
//!
//! A literal `default` is checked against the field's own rules as Postgres
//! stores it (S9-4, S9-10): a quoted number on a number field as the number
//! (`NaN` breaking any bound, `Infinity` a `max`, `-Infinity` a `min`), a
//! bare number or boolean on a text field as the text Postgres writes, a
//! list's elements as `array_in` counts them and a `bytea`'s bytes as
//! `byteain` does. One beside a rule that the macro can't read as such, or
//! a list or `bytea` it can't count for certain, is refused, saying why. A
//! literal cast to the column's own type (`'{}'::text[]`, `CAST('0' AS
//! integer)`, `integer '0'`, any spelling of the type, `_text` as `text[]`)
//! is checked as the literal inside, a cast to `varchar(n)` cut to `n` as
//! Postgres cuts it; beside a rule, any other cast is refused, saying why,
//! and so is a number cast to a `numeric(p, s)` that rounds it (S9-12,
//! S9-16). With no `sql`, the cast must name the column the field's type
//! maps to, a const assertion. A default is a cast only when the cast is
//! the whole expression (S9-15). A default is read as Postgres reads it:
//! its comments as space and parentheses around the whole of it peeled, so
//! `('5'::integer)`, `CAST('5' AS integer) -- five` and `(5)` are checked
//! as the bare cast or literal (S9-18). A default that is neither, such as
//! `now()`, or one that only contains a cast, such as
//! `nextval('seq'::regclass)`, `'a'::text || 'b'` or `'1'::int4
//! OPERATOR(pg_catalog.+) 2` (S9-17), isn't checked.

use proc_macro2::{Group, Span, TokenStream, TokenTree};
use quote::quote;
use syn::{Expr, ExprLit, ExprUnary, Lit, Meta, UnOp};

use crate::expand::Feature;
use crate::ir::{Kind, StructIr};
use crate::model_core::{
    ColDef, FloatColumn, Literal, ModelDef, Number, fits_scale, flag, float_column, literal,
    marker, number, parse, quote_ident, respan, take, text,
};
use crate::model_types::probe;
use crate::sql_type::{
    Canon, Stores, TextRules, canonical, compares_numbers, counts_list, is_bytea, rewrites_text,
    stores, text_rules, varchar_length,
};

/// `tokens` pointed at `span`, the rule's, as `respan` does, but with the
/// `value` and `self` this feature writes resolved as the rest of the
/// model's generated code, where their bindings are (S6-21). A model that
/// uses a base is expanded inside the base's `macro_rules!` macro, and the
/// base's fields carry that macro's hygiene, so the rule's own hygiene may
/// differ from the bindings' on either kind of field. Only those two names
/// change, so a model's errors read as before.
fn respan_bound(tokens: TokenStream, span: Span) -> TokenStream {
    let bound = Span::call_site().located_at(span);
    tokens
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Group(g) => {
                let mut group = Group::new(g.delimiter(), respan_bound(g.stream(), span));
                group.set_span(span);
                TokenTree::Group(group)
            }
            TokenTree::Ident(mut i) => {
                i.set_span(if i == "value" || i == "self" {
                    bound
                } else {
                    span
                });
                TokenTree::Ident(i)
            }
            mut other => {
                other.set_span(span);
                other
            }
        })
        .collect()
}

/// The feature's entry in [`crate::expand::FEATURES`].
pub(crate) const FEATURE: Feature = Feature {
    name: "rules",
    kinds: &[Kind::Model],
    args: &[],
    col: KEYS,
    expand,
    constraints,
    reader: None,
};

/// The `#[col]` keys this feature reads.
const KEYS: &[&str] = &[
    "min", "max", "len", "choices", "clean", "blocking", "db_check",
];

/// A `min` or `max`.
struct Bound {
    n: Number,
    /// The number as written, for messages.
    written: String,
    span: Span,
}

/// A `len`: `lo` to `hi`, both included, `hi` `None` for no limit.
struct Len {
    lo: u32,
    hi: Option<u32>,
    span: Span,
}

/// One field's rules.
struct ColRules {
    min: Option<Bound>,
    max: Option<Bound>,
    len: Option<Len>,
    choices: Option<(Vec<String>, Span)>,
    clean: Option<(syn::Path, Span)>,
    blocking: bool,
    db_check: bool,
}

impl ColRules {
    fn declarative(&self) -> bool {
        self.min.is_some() || self.max.is_some() || self.len.is_some() || self.choices.is_some()
    }
}

/// A rule's number: an integer or float literal, maybe negated.
fn bound(metas: &[Meta], k: &str) -> syn::Result<Option<Bound>> {
    let Some(meta) = take(metas, k)? else {
        return Ok(None);
    };
    let wrong = |span: &dyn quote::ToTokens| {
        syn::Error::new_spanned(
            span,
            format!("`{k}` takes a number, as in `{k} = 1`, `{k} = -5` or `{k} = 0.5`"),
        )
    };
    let Meta::NameValue(nv) = meta else {
        return Err(wrong(meta));
    };
    let (negative, lit) = match &nv.value {
        Expr::Lit(ExprLit { lit, .. }) => (false, lit),
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_),
            expr,
            ..
        }) => match &**expr {
            Expr::Lit(ExprLit { lit, .. }) => (true, lit),
            other => return Err(wrong(other)),
        },
        other => return Err(wrong(other)),
    };
    let (digits, suffix) = match lit {
        Lit::Int(i) => (i.base10_digits().to_owned(), i.suffix()),
        Lit::Float(f) => (f.base10_digits().to_owned(), f.suffix()),
        other => return Err(wrong(other)),
    };
    if !suffix.is_empty() {
        return Err(syn::Error::new_spanned(
            lit,
            format!("write `{k}` without a type suffix: the field's type is the bound's"),
        ));
    }
    let written = format!("{}{digits}", if negative { "-" } else { "" });
    let n = number(&written).ok_or_else(|| {
        syn::Error::new_spanned(
            lit,
            format!("`{k} = {written}` is too large or too small to be a bound"),
        )
    })?;
    Ok(Some(Bound {
        n,
        written,
        span: syn::spanned::Spanned::span(&nv.value),
    }))
}

/// `a` against `b`, as numbers.
fn compare(a: &Number, b: &Number) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    // No leading zeros before the point or trailing ones after it, so the
    // longer whole part is larger, and then the digits compare as text.
    let magnitude = a
        .whole
        .len()
        .cmp(&b.whole.len())
        .then_with(|| a.whole.cmp(&b.whole))
        .then_with(|| a.fraction.cmp(&b.fraction));
    match (a.negative, b.negative) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => magnitude,
        (true, true) => magnitude.reverse(),
    }
}

/// A `len` range's text, read: `None` when it isn't a range.
fn parse_len(s: &str) -> Option<(u32, Option<u32>, bool)> {
    let s = s.trim();
    let (a, b, inclusive) = if let Some((a, b)) = s.split_once("..=") {
        (a, b, true)
    } else {
        let (a, b) = s.split_once("..")?;
        (a, b, false)
    };
    let (a, b) = (a.trim(), b.trim());
    let lo = if a.is_empty() { 0 } else { a.parse().ok()? };
    if b.is_empty() {
        return (!inclusive).then_some((lo, None, true));
    }
    let n: u32 = b.parse().ok()?;
    if inclusive {
        Some((lo, Some(n), true))
    } else {
        // `..0` holds nothing, reported as an empty range.
        match n.checked_sub(1) {
            Some(hi) => Some((lo, Some(hi), true)),
            None => Some((lo, None, false)),
        }
    }
}

fn len(metas: &[Meta]) -> syn::Result<Option<Len>> {
    let Some((s, span)) = text(metas, "len")? else {
        return Ok(None);
    };
    let form = "`len` takes a range of lengths, as in `len = \"3..=65\"`, `\"3..65\"`, \
                `\"3..\"`, `\"..=65\"` or `\"..65\"`";
    let Some((lo, hi, holds)) = parse_len(&s) else {
        return Err(syn::Error::new(span, form));
    };
    if !holds || hi.is_some_and(|hi| hi < lo) {
        return Err(syn::Error::new(
            span,
            format!("`len = \"{s}\"` holds no length, so no value passes"),
        ));
    }
    if lo == 0 && hi.is_none() {
        return Err(syn::Error::new(
            span,
            format!("`len = \"{s}\"` holds every length, so it checks nothing"),
        ));
    }
    Ok(Some(Len { lo, hi, span }))
}

fn choices(metas: &[Meta]) -> syn::Result<Option<(Vec<String>, Span)>> {
    let Some((s, span)) = text(metas, "choices")? else {
        return Ok(None);
    };
    let mut all: Vec<String> = Vec::new();
    for choice in s.split(',').map(str::trim) {
        if choice.is_empty() {
            return Err(syn::Error::new(
                span,
                "`choices` has an empty choice: write them as `choices = \"a,b,c\"`",
            ));
        }
        if all.iter().any(|c| c == choice) {
            return Err(syn::Error::new(
                span,
                format!("`choices` names `{choice}` twice"),
            ));
        }
        all.push(choice.to_owned());
    }
    Ok(Some((all, span)))
}

fn clean(metas: &[Meta]) -> syn::Result<Option<(syn::Path, Span)>> {
    let Some((s, span)) = text(metas, "clean")? else {
        return Ok(None);
    };
    match syn::parse_str::<syn::Path>(s.trim()) {
        Ok(path) => Ok(Some((path, span))),
        Err(_) => Err(syn::Error::new(
            span,
            "`clean` takes a function's path, as in `clean = \"hash_password\"`, a \
             `fn(T) -> morm::Result<T>` with `T` the field's type",
        )),
    }
}

/// For `#[morm::base]`: each of the base's fields' `clean` resolved where
/// the base is written, as `BaseClean<I>` (`I` the field's position,
/// inherited fields first), an inherited one through `parent`'s (S6-21). The
/// call points at the `clean`, so a function of another signature is
/// refused there. A `clean` the model can't read is the model's to report.
pub(crate) fn base_cleans(
    base: &syn::Ident,
    parent: Option<&syn::Path>,
    fields: &[crate::ir::FieldIr],
    inherited: usize,
) -> TokenStream {
    let p = quote!(::morm::__private);
    let mut out = TokenStream::new();
    for (i, f) in fields.iter().enumerate() {
        let Ok(Some((path, span))) = clean(&f.col) else {
            continue;
        };
        let call = match (parent, i < inherited) {
            (Some(parent), true) => quote!(<#parent as #p::BaseClean<#i>>::clean(value)),
            _ => quote!(#path(value)),
        };
        out.extend(respan(
            quote!(
                impl #p::BaseClean<#i> for #base {
                    #[inline]
                    fn clean(
                        value: <Self as #p::BaseField<#i>>::Ty,
                    ) -> ::morm::Result<<Self as #p::BaseField<#i>>::Ty> {
                        #call
                    }
                }
            ),
            span,
        ));
    }
    out
}

/// Reads `col`'s rules: `None` when it has none.
fn read(col: &ColDef) -> syn::Result<Option<ColRules>> {
    let metas = &col.metas;
    let first = metas
        .iter()
        .find(|m| crate::ir::key(m).is_some_and(|k| KEYS.iter().any(|r| k == r)));
    let Some(first) = first else {
        return Ok(None);
    };
    let mut errors: Option<syn::Error> = None;
    let r = ColRules {
        min: ok(&mut errors, bound(metas, "min")).flatten(),
        max: ok(&mut errors, bound(metas, "max")).flatten(),
        len: ok(&mut errors, len(metas)).flatten(),
        choices: ok(&mut errors, choices(metas)).flatten(),
        clean: ok(&mut errors, clean(metas)).flatten(),
        blocking: ok(&mut errors, flag(metas, "blocking")).unwrap_or(false),
        db_check: ok(&mut errors, flag(metas, "db_check")).unwrap_or(false),
    };
    let mut push = |e: syn::Error| add(&mut errors, e);
    let field = &col.path;
    // What the app never writes, or writes only as a placeholder the
    // database replaces (S9-1).
    if let Some(why) = if col.expr.is_some() {
        Some("computed (`expr`), so the app never writes it")
    } else if col.generated.is_some() {
        Some("generated (`generated`), so the app never writes it")
    } else if col.identity {
        Some("an `identity` column, which the database fills, so the app never writes it")
    } else if col.db_set {
        Some("set by the database (`db_set`), so the app never writes it")
    } else if col.deprecated {
        Some("`deprecated`, so the app neither writes nor reads it")
    } else {
        None
    } {
        push(syn::Error::new_spanned(
            first,
            format!("rules and `clean` check what the app writes, and `{field}` is {why}"),
        ));
    }
    let span_of = |k: &str| {
        metas
            .iter()
            .find(|m| crate::ir::key(m).is_some_and(|i| i == k))
            .unwrap_or(first)
    };
    // Where the column compares text otherwise than the app (S9-2).
    let column = col.sql.as_deref().map(text_rules);
    let rewrites = col.sql.as_deref().and_then(rewrites_text);
    let text_refused =
        matches!(column, Some(TextRules::Pads | TextRules::Citext)) || rewrites.is_some();
    if let (Some((_, span)), true) = (&r.choices, text_refused) {
        push(syn::Error::new(
            *span,
            format!("`choices` on `{field}`: {}", differs(col)),
        ));
    }
    // What a `db_check` can't write as a CHECK Postgres takes and reads as
    // the app does (S9-3).
    if r.db_check {
        let sql = col.sql.as_deref().unwrap_or_default();
        if r.choices.is_some() && column == Some(TextRules::Other) && rewrites.is_none() {
            push(syn::Error::new_spanned(
                span_of("db_check"),
                format!(
                    "`db_check` writes `choices` as a CHECK only on a `text` or `varchar` column, \
                     and `{field}`'s `sql` is `{sql}`, which Postgres may compare otherwise or \
                     not at all: drop `db_check`, or use `check` for a CHECK of your own"
                ),
            ));
        }
        if (r.min.is_some() || r.max.is_some()) && col.sql.is_some() && !compares_numbers(sql) {
            push(syn::Error::new_spanned(
                span_of("db_check"),
                format!(
                    "`db_check` writes `min` and `max` as a CHECK only on an integer, `numeric`, \
                     `real` or `double precision` column, and `{field}`'s `sql` is `{sql}`: drop \
                     `db_check`, or use `check` for a CHECK of your own"
                ),
            ));
        }
    }
    // A literal default the rules refuse, as Postgres stores it in the
    // column (S9-4, S9-10), a literal cast to the column's own type as the
    // literal inside, and any other cast refused (S9-12). A `len` is
    // checked in `checks`, where the field's type says whether it measures
    // text, a list or bytes.
    let sent = if r.declarative() {
        sent(col).unwrap_or_else(|why| {
            push(syn::Error::new(
                col.default_span.unwrap_or_else(Span::call_site),
                why,
            ));
            None
        })
    } else {
        None
    };
    if let Some(s) = sent {
        let span = s.span;
        let default = col.default.as_deref().unwrap_or_default();
        if r.min.is_some() || r.max.is_some() {
            let breaks =
                |k: &str, b: &Bound| breaks_default(col, span, &format!("{k} = {}", b.written));
            match number_default(&s.lit) {
                // A cast to `numeric(p, s)` rounds the number to the
                // scale; one the scale keeps is stored as written.
                Ok(NumberDefault::Number(n))
                    if s.cast.as_ref().is_some_and(|(ty, _)| {
                        matches!(stores(ty), Stores::Numeric(scale) if !fits_scale(&n, scale))
                    }) =>
                {
                    let ty = s.cast.as_ref().map(|(ty, _)| ty.as_str()).unwrap_or_default();
                    push(syn::Error::new(
                        span,
                        format!(
                            "`default = \"{default}\"` beside `{field}`'s `min` or `max` casts \
                             `{}` to `{ty}`, which keeps fewer digits, so Postgres rounds it and \
                             morm can't check it as written. Write the number as the column \
                             keeps it",
                            s.written
                        ),
                    ));
                }
                Ok(NumberDefault::Number(n)) => {
                    for (k, b, refused) in [
                        ("min", &r.min, std::cmp::Ordering::Less),
                        ("max", &r.max, std::cmp::Ordering::Greater),
                    ] {
                        if let Some(b) = b
                            && compare(&n, &b.n) == refused
                        {
                            push(breaks(k, b));
                        }
                    }
                }
                // No bound takes `NaN`: the app refuses it, and Postgres
                // orders it above every number.
                Ok(NumberDefault::NaN) => {
                    if let Some(b) = &r.min {
                        push(breaks("min", b));
                    } else if let Some(b) = &r.max {
                        push(breaks("max", b));
                    }
                }
                Ok(NumberDefault::Infinity { negative }) => {
                    let (k, b) = if negative {
                        ("min", &r.min)
                    } else {
                        ("max", &r.max)
                    };
                    if let Some(b) = b {
                        push(breaks(k, b));
                    }
                }
                Err(why) => push(syn::Error::new(
                    span,
                    format!(
                        "`default = \"{default}\"` beside `{field}`'s `min` or `max`: {why}, so \
                         morm can't check it against the rule. Write the default as a plain \
                         number, or drop the default or the rule"
                    ),
                )),
            }
        }
        if let Some((choices, _)) = &r.choices
            && !text_refused
            && !s.text().is_some_and(|t| choices.contains(&t))
        {
            push(breaks_default(col, span, "choices"));
        }
    }
    // S9-14: Postgres rounds a value to a `numeric(p, s)` column's scale,
    // so a value the app took at a bound finer than the scale is stored
    // past it.
    if let Stores::Numeric(scale) = col.sql.as_deref().map_or(Stores::Other, stores) {
        let sql = col.sql.as_deref().unwrap_or_default();
        let keeps = if scale == 1 {
            "1 digit after the point".to_owned()
        } else if scale >= 0 {
            format!("{scale} digits after the point")
        } else {
            format!(
                "only multiples of 1{}",
                "0".repeat(scale.unsigned_abs() as usize)
            )
        };
        for (k, b) in [("min", &r.min), ("max", &r.max)] {
            if let Some(b) = b
                && !fits_scale(&b.n, scale)
            {
                push(syn::Error::new(
                    b.span,
                    format!(
                        "`{k} = {}` is finer than `{field}`'s `{sql}` column keeps ({keeps}): \
                         Postgres rounds a value at the bound past it, so the app would take a \
                         value that's stored breaking the rule. Round the bound to the column's \
                         scale, or widen the scale",
                        b.written
                    ),
                ));
            }
        }
    }
    if let (Some(min), Some(max)) = (&r.min, &r.max)
        && compare(&min.n, &max.n).is_gt()
    {
        push(syn::Error::new(
            max.span,
            format!(
                "`min = {}` is above `max = {}`, so no value passes",
                min.written, max.written
            ),
        ));
    }
    if r.blocking && r.clean.is_none() {
        push(syn::Error::new_spanned(
            metas
                .iter()
                .find(|m| crate::ir::key(m).is_some_and(|k| k == "blocking"))
                .unwrap_or(first),
            "`blocking` marks a slow `clean`, so it needs `clean` beside it",
        ));
    }
    if r.db_check && !r.declarative() {
        push(syn::Error::new_spanned(
            metas
                .iter()
                .find(|m| crate::ir::key(m).is_some_and(|k| k == "db_check"))
                .unwrap_or(first),
            "`db_check` writes the field's `min`, `max`, `len` and `choices` as a CHECK, so \
             it needs one of them beside it",
        ));
    }
    match errors {
        Some(e) => Err(e),
        None => Ok(Some(r)),
    }
}

/// Why a text rule on `col`, whose `sql` is `bpchar` or `citext` (S9-2), or
/// a type that rewrites text (review 2's question), would disagree with its
/// column.
fn differs(col: &ColDef) -> String {
    let sql = col.sql.as_deref().unwrap_or_default();
    if let Some(why) = rewrites_text(sql) {
        return format!(
            "the `sql` is `{sql}`: {why}, so the rule would check text other than what the \
             column holds. Use `text` or `varchar(n)`, or do the rule in a `clean` function and \
             a `check` of your own"
        );
    }
    let why = match col.sql.as_deref().map(text_rules) {
        Some(TextRules::Citext) => {
            "a `citext` column ignores case when it compares text, and the rule doesn't, so a \
             value the database takes, such as one in capitals, is one the app refuses"
        }
        _ => {
            "a `char(n)` (`bpchar`) column pads text with spaces and ignores trailing spaces in \
             its length and comparisons, and the rule counts and matches them, so the app would \
             refuse rows it wrote itself once they're read back padded"
        }
    };
    format!(
        "the `sql` is `{sql}`: {why}. Use `text` or `varchar(n)`, or do the rule in a `clean` \
         function and a `check` of your own"
    )
}

/// The error for a literal `default` the field's own `rule` refuses (S9-4).
fn breaks_default(col: &ColDef, span: Span, rule: &str) -> syn::Error {
    let field = &col.path;
    let default = col.default.as_deref().unwrap_or_default();
    syn::Error::new(
        span,
        format!(
            "`default = \"{default}\"` breaks `{field}`'s own `{rule}`: a row that leaves `{field}` \
             to the database would hold a value its rules refuse. Change the default or the rule"
        ),
    )
}

/// A field's `default` as the rules check it (S9-10, S9-12).
struct Sent {
    lit: Literal,
    /// The literal as written, inside a cast if there is one.
    written: String,
    span: Span,
    /// The type a cast names, as written and as Postgres resolves it.
    cast: Option<(String, Canon)>,
}

impl Sent {
    /// The text a text column stores: as [`text_default`], cut to `n`
    /// characters by a cast to `varchar(n)`, as Postgres cuts an explicit
    /// cast (17.11 and 18.6).
    fn text(&self) -> Option<String> {
        let text = text_default(&self.lit, &self.written)?;
        let cut = self
            .cast
            .as_ref()
            .and_then(|(ty, _)| varchar_length(ty))
            .and_then(|n| usize::try_from(n).ok());
        Some(match cut {
            Some(n) => text.chars().take(n).collect(),
            None => text,
        })
    }
}

/// A `default` as [`split_cast`] reads it.
#[derive(Debug, PartialEq)]
enum Cast {
    /// No cast.
    None,
    /// A cast morm doesn't read: of something other than one literal, a
    /// chain of casts, or to a type it can't read.
    Unread,
    /// One literal cast once: `'x'::T`, `CAST('x' AS T)` or `T 'x'`.
    Of { inner: String, ty: String },
}

/// `sql`'s characters, with what's inside a string constant, a quoted
/// name or a comment replaced by `\0`, so punctuation and words found in
/// the result are SQL's own; and the span of each string constant, from
/// its opening quote to past its closing one; and the span of each comment.
#[allow(clippy::type_complexity)]
fn mask(sql: &[char]) -> (Vec<char>, Vec<(usize, usize)>, Vec<(usize, usize)>) {
    let mut out = sql.to_vec();
    let mut strings = Vec::new();
    let mut comments = Vec::new();
    let mut i = 0;
    let blank = |out: &mut Vec<char>, from: usize, to: usize| {
        for c in &mut out[from..to.min(sql.len())] {
            *c = '\0';
        }
    };
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    while i < sql.len() {
        let c = sql[i];
        let next = sql.get(i + 1).copied();
        let start = i;
        if c == '-' && next == Some('-') {
            // Postgres ends a `--` comment at either newline character.
            while i < sql.len() && !matches!(sql[i], '\n' | '\r') {
                i += 1;
            }
            blank(&mut out, start, i);
            comments.push((start, i));
        } else if c == '/' && next == Some('*') {
            let mut depth = 0usize;
            while i < sql.len() {
                if sql[i] == '/' && sql.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if sql[i] == '*' && sql.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            blank(&mut out, start, i);
            comments.push((start, i.min(sql.len())));
        } else if c == '\'' || c == '"' {
            // An escape string, `E'...'`, takes backslash escapes.
            let escapes = c == '\''
                && i > 0
                && matches!(sql[i - 1], 'e' | 'E')
                && (i < 2 || !ident(sql[i - 2]));
            i += 1;
            while i < sql.len() {
                if escapes && sql[i] == '\\' {
                    i += 2;
                } else if sql[i] == c {
                    i += 1;
                    if sql.get(i) != Some(&c) {
                        break;
                    }
                    i += 1;
                } else {
                    i += 1;
                }
            }
            blank(&mut out, start + 1, i.saturating_sub(1));
            if c == '\'' {
                strings.push((start, i.min(sql.len())));
            }
        } else if c == '$' && (i == 0 || !ident(sql[i - 1])) {
            // A dollar-quoted string, `$$...$$` or `$tag$...$tag$`.
            let mut j = i + 1;
            while j < sql.len() && sql[j] != '$' && ident(sql[j]) {
                j += 1;
            }
            if sql.get(j) == Some(&'$') {
                let tag: Vec<char> = sql[i..=j].to_vec();
                i = j + 1;
                while i < sql.len() && !sql[i..].starts_with(&tag) {
                    i += 1;
                }
                i = (i + tag.len()).min(sql.len());
                blank(&mut out, start + 1, i.saturating_sub(1));
                strings.push((start, i));
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    (out, strings, comments)
}

/// A `default` as Postgres reads its expression (S9-18): each comment, `--`
/// to the next `\n` or `\r` (S9-20) or `/* */` nested, as space, and
/// parentheses that enclose the whole of it peeled off, as often as they do.
/// So
/// `('5'::integer)`, `/* five */ CAST('5' AS integer) -- five` and `(5)`
/// read as `'5'::integer`, `CAST('5' AS integer)` and `5`, which Postgres
/// stores alike.
fn as_postgres_reads(sql: &str) -> String {
    let mut chars: Vec<char> = sql.chars().collect();
    let (_, _, comments) = mask(&chars);
    for (from, to) in comments {
        for c in &mut chars[from..to] {
            *c = ' ';
        }
    }
    let mut s = chars.iter().collect::<String>().trim().to_owned();
    loop {
        let chars: Vec<char> = s.chars().collect();
        let (masked, _, _) = mask(&chars);
        if masked.first() != Some(&'(') {
            return s;
        }
        let mut depth = 0i32;
        let closes = masked.iter().position(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        if closes != Some(chars.len() - 1) {
            return s;
        }
        s = chars[1..chars.len() - 1]
            .iter()
            .collect::<String>()
            .trim()
            .to_owned();
    }
}

/// Whether `masked[at..]` starts with the word `w`, in any case, with no
/// name character on either side.
fn word_at(masked: &[char], at: usize, w: &str) -> bool {
    let ident = |c: &char| c.is_alphanumeric() || *c == '_' || *c == '$';
    let n = w.chars().count();
    masked.len() >= at + n
        && masked[at..at + n]
            .iter()
            .zip(w.chars())
            .all(|(a, b)| a.eq_ignore_ascii_case(&b))
        && (at == 0 || !ident(&masked[at - 1]))
        && !masked.get(at + n).is_some_and(ident)
}

/// A `default` as a cast of a literal: `'x'::T`, `CAST('x' AS T)` or
/// `T 'x'`, the three ways Postgres writes a constant of a type (S9-12).
/// Only a cast that is the whole expression counts (S9-15): one that sits
/// inside a call or beside an operator, as in `nextval('s'::regclass)` or
/// `'a'::text || 'b'`, makes no cast of the default, which stays unchecked
/// as `now()` does.
fn split_cast(sql: &str) -> Cast {
    let s: Vec<char> = sql.trim().chars().collect();
    let (masked, strings, _) = mask(&s);
    let text = |from: usize, to: usize| s[from..to].iter().collect::<String>();
    let n = s.len();
    // Each `(` or `[` and the `)` or `]` closing it, outside strings, names
    // and comments; `None` if one is never closed.
    let close = |open: usize| {
        let mut depth = 0i32;
        for (i, c) in masked.iter().enumerate().skip(open) {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return Some(i);
            }
        }
        None
    };
    // `::` outside parentheses, strings, names and comments.
    let mut colons = Vec::new();
    let mut depth = 0i32;
    let mut i = 0;
    while i < n {
        match masked[i] {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ':' if depth == 0 && masked.get(i + 1) == Some(&':') => {
                colons.push(i);
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    if let Some(&first) = colons.first() {
        // A cast is the whole expression only when a type name follows
        // each `::` to the next one or the end, and one operand comes
        // before the first: else an operator joins the cast to more, as in
        // `'a'::text || 'b'`.
        let ends: Vec<usize> = colons.iter().skip(1).copied().chain([n]).collect();
        let types = colons
            .iter()
            .zip(&ends)
            .all(|(&at, &end)| type_like(&text(at + 2, end), &masked[at + 2..end]));
        let inner = text(0, first);
        if !types {
            return Cast::None;
        }
        // A cast of a cast, such as `integer '0'::text`, is a chain.
        if split_cast(&inner) != Cast::None {
            return Cast::Unread;
        }
        if !one_operand(&inner, &masked[..first], &strings, &close) {
            return Cast::None;
        }
        return if colons.len() == 1 {
            Cast::Of {
                inner: inner.trim().to_owned(),
                ty: text(first + 2, n).trim().to_owned(),
            }
        } else {
            Cast::Unread
        };
    }
    // `CAST ( ... AS ... )`, its `)` closing the whole expression.
    if word_at(&masked, 0, "cast") {
        let Some(open) = (4..n).find(|&i| !masked[i].is_whitespace()) else {
            return Cast::None;
        };
        if masked[open] != '(' {
            return Cast::None;
        }
        match close(open) {
            None => return Cast::Unread,
            Some(end) if end != n - 1 => return Cast::None,
            Some(_) => {}
        }
        let mut depth = 0i32;
        let mut as_at = Vec::new();
        for i in open + 1..n - 1 {
            match masked[i] {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ if depth == 0 && word_at(&masked, i, "as") => as_at.push(i),
                _ => {}
            }
        }
        return match as_at.as_slice() {
            [at] => Cast::Of {
                inner: text(open + 1, *at).trim().to_owned(),
                ty: text(at + 2, n - 1).trim().to_owned(),
            },
            _ => Cast::Unread,
        };
    }
    // `T 'x'`: a string constant at the end, a type name before it. Right
    // before the quote, `E`, `B`, `X`, `N` or `U&` make a string of
    // another form, not a cast.
    if let Some(&(start, end)) = strings.last()
        && end == n
        && start > 0
        && s[start] == '\''
    {
        let ty = text(0, start);
        let special =
            matches!(ty.to_ascii_lowercase().as_str(), "e" | "b" | "x" | "n") || ty.ends_with('&');
        if !special && canonical(&ty).is_some() {
            return Cast::Of {
                inner: text(start, n),
                ty: ty.trim().to_owned(),
            };
        }
    }
    Cast::None
}

/// Whether `ty`, the text after a `::` (`masked` the same with strings,
/// names and comments blanked), is a type name, one morm reads or not:
/// outside parentheses, only names, quoted names, dots and brackets, and no
/// word that is an operator. An operator, a string or such a word after the
/// type, as in `'a'::text || 'b'` or `'1'::int4 is null`, makes the cast
/// only part of the expression.
fn type_like(ty: &str, masked: &[char]) -> bool {
    if canonical(ty).is_some() {
        return true;
    }
    let mut depth = 0i32;
    for (i, c) in masked.iter().enumerate() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth > 0 => {}
            c if c.is_alphanumeric() || matches!(c, '_' | '$' | '"' | '.' | '\0') => {
                let operator = [
                    "and", "or", "not", "is", "isnull", "notnull", "between", "in", "like",
                    "ilike", "similar", "at", "overlaps", "escape",
                ]
                .iter()
                .any(|w| word_at(masked, i, w))
                    // `OPERATOR(schema.op)`, Postgres's explicit operator
                    // syntax (S9-17).
                    || (word_at(masked, i, "operator")
                        && masked[i + 8..]
                            .iter()
                            .find(|c| !c.is_whitespace() && **c != '\0')
                            == Some(&'('));
                if operator {
                    return false;
                }
            }
            c if c.is_whitespace() => {}
            _ => return false,
        }
    }
    depth == 0
}

/// Whether `inner`, the text before a `::` (`masked` the same with strings,
/// names and comments blanked, `strings` where its string constants are),
/// is one operand, which the cast binds to whole: a literal, a string of any
/// form, a name, a call or a subscript (`f(..)`, `ARRAY[..]`), or an
/// expression in parentheses. A sign or an operator before the operand, as
/// in `1 + '2'::integer`, makes the cast only part of the expression.
fn one_operand(
    inner: &str,
    masked: &[char],
    strings: &[(usize, usize)],
    close: &dyn Fn(usize) -> Option<usize>,
) -> bool {
    if literal(inner).is_some() {
        return true;
    }
    // A comment is blanked whole, as space.
    let space = |c: &char| c.is_whitespace() || *c == '\0';
    let Some(start) = masked.iter().position(|c| !space(c)) else {
        return false;
    };
    let end = masked.iter().rposition(|c| !space(c)).map_or(0, |e| e + 1);
    let name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '"' | '&');
    // A string of any form (`E'..'`, `U&'..'`, `$$..$$`): its prefix right
    // before it.
    if let Some(&(at, _)) = strings.iter().find(|&&(at, to)| to == end && at >= start)
        && masked[start..at].iter().all(|&c| name(c))
    {
        return true;
    }
    // A name or a quoted name, and the brackets after it.
    let mut i = start;
    while i < end && name(masked[i]) {
        // A quoted name's inside is blanked: skip to its closing quote.
        if masked[i] == '"' {
            i += 1;
            while i < end && masked[i] != '"' {
                i += 1;
            }
        }
        i += 1;
    }
    let named = i > start;
    while named && i < end && space(&masked[i]) {
        i += 1;
    }
    match masked.get(i) {
        _ if i == end => named,
        Some('(' | '[') => close(i).is_some_and(|c| c + 1 == end),
        _ => false,
    }
}

/// The field's `default` as the rules check it, and where it's written
/// (S9-10, S9-12): every literal [`literal`] reads, also where the model
/// reads it as no literal because Postgres reads the text as a value of the
/// column's own type (a number, a list, `bytea`), and one literal cast to
/// the column's own type, read as the literal inside. `Ok(None)` for a
/// default that's neither, such as `now()`; an error for a cast morm can't
/// check, which the rules refuse beside them.
fn sent(col: &ColDef) -> Result<Option<Sent>, String> {
    let Some(default) = col.default.as_deref() else {
        return Ok(None);
    };
    let span = col.default_span.unwrap_or_else(Span::call_site);
    let field = &col.path;
    let unread = || {
        format!(
            "`default = \"{default}\"` beside `{field}`'s rules is a cast morm can't check: it \
             checks a cast default only as one literal cast once to the column's own type, as \
             `'{{}}'::text[]`, `CAST('0' AS integer)` or `integer '0'`. Write the default as a \
             plain literal or such a cast, or drop the default or the rules"
        )
    };
    let read = as_postgres_reads(default);
    let (inner, ty) = match split_cast(&read) {
        Cast::None => {
            return Ok(literal(&read).map(|lit| Sent {
                lit,
                written: read.clone(),
                span,
                cast: None,
            }));
        }
        Cast::Unread => return Err(unread()),
        Cast::Of { inner, ty } => (inner, ty),
    };
    let (Some(lit), Some(canon)) = (literal(&inner), canonical(&ty)) else {
        return Err(unread());
    };
    if let Some(sql) = col.sql.as_deref()
        && canonical(sql).as_ref() != Some(&canon)
    {
        return Err(format!(
            "`default = \"{default}\"` beside `{field}`'s rules casts the literal to `{ty}`, \
             which isn't the column's own type, `{sql}`: Postgres reads it as `{ty}` before \
             storing it, so morm can't check it against the rules. Write the default as a \
             plain literal, or cast it to the column's own type"
        ));
    }
    Ok(Some(Sent {
        lit,
        written: inner,
        span,
        cast: Some((ty, canon)),
    }))
}

/// A literal default on a field `min` and `max` compare.
enum NumberDefault {
    Number(Number),
    /// `'NaN'`, which no bound takes.
    NaN,
    /// `'Infinity'` or `'-Infinity'`.
    Infinity {
        negative: bool,
    },
}

/// A space Postgres skips around a number or a list's elements.
fn pg_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// A literal default as the number Postgres stores: a quoted one is read as
/// the number types read text, spaces around it skipped, and `NaN`,
/// `Infinity` and `inf`, signed or not, in any case, as the floats and
/// `numeric` read them (Postgres 17.11 and 18.6).
fn number_default(lit: &Literal) -> Result<NumberDefault, &'static str> {
    match lit {
        Literal::Number(n) => Ok(NumberDefault::Number(n.clone())),
        Literal::Bool(_) => Err("a boolean isn't a number"),
        Literal::Str(s) => {
            let t = s.trim_matches(pg_space);
            match t.to_ascii_lowercase().as_str() {
                "nan" | "+nan" | "-nan" => Ok(NumberDefault::NaN),
                "inf" | "+inf" | "infinity" | "+infinity" => {
                    Ok(NumberDefault::Infinity { negative: false })
                }
                "-inf" | "-infinity" => Ok(NumberDefault::Infinity { negative: true }),
                _ => number(t).map(NumberDefault::Number).ok_or(
                    "morm reads quoted text on a number field only as a plain number, `NaN` or \
                     `Infinity`, the forms every number type reads alike",
                ),
            }
        }
    }
}

/// A bare number as the text Postgres stores it as in a text column: an
/// integer as its digits, and one with a point or an exponent as `numeric`
/// writes it, keeping as many digits after the point as written, less the
/// exponent (`5.0` is `5.0`, `1.50e1` is `15.0`, `1e3` is `1000`, `-0` is
/// `0`), as Postgres 17.11 and 18.6 store them.
fn number_as_text(written: &str) -> Option<String> {
    let s = written.trim();
    let n = number(s)?;
    let digits = s.trim_start_matches(['-', '+']);
    let (mantissa, exponent) = match digits.find(['e', 'E']) {
        Some(at) => (&digits[..at], digits[at + 1..].parse::<i64>().ok()?),
        None => (digits, 0),
    };
    let scale = if mantissa.contains('.') || digits.len() != mantissa.len() {
        let written = mantissa.split_once('.').map_or(0, |(_, f)| f.len());
        usize::try_from(i64::try_from(written).ok()? - exponent).unwrap_or(0)
    } else {
        0
    };
    let mut out = String::new();
    if n.negative {
        out.push('-');
    }
    out.push_str(if n.whole.is_empty() { "0" } else { &n.whole });
    if scale > 0 {
        out.push('.');
        out.push_str(&n.fraction);
        out.push_str(&"0".repeat(scale.saturating_sub(n.fraction.len())));
    }
    Some(out)
}

/// A literal default as the text a text column stores: a quoted one as
/// written, a number as [`number_as_text`], a boolean as `true` or
/// `false`.
fn text_default(lit: &Literal, written: &str) -> Option<String> {
    match lit {
        Literal::Str(s) => Some(s.clone()),
        Literal::Number(_) => number_as_text(written),
        Literal::Bool(b) => Some(b.to_string()),
    }
}

/// Why the macro can't count a list default.
const UNCOUNTED_LIST: &str = "morm counts the elements only of a plain one-dimensional list, as \
                              `'{}'` or `'{a,\"b c\",NULL}'`";

/// The elements in an array literal, as `array_in` counts them (each
/// element quoted or not, `NULL` among them); an error for anything else,
/// such as a nested list or one with its dimensions written.
fn array_count(s: &str) -> Result<usize, &'static str> {
    let t = s.trim_matches(pg_space);
    let inner = t
        .strip_prefix('{')
        .and_then(|r| r.strip_suffix('}'))
        .ok_or(UNCOUNTED_LIST)?;
    let chars: Vec<char> = inner.chars().collect();
    let mut i = 0;
    let skip = |i: &mut usize| {
        while chars.get(*i).copied().is_some_and(pg_space) {
            *i += 1;
        }
    };
    skip(&mut i);
    if i == chars.len() {
        return Ok(0);
    }
    let mut n = 0;
    loop {
        skip(&mut i);
        if chars.get(i) == Some(&'"') {
            i += 1;
            loop {
                match chars.get(i) {
                    None => return Err(UNCOUNTED_LIST),
                    Some('\\') => i += 2,
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some(_) => i += 1,
                }
            }
        } else {
            let start = i;
            loop {
                match chars.get(i) {
                    None | Some(',') => break,
                    Some('\\') => i += 2,
                    Some('{' | '}' | '"') => return Err(UNCOUNTED_LIST),
                    Some(_) => i += 1,
                }
            }
            if i == start || i > chars.len() {
                return Err(UNCOUNTED_LIST);
            }
        }
        n += 1;
        skip(&mut i);
        match chars.get(i) {
            None if i == chars.len() => return Ok(n),
            Some(',') => i += 1,
            _ => return Err(UNCOUNTED_LIST),
        }
    }
}

/// Why the macro can't count a `bytea` default.
const UNCOUNTED_BYTES: &str = "morm counts the bytes only of a `bytea` default Postgres takes, \
                               in hex (`'\\x0102'`) or escape form (`'ab\\000'`)";

/// The bytes in a `bytea` literal, as `byteain` reads it with
/// `standard_conforming_strings` on, Postgres's default: hex, `\x` and pairs
/// of digits with spaces between pairs, or escape form, where `\\` and
/// `\` with three octal digits are one byte each, and any other character
/// its UTF-8 bytes.
fn bytea_count(s: &str) -> Result<usize, &'static str> {
    let b = s.as_bytes();
    if let Some(hex) = s.strip_prefix("\\x") {
        let h = hex.as_bytes();
        let (mut i, mut n) = (0, 0);
        while i < h.len() {
            if matches!(h[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            } else if h[i].is_ascii_hexdigit() && h.get(i + 1).is_some_and(u8::is_ascii_hexdigit) {
                i += 2;
                n += 1;
            } else {
                return Err(UNCOUNTED_BYTES);
            }
        }
        return Ok(n);
    }
    let (mut i, mut n) = (0, 0);
    while i < b.len() {
        if b[i] != b'\\' {
            i += 1;
        } else if b.get(i + 1) == Some(&b'\\') {
            i += 2;
        } else if matches!(b.get(i + 1), Some(b'0'..=b'3'))
            && matches!(b.get(i + 2), Some(b'0'..=b'7'))
            && matches!(b.get(i + 3), Some(b'0'..=b'7'))
        {
            i += 4;
        } else {
            return Err(UNCOUNTED_BYTES);
        }
        n += 1;
    }
    Ok(n)
}

/// The checks of a literal default against the field's `len`, as Postgres
/// stores it (S9-4, S9-10): as text, a list or `bytea`, whichever the
/// field's type and `sql` make it, so each is a const assertion picked by
/// the type. A default the macro can't count is refused beside `len`,
/// saying why. `text` is false where the text's `len` is refused already.
fn default_len(col: &ColDef, len: &Len, text: bool, asserts: &mut TokenStream) {
    // A cast `sent` refuses is refused in `read`.
    let Ok(Some(sent)) = sent(col) else {
        return;
    };
    let (lit, span) = (&sent.lit, sent.span);
    let p = quote!(::morm::__private);
    let v = value(col);
    let field = &col.path;
    let default = col.default.as_deref().unwrap_or_default();
    let within = |n: usize| n >= len.lo as usize && len.hi.is_none_or(|hi| n <= hi as usize);
    let verdict = |count: Result<usize, &str>, what: &str| match count {
        Ok(n) if within(n) => None,
        Ok(_) => Some(format!(
            "`default = \"{default}\"` breaks `{field}`'s own `len`: a row that leaves `{field}` \
             to the database would hold a value its rules refuse. Change the default or the rule"
        )),
        Err(why) => Some(format!(
            "`default = \"{default}\"` beside `{field}`'s `len`: {why}, so morm can't check the \
             default against the rule. Write the default as {what}, or drop the default or the \
             `len`"
        )),
    };
    let quoted = match lit {
        Literal::Str(s) => Ok(s.as_str()),
        _ => Err("a list's or `bytea`'s default is quoted text"),
    };
    let text_v = text
        .then(|| {
            verdict(
                sent.text().map(|t| t.chars().count()).ok_or(""),
                "quoted text",
            )
        })
        .flatten();
    let list_v = verdict(
        quoted.and_then(|s| {
            if counts_list(col.sql.as_deref()) {
                array_count(s)
            } else {
                Err(
                    "the `sql` names a type whose element separator morm doesn't know (`box` \
                     uses `;`, and a type of an extension may pick its own)",
                )
            }
        }),
        "a plain list, as `'{a,b}'`",
    );
    let bytes_v = verdict(quoted.and_then(bytea_count), "hex, as `'\\x0102'`");
    // Which the field is: text, `Vec<u8>` on `bytea` (measured in bytes,
    // as `db_check` measures it), or another list.
    let bytea = col.sql.as_deref().is_none_or(is_bytea);
    let kind = probe(col, "KIND");
    for (message, is) in [
        (text_v, quote!(TEXT)),
        (bytes_v, quote!(!TEXT && BYTES)),
        (list_v, quote!(!TEXT && !BYTES)),
    ] {
        let Some(message) = message else { continue };
        let text = respan(quote!(<#v as #p::RuleLen>::TEXT), span);
        let assert = respan(quote!(::core::assert!(!(#is), "{}", #message);), span);
        asserts.extend(quote!(const _: () = {
            const TEXT: bool = #text;
            const KIND: #p::Kind = #kind;
            const BYTES: bool = #bytea && ::core::matches!(KIND, #p::Kind::Bytes);
            #assert
        };));
    }
}

/// Adds `e` to `errors`.
fn add(errors: &mut Option<syn::Error>, e: syn::Error) {
    match errors {
        Some(all) => all.combine(e),
        None => *errors = Some(e),
    }
}

/// `r`'s value, or `None` with its error added to `errors`.
fn ok<T>(errors: &mut Option<syn::Error>, r: syn::Result<T>) -> Option<T> {
    r.map_err(|e| add(errors, e)).ok()
}

/// `<T as Ruled>::Value` for `col`'s field type `T`.
fn value(col: &ColDef) -> TokenStream {
    let ty = &col.emit_ty;
    quote!(<#ty as ::morm::__private::Ruled>::Value)
}

/// Whether the number, rounded to the nearest `f32` and `f64`, is finite and
/// not zero unless it is (as `DefaultLiteral`'s checks read it), and those
/// values.
fn floats(n: &Number) -> (bool, bool, f32, f64) {
    let text = n.text();
    let zero = n.whole.is_empty() && n.fraction.is_empty();
    let f32v = text.parse::<f32>().unwrap_or(f32::INFINITY);
    let f64v = text.parse::<f64>().unwrap_or(f64::INFINITY);
    let ok32 = f32v.is_finite() && (zero || f32v != 0.0);
    let ok64 = f64v.is_finite() && (zero || f64v != 0.0);
    (ok32, ok64, f32v, f64v)
}

/// The bound as an expression of the value's type, and the const
/// assertion that the type holds it.
fn bound_tokens(col: &ColDef, k: &str, b: &Bound) -> (TokenStream, TokenStream) {
    let v = value(col);
    let p = quote!(::morm::__private);
    let (ok32, ok64, f32v, f64v) = floats(&b.n);
    let fit = quote!(#p::FloatFit { f32: #ok32, f64: #ok64 });
    let field = &col.path;
    let written = &b.written;
    let (ctor, args, fits, fit_args, message) = match b.n.magnitude() {
        Some(m) => {
            let negative = b.n.negative;
            (
                quote!(int),
                quote!(#negative, #m),
                quote!(bound_takes_int),
                quote!(#negative, #m, #fit),
                format!(
                    "`{k} = {written}` doesn't fit `{field}`'s type: it holds no such integer, \
                     or for a float, the number is past its range"
                ),
            )
        }
        None => {
            let text = b.n.text();
            let (whole, scale, total) = b.n.digits();
            let f32l = proc_macro2::Literal::f32_suffixed(if ok32 { f32v } else { 0.0 });
            let f64l = proc_macro2::Literal::f64_suffixed(if ok64 { f64v } else { 0.0 });
            (
                quote!(decimal),
                quote!(#text, #f32l, #f64l),
                quote!(bound_takes_decimal),
                quote!(#whole, #scale, #total, #fit),
                format!(
                    "`{k} = {written}` isn't held exactly by `{field}`'s type: it holds too few \
                     digits, before or after the point, or for a float, the number is past its \
                     range or so small it would be zero"
                ),
            )
        }
    };
    // Only the paths point at the rule, so an error names it; the numbers
    // keep the macro's own span, which lints don't read as the user's text.
    let ctor = respan(quote!(<#v as #p::RuleBound>::#ctor), b.span);
    let fits = respan(quote!(#p::#fits::<#v>), b.span);
    let assert = respan(quote!(::core::assert!(FITS, #message);), b.span);
    (
        quote!(#ctor(#args)),
        quote!(const _: () = {
            const FITS: bool = #fits(#fit_args);
            #assert
        };),
    )
}

/// With `db_check` on a field whose `sql` names a float column, that the
/// field's type reads the bound as the column does: an `f32` field on
/// `double precision` holds `0.7` as `0.699999988..`, below the column's
/// `0.7`, so the app would take a value the CHECK refuses. Any other column
/// reads the literal as the field's own type does.
fn rounds_alike(col: &ColDef, k: &str, b: &Bound) -> Option<TokenStream> {
    let column = col.sql.as_deref().and_then(float_column)?;
    let (ok32, ok64, f32v, f64v) = floats(&b.n);
    let widened = f64::from(f32v);
    let same = ok32 && ok64 && widened == f64v;
    let (rounds, name) = match column {
        FloatColumn::Real => (quote!(ToF32), "real"),
        FloatColumn::Double => (quote!(ToF64), "double precision"),
    };
    let v = value(col);
    let p = quote!(::morm::__private);
    let field = &col.path;
    let written = &b.written;
    let message = format!(
        "`{k} = {written}` with `db_check` on `{field}`: the `{name}` column reads the bound \
         as `{f64v}` and `f32` as `{widened}`, so the field's type and the CHECK would disagree \
         at the bound. Write the bound as both read it, or make the field's type match the \
         column"
    );
    let assert = respan(quote!(::core::assert!(ALIKE, #message);), b.span);
    Some(quote!(const _: () = {
        const ALIKE: bool = #p::rounds_as_column::<#v>(#p::Rounds::#rounds, #same);
        #assert
    };))
}

/// One field's checks, the body of its `FieldRules::check` reading `value`,
/// and their const assertions.
fn checks(col: &ColDef, r: &ColRules, asserts: &mut TokenStream) -> TokenStream {
    let p = quote!(::morm::__private);
    let v = value(col);
    let ty = &col.emit_ty;
    let field = &col.path;
    let refuse = |code: &str, message: String| {
        quote!(errors.push(::morm::FieldError::new(
            ::core::option::Option::Some(#field),
            #code,
            #message,
        ));)
    };
    let mut body = TokenStream::new();
    let mut span = None;
    for (k, b, op, says) in [
        ("min", &r.min, quote!(>=), "at least"),
        ("max", &r.max, quote!(<=), "at most"),
    ] {
        let Some(b) = b else { continue };
        span.get_or_insert(b.span);
        let (bound, check) = bound_tokens(col, k, b);
        asserts.extend(check);
        if r.db_check {
            asserts.extend(rounds_alike(col, k, b));
        }
        let no = refuse(k, format!("must be {says} {}", b.written));
        body.extend(quote!(if !(value #op &#bound) { #no }));
    }
    if let Some(len) = &r.len {
        span.get_or_insert(len.span);
        let lo = len.lo as usize;
        let hi = match len.hi {
            Some(hi) => quote!(#hi as usize),
            None => quote!(usize::MAX),
        };
        let message = match len.hi {
            Some(hi) if hi == len.lo => format!("length must be {hi}"),
            Some(hi) if len.lo == 0 => format!("length must be at most {hi}"),
            Some(hi) => format!("length must be {} to {hi}", len.lo),
            None => format!("length must be at least {}", len.lo),
        };
        // What only text, not a list, can break: Postgres measuring the
        // column otherwise (S9-2, S9-3), or a default outside the range
        // (S9-4).
        let mut text_only = |span: Span, message: String| {
            let text = respan(quote!(<#v as #p::RuleLen>::TEXT), span);
            let assert = respan(quote!(::core::assert!(!TEXT, "{}", #message);), span);
            asserts.extend(quote!(const _: () = {
                const TEXT: bool = #text;
                #assert
            };));
        };
        let sql = col.sql.as_deref().unwrap_or_default();
        let rewrites = col.sql.as_deref().and_then(rewrites_text).is_some();
        match col.sql.as_deref().map(text_rules) {
            Some(TextRules::Pads) => {
                text_only(len.span, format!("`len` on `{field}`: {}", differs(col)))
            }
            _ if rewrites => text_only(len.span, format!("`len` on `{field}`: {}", differs(col))),
            Some(TextRules::Other) if r.db_check => text_only(
                len.span,
                format!(
                    "`db_check` writes a text's `len` as a CHECK only on a `text`, `varchar` or \
                 `citext` column, and `{field}`'s `sql` is `{sql}`, which Postgres may measure \
                 otherwise or not at all: drop `db_check`, or use `check` for a CHECK of your own"
                ),
            ),
            _ => {}
        }
        // S9-11: Postgres refuses a `varchar(n)` value past `n` characters,
        // or cuts trailing spaces to fit, so no value it holds keeps a
        // longer minimum; with a collation too (S9-13).
        if let Some(n) = varchar_length(sql)
            && i64::from(len.lo) > n
        {
            text_only(
                len.span,
                format!(
                    "`len` on `{field}` asks for at least {} characters, and no value the \
                     `{sql}` column holds is that long: Postgres refuses a longer value, or cuts \
                     its trailing spaces to fit, so a value the app took would be stored breaking \
                     the rule. Lower the `len`, or widen the column",
                    len.lo
                ),
            );
        }
        // Text on a column that measures it otherwise is refused above.
        let text = col.sql.as_deref().map(text_rules) != Some(TextRules::Pads) && !rewrites;
        default_len(col, len, text, asserts);
        let no = refuse("len", message);
        let len_in = respan(quote!(<#v as #p::RuleLen>::len_in), len.span);
        body.extend(quote!(if !#len_in(value, #lo, #hi) { #no }));
    }
    if let Some((choices, cspan)) = &r.choices {
        span.get_or_insert(*cspan);
        let no = refuse("choices", format!("must be one of: {}", choices.join(", ")));
        let rule_text = respan(quote!(<#v as #p::RuleText>::rule_text), *cspan);
        body.extend(quote!(match #rule_text(value) {
            #(#choices)|* => {}
            _ => { #no }
        }));
    }
    // S9-12: with no `sql`, the column is the field type's own, so a cast
    // default is checked as its literal only where the cast names that
    // type.
    if col.sql.is_none()
        && r.declarative()
        && let Ok(Some(Sent {
            cast: Some((ty, canon)),
            span,
            ..
        })) = sent(col)
    {
        let default = col.default.as_deref().unwrap_or_default();
        let rendered = canon.render();
        let column = probe(col, "COLUMN");
        let message = format!(
            "`default = \"{default}\"` beside `{field}`'s rules casts the literal to `{ty}`, \
             which isn't the column's own type, the one `{field}`'s type maps to: Postgres reads \
             it as `{ty}` before storing it, so morm can't check it against the rules. Write the \
             default as a plain literal, or cast it to the column's own type"
        );
        let same = respan(quote!(#p::same_text), span);
        let assert = respan(quote!(::core::assert!(SAME, "{}", #message);), span);
        asserts.extend(quote!(const _: () = {
            const SAME: bool = #same(#column, #rendered);
            #assert
        };));
    }
    if body.is_empty() {
        return body;
    }
    let read = respan_bound(
        quote!(<#ty as #p::Ruled>::ruled(value)),
        span.unwrap_or_else(Span::call_site),
    );
    quote!(
        if let ::core::option::Option::Some(value) = #read {
            #body
        }
    )
}

/// R-0424: Postgres rounds a value past a `numeric(p, s)` column's scale
/// without complaint, so a field the app writes on one, of an exact number
/// type (`Decimal`, `morm::Numeric`, or an `Option` or list of one), refuses
/// such a value with a validation error, as a rule of the column. Use
/// `clean` when rounding is what you want. Any other type, an integer among
/// them, holds no digit past the scale, and the check is nothing.
fn scale_check(col: &ColDef) -> TokenStream {
    if col.flat.is_some() || !col.writable() || col.identity || col.db_set {
        return TokenStream::new();
    }
    let Some(Stores::Numeric(scale)) = col.sql.as_deref().map(stores) else {
        return TokenStream::new();
    };
    let ty = &col.emit_ty;
    let field = &col.path;
    let message = if scale >= 0 {
        format!(
            "has more than {scale} digits after the point, which the column would round; round \
             it with `clean` if that's what you want"
        )
    } else {
        format!(
            "isn't a multiple of 1{}, which the column would round to; round it with `clean` if \
             that's what you want",
            "0".repeat(usize::try_from(scale.unsigned_abs()).unwrap_or(0))
        )
    };
    quote!(
        {
            #[allow(unused_imports)]
            use ::morm::__private::NotScaled as _;
            if ::morm::__private::Probe::<#ty>::past_scale(value, #scale) {
                errors.push(::morm::FieldError::new(
                    ::core::option::Option::Some(#field),
                    "scale",
                    #message,
                ));
            }
        }
    )
}

/// One field's `clean` in `clean` or `clean_blocking`, through its
/// column's `FieldRules`.
fn clean_call(col: &ColDef, field_rules: &TokenStream, span: Span) -> TokenStream {
    let member = &col.member;
    // The whole call points at the `clean`, so a field type without
    // `Default` is refused there.
    respan_bound(
        quote!(
            ::morm::__private::put_back(
                #field_rules::clean(::morm::__private::Cleaned::take_for_clean(&mut self.#member)),
                &mut self.#member,
            )?;
        ),
        span,
    )
}

/// The model's own columns with their rules, in field order. A flattened
/// set's columns take none: the set refuses the keys.
fn ruled(def: &ModelDef) -> impl Iterator<Item = (&ColDef, syn::Result<Option<ColRules>>)> {
    def.cols
        .iter()
        .filter(|c| c.flat.is_none())
        .map(|c| (c, read(c)))
}

fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    let Ok(def) = parse(ir) else {
        return Ok(());
    };
    let ident = &ir.ident;
    let p = quote!(::morm::__private);
    let mut errors: Option<syn::Error> = None;
    let mut asserts = TokenStream::new();
    // Each column's FieldRules and CleanNow, on its marker type.
    let mut per_column = TokenStream::new();
    let mut check = TokenStream::new();
    let mut clean = TokenStream::new();
    let mut blocking = TokenStream::new();
    let mut rules = Vec::new();
    for (col, r) in ruled(&def) {
        match r {
            Ok(Some(r)) => rules.push((col, r)),
            Ok(None) => {}
            Err(e) => add(&mut errors, e),
        }
    }
    if let Some(e) = errors {
        return Err(e);
    }
    // Every column `F` holds; one with rules is never `deprecated`, the one
    // kind `F` leaves out, since `read` refuses them there.
    for col in def.cols.iter().filter(|c| c.read()) {
        let ty = &col.emit_ty;
        let m = marker(ident, &def, col);
        let r = rules
            .iter()
            .find(|(c, _)| std::ptr::eq(*c, col))
            .map(|(_, r)| r);
        let scale = scale_check(col);
        let Some(r) = r else {
            if scale.is_empty() {
                per_column.extend(quote!(
                    impl #p::FieldRules<#ty> for #m {}
                    impl #p::CleanNow for #m {}
                ));
            } else {
                // R-0424: the scale check alone.
                let member = &col.member;
                check.extend(quote!(<#m as #p::FieldRules<#ty>>::check(&self.#member, errors);));
                per_column.extend(quote!(
                    impl #p::FieldRules<#ty> for #m {
                        const RULES: bool = true;
                        #[inline]
                        fn check(value: &#ty, errors: &mut ::morm::ValidationErrors) {
                            #scale
                        }
                    }
                    impl #p::CleanNow for #m {}
                ));
            }
            continue;
        };
        let field_rules = quote!(<#m as #p::FieldRules<#ty>>);
        let mut body = checks(col, r, &mut asserts);
        body.extend(scale);
        let member = &col.member;
        let check_fn = (!body.is_empty()).then(|| {
            check.extend(quote!(#field_rules::check(&self.#member, errors);));
            quote!(
                const RULES: bool = true;
                #[inline]
                fn check(value: &#ty, errors: &mut ::morm::ValidationErrors) {
                    #body
                }
            )
        });
        let clean_fn = r.clean.as_ref().map(|(path, span)| {
            let call = clean_call(col, &field_rules, *span);
            if r.blocking {
                blocking.extend(call);
            } else {
                clean.extend(call);
            }
            // The call points at the `clean`, so a function of another
            // signature or error type is refused there, naming both types.
            // In the marker's impl `Self` is the marker, so a path from
            // `Self` names the model.
            // A base's field's path resolves where the base is written,
            // through the base (S6-21).
            let call = match &col.base {
                Some((base, i)) => {
                    respan_bound(quote!(<#base as #p::BaseClean<#i>>::clean(value)), *span)
                }
                None => {
                    let mut path = path.clone();
                    if path.leading_colon.is_none()
                        && let Some(first) = path.segments.first_mut()
                        && first.ident == "Self"
                    {
                        first.ident = syn::Ident::new(&ident.to_string(), first.ident.span());
                    }
                    respan_bound(quote!(#path(value)), *span)
                }
            };
            let blocking = r.blocking;
            quote!(
                const CLEAN: bool = true;
                const BLOCKING: bool = #blocking;
                #[inline]
                fn clean(value: #ty) -> ::morm::Result<#ty> {
                    #call
                }
            )
        });
        let now = (!r.blocking).then(|| quote!(impl #p::CleanNow for #m {}));
        per_column.extend(quote!(
            impl #p::FieldRules<#ty> for #m {
                #check_fn
                #clean_fn
            }
            #now
        ));
    }
    let check = (!check.is_empty()).then(|| {
        quote!(
            const RULES: bool = true;
            #[inline]
            fn check_rules(&self, errors: &mut ::morm::ValidationErrors) {
                #check
            }
        )
    });
    let clean = (!clean.is_empty()).then(|| {
        quote!(
            const CLEAN: bool = true;
            #[inline]
            fn clean(&mut self) -> ::morm::Result<()> {
                #clean
                ::core::result::Result::Ok(())
            }
        )
    });
    let blocking = (!blocking.is_empty()).then(|| {
        quote!(
            const CLEAN_BLOCKING: bool = true;
            #[inline]
            fn clean_blocking(&mut self) -> ::morm::Result<()> {
                #blocking
                ::core::result::Result::Ok(())
            }
        )
    });
    out.extend(quote!(
        impl #p::Rules for #ident {
            #check
            #clean
            #blocking
        }
        #per_column
        #asserts
    ));
    Ok(())
}

/// A piece of a `db_check` CHECK's text.
enum Piece {
    Text(String),
    /// The function `len` measures the column with.
    LenFn,
    /// For a float, this text, refusing `NaN`, which Postgres orders above
    /// every number, so a `min` alone would let it through where the app
    /// refuses it; empty for any other type.
    NotNan(String),
}

/// Each `db_check` field's CHECK, `__CHK_{table}_{column}_rules__`, as an
/// `Option<ConstraintMeta>` expression (R-0302).
fn constraints(def: &ModelDef) -> Vec<TokenStream> {
    ruled(def)
        .filter_map(|(col, r)| match r {
            Ok(Some(r)) if r.db_check && col.stored() => Some(db_check(&def.table, col, &r)),
            _ => None,
        })
        .collect()
}

fn db_check(table: &str, col: &ColDef, r: &ColRules) -> TokenStream {
    let q = quote_ident(&col.name);
    let mut rules: Vec<Vec<Piece>> = Vec::new();
    if let Some(b) = &r.min {
        rules.push(vec![Piece::Text(format!("{q} >= '{}'", b.n.text()))]);
    }
    if let Some(b) = &r.max {
        rules.push(vec![Piece::Text(format!("{q} <= '{}'", b.n.text()))]);
    }
    if r.min.is_some() && r.max.is_none() {
        let last = rules.last_mut().expect("the min's");
        last.push(Piece::NotNan(format!(" AND {q} <> 'NaN'")));
    }
    if let Some(len) = &r.len {
        let measured =
            |op: &str, n: u32| vec![Piece::LenFn, Piece::Text(format!("({q}) {op} {n}"))];
        match len.hi {
            Some(hi) if hi == len.lo => rules.push(measured("=", hi)),
            hi => {
                if len.lo > 0 {
                    rules.push(measured(">=", len.lo));
                }
                if let Some(hi) = hi {
                    rules.push(measured("<=", hi));
                }
            }
        }
    }
    if let Some((choices, _)) = &r.choices {
        let list: Vec<String> = choices
            .iter()
            .map(|c| format!("'{}'", c.replace('\'', "''")))
            .collect();
        rules.push(vec![Piece::Text(format!("{q} IN ({})", list.join(", ")))]);
    }
    // Joined, with neighbouring text merged.
    let mut pieces: Vec<Piece> = vec![Piece::Text("CHECK (".to_owned())];
    let mut add = |piece: Piece| match (pieces.last_mut(), piece) {
        (Some(Piece::Text(last)), Piece::Text(t)) => last.push_str(&t),
        (_, piece) => pieces.push(piece),
    };
    for (i, rule) in rules.into_iter().enumerate() {
        if i > 0 {
            add(Piece::Text(" AND ".to_owned()));
        }
        for piece in rule {
            add(piece);
        }
    }
    add(Piece::Text(")".to_owned()));
    let name = format!("__CHK_{table}_{}_rules__", col.name);
    let p = quote!(::morm::__private);
    let meta = |definition: TokenStream| {
        quote!(::core::option::Option::Some(#p::meta::ConstraintMeta {
            name: #name,
            kind: #p::meta::ConstraintKind::Check,
            definition: #definition,
        }))
    };
    if let [Piece::Text(all)] = pieces.as_slice() {
        return meta(quote!(#all));
    }
    let v = value(col);
    let parts = pieces.iter().map(|piece| match piece {
        Piece::Text(t) => quote!(#t),
        Piece::LenFn => quote!(MEASURE),
        Piece::NotNan(t) => quote!(if <#v as #p::RuleBound>::NAN { #t } else { "" }),
    });
    let measure = pieces
        .iter()
        .any(|piece| matches!(piece, Piece::LenFn))
        .then(|| {
            // `Vec<u8>` on `bytea` is measured in bytes, as any other list is in
            // elements (the shape CHECK's test, `model_types`).
            let bytea = col.sql.as_deref().is_none_or(is_bytea);
            let kind = probe(col, "KIND");
            quote!(
                const KIND: #p::Kind = #kind;
                const MEASURE: &str = if #bytea && ::core::matches!(KIND, #p::Kind::Bytes) {
                    "octet_length"
                } else {
                    <#v as #p::RuleLen>::SQL
                };
            )
        });
    let definition = meta(quote!(#p::utf8(BYTES)));
    quote!({
        #measure
        const PARTS: &[&str] = &[#(#parts),*];
        const LEN: usize = #p::join_len(PARTS);
        const BYTES: &[u8] = &#p::join::<LEN>(PARTS);
        #definition
    })
}

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;
    use quote::quote;

    use super::*;

    fn ir(item: TokenStream) -> StructIr {
        StructIr::parse(Kind::Model, quote!(table = "t"), item).unwrap()
    }

    /// This feature's own output for `item`.
    fn own(item: TokenStream) -> String {
        let mut out = TokenStream::new();
        expand(&ir(item), &mut out).unwrap();
        out.to_string()
    }

    /// The messages `#[model]` refuses `item` with.
    fn errors(item: TokenStream) -> Vec<String> {
        match crate::expand::expand(&ir(item)) {
            Ok(_) => Vec::new(),
            Err(e) => e.into_iter().map(|e| e.to_string()).collect(),
        }
    }

    // covers: R-0295
    #[test]
    fn a_field_without_rules_generates_no_code() {
        // No rules anywhere: the empty impl, whose defaults do nothing, and
        // an empty FieldRules and CleanNow on each column's marker, which
        // generic code asks for and which hold no code either.
        let none = own(quote!(
            struct S {
                #[col(pk)]
                id: i64,
                #[col(sql = "text", default = "'x'")]
                name: String,
                note: Option<String>,
            }
        ));
        assert_eq!(
            none,
            quote!(
                impl ::morm::__private::Rules for S {}
                impl ::morm::__private::FieldRules<i64> for __morm_S::id {}
                impl ::morm::__private::CleanNow for __morm_S::id {}
                impl ::morm::__private::FieldRules<String> for __morm_S::name {}
                impl ::morm::__private::CleanNow for __morm_S::name {}
                impl ::morm::__private::FieldRules<Option<String> > for __morm_S::note {}
                impl ::morm::__private::CleanNow for __morm_S::note {}
            )
            .to_string()
        );
        // One field with a rule beside two without: only it is read, and
        // only its FieldRules has a body.
        let one = own(quote!(
            struct S {
                #[col(pk)]
                id: i64,
                #[col(min = 1)]
                qty: i32,
                note: String,
            }
        ));
        assert!(one.contains("self . qty"), "{one}");
        assert!(!one.contains("self . id"), "{one}");
        assert!(!one.contains("self . note"), "{one}");
        assert!(!one.contains("fn clean"), "{one}");
        for empty in [
            "FieldRules < i64 > for __morm_S :: id { }",
            "FieldRules < String > for __morm_S :: note { }",
        ] {
            assert!(one.contains(empty), "{empty} in {one}");
        }
        assert!(
            one.contains("FieldRules < i32 > for __morm_S :: qty { const RULES"),
            "{one}"
        );
        // The whole expansion of a model with no rules names none of the
        // rule traits.
        let all = crate::expand::expand(&ir(quote!(
            struct S {
                a: i32,
                b: String,
            }
        )))
        .unwrap()
        .to_string();
        for name in [
            "Ruled",
            "RuleBound",
            "RuleLen",
            "RuleText",
            "Cleaned",
            "check_rules",
        ] {
            assert!(!all.contains(name), "{name} in {all}");
        }
    }

    // covers: R-0295, R-0291
    #[test]
    fn rules_are_inline_and_clean_is_a_direct_call() {
        let out = own(quote!(
            struct S {
                #[col(min = 1, max = 100)]
                qty: i32,
                #[col(len = "3..=65")]
                username: String,
                #[col(choices = "admin,user,system")]
                kind: String,
                #[col(clean = "hash_password", blocking)]
                password: String,
                #[col(clean = "crate::text::trim")]
                name: String,
            }
        ));
        // A comparison per bound, a length check and a match, in place.
        assert!(out.contains("if ! (value >= &"), "{out}");
        assert!(out.contains("if ! (value <= &"), "{out}");
        assert!(
            out.contains(":: len_in (value , 3usize , 65u32 as usize)"),
            "{out}"
        );
        assert!(
            out.contains("\"admin\" | \"user\" | \"system\" => { }"),
            "{out}"
        );
        // Each field's checks and clean are its column's FieldRules, which
        // the whole row's methods call directly, the blocking clean in
        // clean_blocking.
        let call = |field: &str| {
            format!(
                "< __morm_S :: {field} as :: morm :: __private :: FieldRules < String >> :: \
                 clean (:: morm :: __private :: Cleaned :: take_for_clean (& mut self . {field}))"
            )
        };
        let blocking_at = out.find("fn clean_blocking").unwrap();
        let clean_at = out.find("fn clean (& mut self)").unwrap();
        let hash_at = out.find(&call("password")).unwrap();
        let trim_at = out.find(&call("name")).unwrap();
        assert!(clean_at < trim_at && trim_at < blocking_at && blocking_at < hash_at);
        for field in ["qty", "username", "kind"] {
            assert!(
                out.contains(&format!(":: check (& self . {field} , errors) ;")),
                "{field} in {out}"
            );
        }
        // Each clean function is called by its path, in its column's
        // FieldRules, which says whether it's blocking; only that column
        // lacks CleanNow.
        assert!(
            out.contains(
                "for __morm_S :: password { const CLEAN : bool = true ; \
                 const BLOCKING : bool = true ; # [inline] \
                 fn clean (value : String) -> :: morm :: Result < String > { hash_password (value) } }"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "const BLOCKING : bool = false ; # [inline] \
                 fn clean (value : String) -> :: morm :: Result < String > { crate :: text :: trim (value) } }"
            ),
            "{out}"
        );
        assert!(!out.contains("CleanNow for __morm_S :: password"), "{out}");
        for field in ["qty", "username", "kind", "name"] {
            assert!(
                out.contains(&format!("CleanNow for __morm_S :: {field} {{ }}")),
                "{field} in {out}"
            );
        }
        // Nothing is called through a pointer or a trait object.
        for pointer in ["fn (", "dyn ", "as fn"] {
            assert!(!out.contains(pointer), "{pointer} in {out}");
        }
    }

    // covers: R-0176, R-0292
    #[test]
    fn bounds_are_checked_against_the_fields_type_at_compile_time() {
        let out = own(quote!(
            struct S {
                #[col(min = -5, max = 2.5)]
                x: f64,
            }
        ));
        let value = "< f64 as :: morm :: __private :: Ruled > :: Value";
        assert!(
            out.contains(&format!("bound_takes_int :: < {value} > (true , 5u128")),
            "{out}"
        );
        assert!(
            out.contains(&format!(
                "bound_takes_decimal :: < {value} > (1u32 , 1u32 , 2u32"
            )),
            "{out}"
        );
        assert!(out.contains("decimal (\"2.5\" , 2.5f32 , 2.5f64)"), "{out}");
    }

    /// The one message `#[model]` refuses a struct of `field` with.
    fn refused(field: TokenStream) -> String {
        let all = errors(quote!(
            struct S {
                #field
            }
        ));
        assert_eq!(all.len(), 1, "{all:?}");
        all.into_iter().next().unwrap()
    }

    // covers: R-0176, R-0292
    #[test]
    fn bounds_that_cant_work_are_refused() {
        assert_eq!(
            refused(quote!(#[col(min = 5, max = 4)] a: i32)),
            "`min = 5` is above `max = 4`, so no value passes"
        );
        assert_eq!(
            refused(quote!(#[col(min = -1, max = -2)] a: i32)),
            "`min = -1` is above `max = -2`, so no value passes"
        );
        assert_eq!(
            refused(quote!(#[col(min = 0.25, max = 0.2)] a: f64)),
            "`min = 0.25` is above `max = 0.2`, so no value passes"
        );
        assert!(
            errors(quote!(
                struct S {
                    #[col(min = 2, max = 2)]
                    a: i32,
                }
            ))
            .is_empty()
        );
        assert!(
            errors(quote!(
                struct S {
                    #[col(min = -2, max = 0.5)]
                    a: f64,
                }
            ))
            .is_empty()
        );
        for bad in [
            quote!(min = "1"),
            quote!(min = x),
            quote!(min),
            quote!(min = 1 + 1),
        ] {
            assert_eq!(
                refused(quote!(#[col(#bad)] a: i32)),
                "`min` takes a number, as in `min = 1`, `min = -5` or `min = 0.5`"
            );
        }
        assert_eq!(
            refused(quote!(#[col(max = 5i32)] a: i32)),
            "write `max` without a type suffix: the field's type is the bound's"
        );
        assert_eq!(
            refused(quote!(#[col(max = 1e5000)] a: f64)),
            "`max = 1e5000` is too large or too small to be a bound"
        );
        assert_eq!(
            refused(quote!(#[col(min = 1, min = 2)] a: i32)),
            "`min` is given twice"
        );
    }

    // covers: R-0176, R-0292, R-0302
    #[test]
    fn other_rules_that_cant_work_are_refused() {
        for bad in ["3", "a..b", "3..=x", "..=", "-1..3"] {
            assert_eq!(
                refused(quote!(#[col(len = #bad)] a: String)),
                "`len` takes a range of lengths, as in `len = \"3..=65\"`, `\"3..65\"`, \
                 `\"3..\"`, `\"..=65\"` or `\"..65\"`",
                "{bad}"
            );
        }
        assert_eq!(
            refused(quote!(#[col(len = "")] a: String)),
            "`len` can't be empty"
        );
        for empty in ["5..3", "..0", "3..3", "4..=3"] {
            assert_eq!(
                refused(quote!(#[col(len = #empty)] a: String)),
                format!("`len = \"{empty}\"` holds no length, so no value passes")
            );
        }
        for all in ["0..", ".."] {
            assert_eq!(
                refused(quote!(#[col(len = #all)] a: String)),
                format!("`len = \"{all}\"` holds every length, so it checks nothing")
            );
        }
        assert_eq!(
            refused(quote!(#[col(choices = "a,,b")] a: String)),
            "`choices` has an empty choice: write them as `choices = \"a,b,c\"`"
        );
        assert_eq!(
            refused(quote!(#[col(choices = "a, b,a")] a: String)),
            "`choices` names `a` twice"
        );
        assert_eq!(
            refused(quote!(#[col(clean = "not a path")] a: String)),
            "`clean` takes a function's path, as in `clean = \"hash_password\"`, a \
             `fn(T) -> morm::Result<T>` with `T` the field's type"
        );
        assert_eq!(
            refused(quote!(#[col(blocking)] a: String)),
            "`blocking` marks a slow `clean`, so it needs `clean` beside it"
        );
        assert_eq!(
            refused(quote!(#[col(blocking = true, clean = "f")] a: String)),
            "`blocking` takes no value: write `blocking` on its own"
        );
        assert_eq!(
            refused(quote!(#[col(db_check, clean = "f")] a: String)),
            "`db_check` writes the field's `min`, `max`, `len` and `choices` as a CHECK, so \
             it needs one of them beside it"
        );
        assert_eq!(
            refused(quote!(#[col(expr = "1", min = 0)] a: i32)),
            "rules and `clean` check what the app writes, and `a` is computed (`expr`), so \
             the app never writes it"
        );
        assert_eq!(
            refused(quote!(#[col(generated = "b * 2", clean = "f")] a: i32)),
            "rules and `clean` check what the app writes, and `a` is generated \
             (`generated`), so the app never writes it"
        );
        // S9-14: a bound finer than a `numeric(p, s)` column's scale.
        for (sql, rules, k, written, keeps) in [
            (
                "numeric(5,1)",
                quote!(max = 0.25),
                "max",
                "0.25",
                "1 digit after the point",
            ),
            (
                "numeric(5,1)",
                quote!(min = 0.25, max = 9.9, db_check),
                "min",
                "0.25",
                "1 digit after the point",
            ),
            (
                "decimal(5, 0)",
                quote!(min = 0.5),
                "min",
                "0.5",
                "0 digits after the point",
            ),
            (
                "numeric(5,-1)",
                quote!(max = 5.0),
                "max",
                "5.0",
                "only multiples of 10",
            ),
            (
                "numeric(5,-2)",
                quote!(max = 150),
                "max",
                "150",
                "only multiples of 100",
            ),
        ] {
            assert_eq!(
                refused(quote!(#[col(sql = #sql, #rules)] a: f64)),
                format!(
                    "`{k} = {written}` is finer than `a`'s `{sql}` column keeps ({keeps}): \
                     Postgres rounds a value at the bound past it, so the app would take a value \
                     that's stored breaking the rule. Round the bound to the column's scale, or \
                     widen the scale"
                ),
                "{sql} {rules}"
            );
        }
        for (sql, rules) in [
            ("numeric(5,1)", quote!(max = 0.2)),
            ("numeric(5,1)", quote!(min = 0.25e1, max = 9.90)),
            ("numeric(5,-1)", quote!(max = 50.0)),
            ("numeric", quote!(max = 0.125)),
        ] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(sql = #sql, #rules)]
                        a: f64,
                    }
                ))
                .is_empty(),
                "{sql} {rules}"
            );
        }
    }

    // covers: R-0176, R-0292
    #[test]
    fn rules_on_fields_the_app_never_writes_are_refused() {
        // S9-1: a value the database fills, or one the app never sends.
        assert_eq!(
            refused(quote!(#[col(pk, identity, min = 1)] id: i64)),
            "rules and `clean` check what the app writes, and `id` is an `identity` column, \
             which the database fills, so the app never writes it"
        );
        assert_eq!(
            refused(quote!(#[col(db_set, sql = "integer", default = "5", min = 1)] a: i32)),
            "rules and `clean` check what the app writes, and `a` is set by the database \
             (`db_set`), so the app never writes it"
        );
        assert_eq!(
            refused(quote!(#[col(deprecated, clean = "f")] a: Option<i32>)),
            "rules and `clean` check what the app writes, and `a` is `deprecated`, so the app \
             neither writes nor reads it"
        );
        assert_eq!(
            refused(quote!(#[col(deprecated, min = 1)] a: Option<i32>)),
            "rules and `clean` check what the app writes, and `a` is `deprecated`, so the app \
             neither writes nor reads it"
        );
    }

    // covers: R-0176, R-0292, R-0302
    #[test]
    fn choices_where_the_column_compares_otherwise_are_refused() {
        // S9-2: trailing spaces on bpchar, in each spelling, and case on
        // citext, in any schema, with or without db_check.
        for sql in [
            "char(3)",
            "character(3)",
            "char",
            "bpchar",
            "bpchar(3)",
            "pg_catalog.bpchar",
            "\"bpchar\"",
            "nchar(3)",
            "national character(3)",
            "char(3) collate \"C\"",
        ] {
            for db_check in [quote!(), quote!(, db_check)] {
                let message =
                    refused(quote!(#[col(sql = #sql, choices = "a,b" #db_check)] a: String));
                assert_eq!(
                    message,
                    format!(
                        "`choices` on `a`: the `sql` is `{sql}`: a `char(n)` (`bpchar`) column \
                         pads text with spaces and ignores trailing spaces in its length and \
                         comparisons, and the rule counts and matches them, so the app would \
                         refuse rows it wrote itself once they're read back padded. Use `text` \
                         or `varchar(n)`, or do the rule in a `clean` function and a `check` of \
                         your own"
                    ),
                    "{sql}"
                );
            }
        }
        for sql in ["citext", "public.citext", "\"citext\"", "ext.\"citext\""] {
            assert_eq!(
                refused(quote!(#[col(sql = #sql, choices = "admin,user")] a: String)),
                format!(
                    "`choices` on `a`: the `sql` is `{sql}`: a `citext` column ignores case when \
                     it compares text, and the rule doesn't, so a value the database takes, such \
                     as one in capitals, is one the app refuses. Use `text` or `varchar(n)`, or \
                     do the rule in a `clean` function and a `check` of your own"
                ),
                "{sql}"
            );
        }
        // Text and varchar compare as the app does, with db_check too.
        for sql in [
            "text",
            "varchar",
            "varchar(3)",
            "character varying(3)",
            "pg_catalog.varchar(3)",
        ] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(sql = #sql, choices = "a,b", db_check)]
                        a: String,
                    }
                ))
                .is_empty(),
                "{sql}"
            );
        }
    }

    // covers: R-0302
    #[test]
    fn db_check_where_postgres_cant_take_the_check_is_refused() {
        // S9-3: choices only on text and varchar.
        for sql in ["json", "ltree", "hstore", "text collate \"C\"", "my_domain"] {
            assert_eq!(
                refused(quote!(#[col(sql = #sql, choices = "a,b", db_check)] a: String)),
                format!(
                    "`db_check` writes `choices` as a CHECK only on a `text` or `varchar` \
                     column, and `a`'s `sql` is `{sql}`, which Postgres may compare otherwise \
                     or not at all: drop `db_check`, or use `check` for a CHECK of your own"
                ),
                "{sql}"
            );
            // Without db_check, the rule is the app's alone.
            assert!(
                errors(quote!(
                    struct S {
                        #[col(sql = #sql, choices = "a,b")]
                        a: String,
                    }
                ))
                .is_empty(),
                "{sql}"
            );
        }
        // min and max only on integer, numeric and float columns.
        assert_eq!(
            refused(quote!(#[col(sql = "uuid", min = 1, db_check)] a: u128)),
            "`db_check` writes `min` and `max` as a CHECK only on an integer, `numeric`, `real` \
             or `double precision` column, and `a`'s `sql` is `uuid`: drop `db_check`, or use \
             `check` for a CHECK of your own"
        );
        for (sql, ty) in [
            ("smallint", quote!(i16)),
            ("int8", quote!(i64)),
            ("pg_catalog.int4", quote!(i32)),
            ("numeric", quote!(u128)),
            ("numeric(39)", quote!(u128)),
            ("real", quote!(f32)),
            ("float8", quote!(f64)),
            ("double precision", quote!(f64)),
        ] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(sql = #sql, min = 1, max = 2, db_check)]
                        a: #ty,
                    }
                ))
                .is_empty(),
                "{sql}"
            );
        }
        // u128 on uuid without db_check: the app's rule alone.
        assert!(
            errors(quote!(
                struct S {
                    #[col(sql = "uuid", min = 1)]
                    a: u128,
                }
            ))
            .is_empty()
        );
    }

    // covers: R-0292, R-0302
    #[test]
    fn a_literal_default_the_rules_refuse_is_refused() {
        // S9-4: the default is what a row that leaves the field to the
        // database holds.
        let message = |default: &str, rule: &str| {
            format!(
                "`default = \"{default}\"` breaks `a`'s own `{rule}`: a row that leaves `a` to \
                 the database would hold a value its rules refuse. Change the default or the rule"
            )
        };
        assert_eq!(
            refused(quote!(#[col(default = "0", min = 1)] a: Option<i32>)),
            message("0", "min = 1")
        );
        assert_eq!(
            refused(quote!(#[col(default = "-0.5", min = -0.25, db_check)] a: f64)),
            message("-0.5", "min = -0.25")
        );
        assert_eq!(
            refused(quote!(#[col(default = "101", min = 1, max = 100)] a: i32)),
            message("101", "max = 100")
        );
        assert_eq!(
            refused(quote!(#[col(default = "'x'", choices = "ab,cd")] a: Option<String>)),
            message("'x'", "choices")
        );
        // S9-10: a quoted number on a number field is the number, on any
        // number column; `NaN` breaks any bound, `Infinity` a `max` and
        // `-Infinity` a `min`, in every spelling the floats read.
        assert_eq!(
            refused(quote!(#[col(default = "'0'", min = 1, db_check)] a: Option<i32>)),
            message("'0'", "min = 1")
        );
        assert_eq!(
            refused(quote!(#[col(sql = "integer", default = "' -3 '", min = 1)] a: Option<i32>)),
            message("' -3 '", "min = 1")
        );
        for (default, rule) in [
            ("'NaN'", "min = 0"),
            ("'nan'", "min = 0"),
            ("'-Infinity'", "min = 0"),
            ("'-inf'", "min = 0"),
        ] {
            assert_eq!(
                refused(quote!(#[col(default = #default, min = 0, db_check)] a: Option<f64>)),
                message(default, rule),
                "{default}"
            );
        }
        for default in ["'Infinity'", "'+inf'", "'INF'", "'NaN'"] {
            assert_eq!(
                refused(quote!(#[col(default = #default, max = 10)] a: Option<f64>)),
                message(default, "max = 10"),
                "{default}"
            );
        }
        // A bare number or boolean on a text field is the text Postgres
        // stores it as (Postgres 17.11 and 18.6).
        assert_eq!(
            refused(quote!(#[col(default = "5", choices = "5.0,6")] a: Option<String>)),
            message("5", "choices")
        );
        assert_eq!(
            refused(quote!(#[col(default = "true", choices = "yes,no")] a: Option<String>)),
            message("true", "choices")
        );
        // What the macro can't read as a number beside a bound is refused.
        for default in ["'0x10'", "'1_000'", "'five'", "true"] {
            assert_eq!(
                refused(quote!(#[col(default = #default, min = 1)] a: Option<i64>)),
                format!(
                    "`default = \"{default}\"` beside `a`'s `min` or `max`: {}, so morm can't \
                     check it against the rule. Write the default as a plain number, or drop the \
                     default or the rule",
                    if default == "true" {
                        "a boolean isn't a number"
                    } else {
                        "morm reads quoted text on a number field only as a plain number, `NaN` \
                         or `Infinity`, the forms every number type reads alike"
                    }
                ),
                "{default}"
            );
        }
        // A default the rules take, or one the macro can't read, compiles.
        for (default, rules) in [
            ("1", quote!(min = 1, max = 100)),
            ("100", quote!(min = 1, max = 100)),
            ("0.5", quote!(min = 0.25)),
            ("1 + 1", quote!(min = 5)),
            ("'5'", quote!(min = 1, max = 100)),
            ("'Infinity'", quote!(min = 1)),
            ("'-Infinity'", quote!(max = 1)),
            ("now()", quote!(min = 1)),
        ] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(default = #default, #rules)]
                        a: Option<f64>,
                    }
                ))
                .is_empty(),
                "{default}"
            );
        }
        assert!(
            errors(quote!(
                struct S {
                    #[col(default = "'cd'", choices = "ab,cd")]
                    a: Option<String>,
                }
            ))
            .is_empty()
        );
        for (default, choices) in [
            ("5", "5,6"),
            ("5.0", "5.0"),
            ("1e3", "1000"),
            ("false", "false"),
        ] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(default = #default, choices = #choices)]
                        a: Option<String>,
                    }
                ))
                .is_empty(),
                "{default}"
            );
        }
    }

    // covers: R-0292, R-0302
    #[test]
    fn a_cast_default_is_read_as_its_literal() {
        // S9-12 (a): a literal cast to the column's own type, in any of the
        // three forms and any spelling of the type, is checked as the
        // literal inside.
        let breaks = |default: &str, rule: &str| {
            format!(
                "`default = \"{default}\"` breaks `a`'s own `{rule}`: a row that leaves `a` to \
                 the database would hold a value its rules refuse. Change the default or the rule"
            )
        };
        for default in [
            "'0'::integer",
            "'0' :: int4",
            "0::pg_catalog.int4",
            "CAST('0' AS int)",
            "cast ( '0' as \"int4\" )",
            "integer '0'",
            "int4 '0'",
        ] {
            assert_eq!(
                refused(
                    quote!(#[col(sql = "integer", default = #default, min = 1)] a: Option<i32>)
                ),
                breaks(default, "min = 1"),
                "{default}"
            );
        }
        // S9-18 (a): comments are space and parentheses around the whole
        // default are peeled, so a wrapped or commented cast, or literal,
        // is checked too.
        for default in [
            "('5'::integer)",
            "(CAST('5' AS integer))",
            "CAST('5' AS integer) -- five",
            "CAST('5' AS integer) /* five */",
            "/* five */ CAST('5' AS integer)",
            "integer '5' -- five",
            "/* a /* nested */ one */ '5'::integer",
            "((('5'::integer)))",
            "(5)",
            "5 -- five",
            "( /* five */ 5 )",
            "CAST /* c */ ('5' AS integer)",
            "'5' /* c */ :: -- c\n integer",
            // S9-20: a `--` comment ends at a carriage return too.
            "5 -- c\r",
        ] {
            assert_eq!(
                refused(
                    quote!(#[col(sql = "integer", default = #default, min = 10)] a: Option<i32>)
                ),
                breaks(default, "min = 10"),
                "{default}"
            );
        }
        // A `len` is a const assertion, picked by the field's type.
        let out = own(quote!(
            struct S {
                #[col(sql = "text[]", default = "'{}'::text[]", len = "1..")]
                a: Option<Vec<String>>,
            }
        ));
        assert!(
            out.contains(&breaks("'{}'::text[]", "len").replace('"', "\\\"")),
            "{out}"
        );
        assert_eq!(
            refused(
                quote!(#[col(sql = "varchar(5)", default = "'x'::character varying(5)",
                choices = "a,b")] a: Option<String>)
            ),
            breaks("'x'::character varying(5)", "choices"),
        );
        // A cast to another type, a chain of casts, or a cast of something
        // other than one literal is refused beside a rule.
        assert_eq!(
            refused(
                quote!(#[col(sql = "text", default = "'5'::numeric", choices = "5")]
                a: Option<String>)
            ),
            "`default = \"'5'::numeric\"` beside `a`'s rules casts the literal to `numeric`, \
             which isn't the column's own type, `text`: Postgres reads it as `numeric` before \
             storing it, so morm can't check it against the rules. Write the default as a plain \
             literal, or cast it to the column's own type"
        );
        for default in [
            "'0'::text::integer",
            "(1)::integer",
            "now()::integer",
            "CAST(1 + 1 AS integer)",
            "'1'::no such type",
        ] {
            assert_eq!(
                refused(
                    quote!(#[col(sql = "integer", default = #default, min = 1)] a: Option<i32>)
                ),
                format!(
                    "`default = \"{default}\"` beside `a`'s rules is a cast morm can't check: it \
                     checks a cast default only as one literal cast once to the column's own \
                     type, as `'{{}}'::text[]`, `CAST('0' AS integer)` or `integer '0'`. Write \
                     the default as a plain literal or such a cast, or drop the default or the \
                     rules"
                ),
                "{default}"
            );
        }
        // A cast to `numeric(p, s)` rounds a finer number: refused beside a
        // bound, as it can't be checked as written.
        assert_eq!(
            refused(
                quote!(#[col(sql = "numeric(5,1)", default = "'0.25'::numeric(5,1)", max = 1)]
                a: Option<f64>)
            ),
            "`default = \"'0.25'::numeric(5,1)\"` beside `a`'s `min` or `max` casts `'0.25'` to \
             `numeric(5,1)`, which keeps fewer digits, so Postgres rounds it and morm can't \
             check it as written. Write the number as the column keeps it"
        );
        // What the rules take compiles: a cast `varchar(n)` cuts the text
        // as Postgres does; a cast with no rule beside it, and a string of
        // another form, aren't read.
        for (sql, default, rules) in [
            ("text[]", "'{a}'::text[]", quote!(len = "1..")),
            ("_text", "'{a}'::_text", quote!(len = "1..")),
            (
                "varchar(3)",
                "'abcd'::varchar(3)",
                quote!(len = "..=3", choices = "abc"),
            ),
            ("text collate \"C\"", "'a'::text", quote!(choices = "a")),
            ("text", "E'a'", quote!(choices = "b")),
            // S9-16: `_text` is `text[]`.
            ("text[]", "'{a}'::_text", quote!(len = "1..")),
            ("text[]", "'{a}'::pg_catalog._text", quote!(len = "1..")),
            // S9-15: a default that only contains a cast isn't one, and
            // stays unchecked.
            ("text", "'a'::text || 'b'", quote!(len = "..=1")),
            ("text", "upper('a'::text)", quote!(choices = "b")),
        ] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(sql = #sql, default = #default, #rules)]
                        a: Option<String>,
                    }
                ))
                .is_empty(),
                "{default}"
            );
        }
        for (default, rules) in [
            ("'5'::integer", quote!(min = 1)),
            ("CAST('5' AS integer)", quote!(min = 1)),
            ("'0'::text::integer", quote!()),
            ("nextval('p1_seq'::regclass)", quote!(min = 1)),
            ("coalesce('0'::integer, 0)", quote!(min = 1)),
            ("1 - '5'::integer", quote!(min = 1)),
            // S9-17: `OPERATOR(..)` is an operator.
            ("'1'::int4 OPERATOR(pg_catalog.+) 2", quote!(min = 10)),
            (
                "'1'::int4 operator ( pg_catalog.- ) abs(2)",
                quote!(min = 10),
            ),
            // Parentheses that don't enclose the whole default stay.
            ("('5'::integer) + 0", quote!(min = 10)),
            ("(5) + (0)", quote!(min = 10)),
            // A comment's text isn't read.
            ("'50'::integer -- '5'::integer", quote!(min = 10)),
            ("(/* (5) */ 50)", quote!(min = 10)),
            // S9-20: what follows a carriage return isn't in the comment, so
            // these are expressions and stay unchecked.
            ("5 -- c\r+ 100", quote!(min = 10)),
            ("50 -- c\r- 45", quote!(min = 10)),
        ] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(sql = "integer", default = #default, #rules)]
                        a: Option<i32>,
                    }
                ))
                .is_empty(),
                "{default}"
            );
        }
        // With no `sql`, whether the cast names the field type's own column
        // is a const assertion, against the type's column as `Probe` names
        // it.
        let out = own(quote!(
            struct S {
                #[col(default = "'{}'::pg_catalog.text array", len = "..=3")]
                a: Option<Vec<String>>,
            }
        ));
        assert!(
            out.contains("same_text (") && out.contains("\"text[]\""),
            "{out}"
        );
    }

    #[test]
    fn casts_and_types_read_as_postgres_reads_them() {
        let cast = |inner: &str, ty: &str| Cast::Of {
            inner: inner.to_owned(),
            ty: ty.to_owned(),
        };
        for (sql, want) in [
            ("'{}'::text[]", cast("'{}'", "text[]")),
            ("'a::b'::text", cast("'a::b'", "text")),
            ("$$x$$::text", cast("$$x$$", "text")),
            (
                "CAST('a as b' AS varchar(3))",
                cast("'a as b'", "varchar(3)"),
            ),
            ("double precision '1.5'", cast("'1.5'", "double precision")),
            ("varchar(3) 'abc'", cast("'abc'", "varchar(3)")),
            ("'a'::text /* :: */", cast("'a'", "text /* :: */")),
            ("'a'::text::int", Cast::Unread),
            ("CAST('a' AS text", Cast::Unread),
            // S9-15: a cast that is the whole expression, of anything.
            ("now()::date", cast("now()", "date")),
            ("(1 + 2)::int", cast("(1 + 2)", "int")),
            ("ARRAY['a']::text[]", cast("ARRAY['a']", "text[]")),
            ("E'a'::text", cast("E'a'", "text")),
            ("-5::integer", cast("-5", "integer")),
            ("integer '0'::text", Cast::Unread),
            ("CAST('0' AS text)::integer", Cast::Unread),
            // ... and a default that only contains one.
            ("nextval('s'::regclass)", Cast::None),
            ("coalesce('1'::int, 0)", Cast::None),
            ("'a'::text || 'b'", Cast::None),
            ("'a'::text || 'b'::text", Cast::None),
            ("'1'::int4 OPERATOR(pg_catalog.+) 2", Cast::None),
            ("'1'::int4 OPERATOR (pg_catalog.-) abs(2)", Cast::None),
            ("1 + '2'::integer", Cast::None),
            ("- '5'::integer", Cast::None),
            ("CAST('a' AS text) || 'b'", Cast::None),
            ("CAST('a' AS text) || upper('b')", Cast::None),
            ("text 'a' || 'b'", Cast::None),
            ("'a'", Cast::None),
            ("E'a'", Cast::None),
            ("x'1F'", Cast::None),
            ("now()", Cast::None),
            ("'a' || 'b'", Cast::None),
            ("E'a\\'::b'", Cast::None),
        ] {
            assert_eq!(split_cast(sql), want, "{sql}");
        }
        // One type, every spelling.
        for group in [
            &[
                "integer",
                "int",
                "int4",
                "pg_catalog.int4",
                "\"int4\"",
                "INTEGER",
            ][..],
            &[
                "varchar(3)",
                "character varying(3)",
                "char varying (3)",
                "pg_catalog.varchar('3')",
            ],
            &["numeric(5)", "numeric(5,0)", "decimal(5, 0)", "dec(5)"],
            &["double precision", "float8", "float", "float(53)"],
            &["real", "float4", "float(24)"],
            &["char", "character(1)", "bpchar(1)", "nchar"],
            &[
                "text[]",
                "text array",
                "text[3]",
                "text[][]",
                "text[] collate \"C\" ",
            ],
            &[
                "timestamp with time zone",
                "timestamptz",
                "pg_catalog.timestamptz",
            ],
            &["boolean", "bool"],
            &["citext", "public.citext", "ext.citext"],
            // S9-16: Postgres's own name for a list of a built-in type.
            &["text[]", "_text", "pg_catalog._text", "\"_text\"", "_TEXT"],
            &["int4[]", "integer[]", "_int4"],
            &["varchar(3)[]", "_varchar(3)", "_varchar(3) collate \"C\""],
            &["numeric(5,0)[]", "_numeric(5)"],
            &["\"char\"[]", "_char"],
            &["bpchar[]", "_bpchar"],
            &[
                "timestamptz[]",
                "_timestamptz",
                "timestamp with time zone[]",
            ],
            &["citext[]", "_citext", "ext._citext"],
            // S13-15: any built-in's, from morm-core's one list.
            &["tstzrange[]", "_tstzrange", "pg_catalog._tstzrange"],
            &["cid[]", "_cid", "\"_cid\""],
            &["xid8[]", "_xid8"],
            &["tsvector[]", "_tsvector"],
            &["point[]", "_point"],
            &["pg_class[]", "_pg_class", "pg_catalog.pg_class[]"],
            &["record[]", "_record"],
        ] {
            for sql in group {
                assert_eq!(canonical(sql), canonical(group[0]), "{sql}");
                assert!(canonical(sql).is_some(), "{sql}");
            }
        }
        for (a, b) in [
            ("varchar(3)", "varchar(4)"),
            ("varchar(3)", "varchar"),
            ("text", "text[]"),
            ("char", "\"char\""),
            ("bpchar", "char"),
            ("integer", "\"integer\""),
            ("timestamp", "timestamptz"),
            ("my.domain", "domain"),
            ("_text", "text"),
            ("_char", "char[]"),
            ("_int", "int4[]"),
            ("my._text", "text[]"),
            ("\"_Text\"", "text[]"),
            ("my._cid", "cid[]"),
            ("_my_type", "my_type[]"),
            ("_tstzrange", "tstzrange"),
        ] {
            assert_ne!(canonical(a), canonical(b), "{a} vs {b}");
        }
        for (sql, rendered) in [
            ("integer", "int4"),
            ("text array", "text[]"),
            ("numeric(20)", "numeric(20,0)"),
            ("double precision", "float8"),
            ("timestamp with time zone", "timestamptz"),
        ] {
            assert_eq!(canonical(sql).unwrap().render(), rendered, "{sql}");
        }
        // S9-13: `varchar(n)`'s length with a collation after it.
        for sql in [
            "varchar(3)",
            "varchar(3) COLLATE \"C\"",
            "character varying(3) collate pg_catalog.\"default\"",
        ] {
            assert_eq!(varchar_length(sql), Some(3), "{sql}");
        }
        for sql in ["varchar", "text", "varchar(3)[]", "varchar(3) collate"] {
            assert_eq!(varchar_length(sql), None, "{sql}");
        }
    }

    // covers: R-0176, R-0292, R-0302
    #[test]
    fn choices_on_a_type_that_rewrites_text_are_refused() {
        // The open question of review 2, (a): jsonb, the one-byte "char"
        // and name store text otherwise than the app sends it, with or
        // without db_check; a list of them is a list.
        for (sql, why) in [
            (
                "jsonb",
                "`jsonb` stores the text as JSON it rewrites (spacing, key order, repeated keys)",
            ),
            (
                "pg_catalog.jsonb",
                "`jsonb` stores the text as JSON it rewrites (spacing, key order, repeated keys)",
            ),
            (
                "\"char\"",
                "the one-byte `\"char\"` keeps only the text's first byte",
            ),
            (
                "pg_catalog.char",
                "the one-byte `\"char\"` keeps only the text's first byte",
            ),
            ("name", "`name` cuts the text to 63 bytes"),
            ("\"name\" collate \"C\"", "`name` cuts the text to 63 bytes"),
        ] {
            for db_check in [quote!(), quote!(, db_check)] {
                assert_eq!(
                    refused(quote!(#[col(sql = #sql, choices = "a,b" #db_check)] a: String)),
                    format!(
                        "`choices` on `a`: the `sql` is `{sql}`: {why}, so the rule would check \
                         text other than what the column holds. Use `text` or `varchar(n)`, or do \
                         the rule in a `clean` function and a `check` of your own"
                    ),
                    "{sql}"
                );
            }
        }
        for sql in ["json", "my_domain", "text collate \"C\""] {
            assert!(
                errors(quote!(
                    struct S {
                        #[col(sql = #sql, choices = "a,b")]
                        a: String,
                    }
                ))
                .is_empty(),
                "{sql}"
            );
        }
        for sql in ["jsonb[]", "name[]", "\"char\"[]", "jsonb array"] {
            assert_eq!(rewrites_text(sql), None, "{sql}");
        }
    }

    #[test]
    fn defaults_read_as_postgres_stores_them() {
        // Each as Postgres 17.11 and 18.6 store a bare number in a text
        // column.
        for (written, stored) in [
            ("5", "5"),
            ("5.0", "5.0"),
            ("1e3", "1000"),
            ("1.50e1", "15.0"),
            ("-0", "0"),
            ("-0.0", "0.0"),
            (".5", "0.5"),
            ("5.", "5"),
            ("1e-3", "0.001"),
            ("99999999999999999999", "99999999999999999999"),
            ("+5", "5"),
            ("007", "7"),
            ("1.0e-1", "0.10"),
            ("-12.50", "-12.50"),
        ] {
            assert_eq!(
                number_as_text(written).as_deref(),
                Some(stored),
                "{written}"
            );
        }
        // Lists, as array_in counts them.
        for (list, n) in [
            ("{}", Ok(0)),
            (" { } ", Ok(0)),
            ("{a,b}", Ok(2)),
            ("{\"a,b\",NULL, c }", Ok(3)),
            ("{\"\"}", Ok(1)),
            ("{a\\,b}", Ok(1)),
            ("{\"a\\\"b\"}", Ok(1)),
        ] {
            assert_eq!(array_count(list), n, "{list}");
        }
        for list in [
            "{a,,b}",
            "{{a},{b}}",
            "[1:2]={a,b}",
            "{a",
            "a,b",
            "{\"a}",
            "{a,}",
        ] {
            assert_eq!(array_count(list), Err(UNCOUNTED_LIST), "{list}");
        }
        // bytea, as byteain reads it.
        for (bytes, n) in [
            ("\\x010203", Ok(3)),
            ("\\x01 02", Ok(2)),
            ("\\x", Ok(0)),
            ("abc\\000\\\\", Ok(5)),
            ("é", Ok(2)),
            ("", Ok(0)),
        ] {
            assert_eq!(bytea_count(bytes), n, "{bytes}");
        }
        for bytes in ["\\x0", "\\x0g", "a\\q", "\\400", "\\X01"] {
            assert_eq!(bytea_count(bytes), Err(UNCOUNTED_BYTES), "{bytes}");
        }
        // Lists the macro knows the element separator of.
        for sql in [
            "text[]",
            "int4[]",
            "varchar(3)[]",
            "double precision[]",
            "public.citext[]",
            "pg_catalog.int4[]",
            "char(2) array",
            "\"char\"[]",
        ] {
            assert!(counts_list(Some(sql)), "{sql}");
        }
        assert!(counts_list(None));
        for sql in ["box[]", "ltree[]", "my_type[]", "ext.thing[]", "text"] {
            assert!(!counts_list(Some(sql)), "{sql}");
        }
    }

    #[test]
    fn len_ranges_read_as_rust_ranges() {
        assert_eq!(parse_len("3..=65"), Some((3, Some(65), true)));
        assert_eq!(parse_len(" 3 ..= 65 "), Some((3, Some(65), true)));
        assert_eq!(parse_len("3..65"), Some((3, Some(64), true)));
        assert_eq!(parse_len("3.."), Some((3, None, true)));
        assert_eq!(parse_len("..=65"), Some((0, Some(65), true)));
        assert_eq!(parse_len("..65"), Some((0, Some(64), true)));
        assert_eq!(parse_len("..0"), Some((0, None, false)));
        assert_eq!(parse_len("3..="), None);
        assert_eq!(parse_len("-1..3"), None);
        assert_eq!(parse_len("3"), None);
    }

    #[test]
    fn bounds_compare_as_numbers() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let n = |s: &str| number(s).unwrap();
        for (a, b, want) in [
            ("1", "2", Less),
            ("10", "9", Greater),
            ("0.5", "0.45", Greater),
            ("-0.5", "-0.45", Less),
            ("-1", "0", Less),
            ("0", "-0", Equal),
            ("1e3", "1000", Equal),
            ("2.50", "2.5", Equal),
        ] {
            assert_eq!(compare(&n(a), &n(b)), want, "{a} vs {b}");
        }
    }
}
