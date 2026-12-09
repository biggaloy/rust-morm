//! Step 04, `#[model]`'s core: table and column names, the struct and field
//! options this step assigns, `F`, the SQL constants, `Default`, `new`,
//! `Debug`, `Serialize`, `Model`, `HasPk` and the schema metadata.
//!
//! [`parse`] reads the options into a [`ModelDef`], refusing what can't work
//! at compile time; [`expand`] writes the items. Later model steps read the
//! same [`ModelDef`] through [`parse`] rather than re-reading these keys.

use proc_macro2::{Group, Span, TokenStream, TokenTree};
use quote::{ToTokens, format_ident, quote};
use syn::spanned::Spanned;
use syn::{Expr, ExprLit, Ident, Lit, LitStr, Meta, Type};

use crate::expand::Feature;
use crate::ir::{FieldIr, Kind, StructIr, key};

/// The feature's entry in [`crate::expand::FEATURES`].
pub(crate) const FEATURE: Feature = Feature {
    name: "model core",
    kinds: &[Kind::Model],
    args: &["table", "keep_case", "ordering", "was", "no_default"],
    col: &[
        "sql",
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
    ],
    expand,
};

/// Postgres's limit on a name, in bytes: a longer one is silently cut.
const MAX_NAME_BYTES: usize = morm_core::names::MAX_NAME_BYTES;

/// Primary keys are a value or a tuple of up to 12 (`PkValue`).
const MAX_PK_COLUMNS: usize = 12;

/// One model, its options read.
pub(crate) struct ModelDef {
    /// The table's name, unquoted.
    pub(crate) table: String,
    /// The table's previous name.
    pub(crate) was: Option<String>,
    /// The default sort: each column, and whether it's descending.
    pub(crate) ordering: Vec<(String, bool)>,
    /// Whether `Default` is left out.
    pub(crate) no_default: bool,
    /// The columns, one per field, in field order.
    pub(crate) cols: Vec<ColDef>,
}

/// One field's column, its options read.
pub(crate) struct ColDef {
    /// The field's name.
    pub(crate) field: Ident,
    /// The field's type.
    pub(crate) ty: Type,
    /// Whether the type is `Option<T>`.
    pub(crate) option: bool,
    /// The column's name, unquoted.
    pub(crate) name: String,
    /// An explicit SQL type.
    pub(crate) sql: Option<String>,
    /// The SQL default, as written.
    pub(crate) default: Option<String>,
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
    /// The column's previous name.
    pub(crate) was: Option<String>,
}

/// A SQL default the macro reads into `Default` and `new` (R-0367).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal {
    /// An integer, such as `0` or `-5`.
    Int(String),
    /// A number with a point or an exponent, such as `1.5`.
    Float(String),
    Bool(bool),
    /// A quoted string, its quotes undone.
    Str(String),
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
        !self.option
            && self.literal.is_none()
            && !self.db_set
            && !self.identity
            && self.generated.is_none()
            && self.expr.is_none()
            && !self.deprecated
    }

    /// Whether the column may hold `NULL`.
    pub(crate) fn nullable(&self) -> bool {
        self.option && !self.not_null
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
fn check_name(name: &str, keep_case: bool, what: &str, span: Span) -> syn::Result<()> {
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

/// The `Meta` for `key` among `metas`, refusing it twice.
fn take<'a>(metas: &'a [Meta], k: &str) -> syn::Result<Option<&'a Meta>> {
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
fn flag(metas: &[Meta], k: &str) -> syn::Result<bool> {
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
fn string(metas: &[Meta], k: &str) -> syn::Result<Option<LitStr>> {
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
fn text(metas: &[Meta], k: &str) -> syn::Result<Option<(String, Span)>> {
    match string(metas, k)? {
        None => Ok(None),
        Some(s) if s.value().trim().is_empty() => {
            Err(syn::Error::new(s.span(), format!("`{k}` can't be empty")))
        }
        Some(s) => Ok(Some((s.value(), s.span()))),
    }
}

/// Whether `ty` is `Option<T>`.
fn is_option(ty: &Type) -> bool {
    last_segment(ty).is_some_and(|s| {
        s.ident == "Option" && matches!(s.arguments, syn::PathArguments::AngleBracketed(_))
    })
}

/// Whether `ty` is `f32` or `f64`, so an integer default is written as a float.
fn is_float(ty: &Type) -> bool {
    last_segment(ty)
        .is_some_and(|s| s.arguments.is_none() && (s.ident == "f32" || s.ident == "f64"))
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
            if c == '\'' {
                if chars.next() != Some('\'') {
                    return None;
                }
            }
            out.push(c);
        }
        return Some(Literal::Str(out));
    }
    let (sign, digits) = match s.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", s.strip_prefix('+').unwrap_or(s)),
    };
    let (mantissa, exponent) = match digits.find(['e', 'E']) {
        Some(at) => (&digits[..at], Some(&digits[at + 1..])),
        None => (digits, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (mantissa, None),
    };
    let all_digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || !fraction.is_none_or(all_digits) {
        return None;
    }
    if whole.is_empty() && fraction.is_none_or(str::is_empty) {
        return None;
    }
    let exponent = match exponent {
        None => None,
        Some(e) => {
            let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
            if unsigned.is_empty() || !all_digits(unsigned) {
                return None;
            }
            Some(e)
        }
    };
    if fraction.is_none() && exponent.is_none() {
        return Some(Literal::Int(format!("{sign}{whole}")));
    }
    // As a Rust float literal: digits on both sides of the point.
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = match fraction {
        Some(f) if !f.is_empty() => f,
        _ => "0",
    };
    let exponent = exponent.map(|e| format!("e{e}")).unwrap_or_default();
    Some(Literal::Float(format!(
        "{sign}{whole}.{fraction}{exponent}"
    )))
}

/// The field's doc comment, joined, or `None`.
fn doc_comment(field: &FieldIr) -> Option<String> {
    let mut lines = Vec::new();
    for attr in &field.attrs {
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
struct Errors(Option<syn::Error>);

impl Errors {
    fn push(&mut self, e: syn::Error) {
        match &mut self.0 {
            Some(all) => all.combine(e),
            None => self.0 = Some(e),
        }
    }

    fn check<T>(&mut self, r: syn::Result<T>) -> Option<T> {
        r.map_err(|e| self.push(e)).ok()
    }

    fn finish(self) -> syn::Result<()> {
        self.0.map_or(Ok(()), Err)
    }
}

/// Reads one field's `#[col]` options.
fn parse_col(field: &FieldIr, no_default: bool, errors: &mut Errors) -> Option<ColDef> {
    let metas = &field.col;
    let span = field.ident.span();
    let mut e = Errors::default();
    let keep_case = e.check(flag(metas, "keep_case")).unwrap_or(false);
    let name_opt = e.check(text(metas, "name")).flatten();
    let field_name = field.ident.to_string();
    let field_name = field_name
        .strip_prefix("r#")
        .unwrap_or(&field_name)
        .to_owned();
    let (name, name_span) = name_opt.unwrap_or((field_name.clone(), span));
    e.check(check_name(&name, keep_case, "column", name_span));
    let sql = e.check(text(metas, "sql")).flatten().map(|(s, _)| s);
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
    let was = e.check(text(metas, "was")).flatten();
    if let Some((old, old_span)) = &was {
        // An old name may have uppercase letters: it's what the table has.
        e.check(check_name(old, true, "column", *old_span));
    }
    let option = is_option(&field.ty);
    let where_ = |k: &str| {
        metas
            .iter()
            .find(|m| key(m).is_some_and(|i| i == k))
            .map_or(span, Spanned::span)
    };
    let mut refuse = |k: &str, message: String| e.push(syn::Error::new(where_(k), message));
    if not_null && !option {
        refuse(
            "not_null",
            format!(
                "`not_null` is for an `Option<T>` field that's NOT NULL in the database; \
                 `{field_name}` isn't an `Option`, so its column is NOT NULL already"
            ),
        );
    }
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
    let literal = default
        .as_ref()
        .and_then(|(d, s)| literal(d).map(|l| (l, *s)));
    // R-0367, R-0775: a non-Option field is always sent, so a default
    // `Default` and `new` can't reproduce must be refused.
    if let Some((d, d_span)) = &default
        && literal.is_none()
        && !option
        && !db_set
        && !no_default
    {
        e.push(syn::Error::new(
            *d_span,
            format!(
                "`default = \"{d}\"` on `{field_name}` isn't a literal (a number, `true`, \
                 `false` or a quoted string), so the generated `Default` and `new` can't \
                 agree with it, and a non-`Option` field is always sent. Mark the field \
                 `db_set` if Postgres always sets it, write it as `Option<T>` with \
                 `not_null`, or add `no_default` to the model, so `new` takes it"
            ),
        ));
    }
    let comment = help.or_else(|| doc_comment(field));
    let failed = e.0.is_some();
    if let Err(err) = e.finish() {
        errors.push(err);
    }
    (!failed).then(|| ColDef {
        field: field.ident.clone(),
        ty: field.ty.clone(),
        option,
        name,
        sql,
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
        was: was.map(|(w, _)| w),
    })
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
    let mut cols = Vec::with_capacity(ir.fields.len());
    for field in &ir.fields {
        if let Some(col) = parse_col(field, no_default, &mut errors) {
            cols.push(col);
        }
    }
    for (i, col) in cols.iter().enumerate() {
        if col.stored()
            && cols[..i]
                .iter()
                .any(|other| other.stored() && other.name == col.name)
        {
            errors.push(syn::Error::new(
                col.field.span(),
                format!("two fields use column `{}`", col.name),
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
        was: was.map(|(w, _)| w),
        ordering,
        no_default,
        cols,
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
struct Sql(Vec<Part>);

impl Sql {
    fn text(&mut self, s: &str) -> &mut Self {
        match self.0.last_mut() {
            Some(Part::Text(t)) => t.push_str(s),
            _ => self.0.push(Part::Text(s.to_owned())),
        }
        self
    }

    fn constant(&mut self, t: TokenStream) -> &mut Self {
        self.0.push(Part::Const(t));
        self
    }

    fn append(&mut self, other: &Sql) -> &mut Self {
        for part in &other.0 {
            match part {
                Part::Text(t) => self.text(t),
                Part::Const(c) => self.constant(c.clone()),
            };
        }
        self
    }

    /// A `&'static str` expression.
    fn tokens(&self) -> TokenStream {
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

fn sql_type(ty: &Type) -> TokenStream {
    quote!(<#ty as ::morm::SqlType>)
}

/// A parameter bound through `col`'s field: `($n::cast)`.
fn param(sql: &mut Sql, n: usize, col: &ColDef) {
    let t = sql_type(&col.ty);
    sql.text(&format!("(${n}::"))
        .constant(quote!(#t::CAST))
        .text(")");
}

/// One result column with its read cast, as `SELECT` and `RETURNING` list it.
fn result_column(sql: &mut Sql, col: &ColDef) {
    let t = sql_type(&col.ty);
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
    sql.constant(quote!(::morm::__private::cast_sep(#t::READ_AS)))
        .constant(quote!(#t::READ_AS));
    if col.expr.is_some() {
        sql.text(&format!(" AS {}", quote_ident(&col.name)));
    }
}

fn column_list<'a>(sql: &mut Sql, cols: impl Iterator<Item = &'a ColDef>) {
    for (i, col) in cols.enumerate() {
        if i > 0 {
            sql.text(", ");
        }
        result_column(sql, col);
    }
}

/// `"a" = ($1::cast) AND "b" = ($2::cast)` over the primary key.
fn pk_condition(sql: &mut Sql, def: &ModelDef) {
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
    let table = quote_ident(&def.table);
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
    let order_by = if def.ordering.is_empty() {
        String::new()
    } else {
        let items: Vec<String> = def
            .ordering
            .iter()
            .map(|(name, desc)| {
                let dir = if *desc { " DESC" } else { "" };
                format!("{}{dir}", quote_ident(name))
            })
            .collect();
        format!("ORDER BY {}", items.join(", "))
    };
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

/// A literal default as a Rust expression of the field's type, spanned at
/// the `default` so a type that can't take it points there.
fn literal_tokens(col: &ColDef) -> Option<TokenStream> {
    let (lit, span) = col.literal.as_ref()?;
    let tokens = match lit {
        Literal::Int(n) if is_float(&col.ty) => {
            let e: Expr = syn::parse_str(&format!("{n}.0")).expect("a float literal");
            e.into_token_stream()
        }
        Literal::Int(n) | Literal::Float(n) => {
            let e: Expr = syn::parse_str(n).expect("a number literal");
            e.into_token_stream()
        }
        Literal::Bool(b) => quote!(#b),
        Literal::Str(s) => quote!(::core::convert::From::from(#s)),
    };
    Some(respan(tokens, *span))
}

/// `tokens` with every span set to `span`.
fn respan(tokens: TokenStream, span: Span) -> TokenStream {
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

/// The value `Default` and `new` give a field that isn't an argument: `None`
/// for an `Option`, the literal default, or the type's own `Default`. A
/// `db_set` field's value is never sent, so it takes the type's `Default`.
fn default_value(col: &ColDef) -> TokenStream {
    if col.option {
        return quote!(::core::option::Option::None);
    }
    if col.db_set {
        return quote!(::core::default::Default::default());
    }
    literal_tokens(col).unwrap_or_else(|| quote!(::core::default::Default::default()))
}

fn opt_str(s: Option<&String>) -> TokenStream {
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

/// The schema metadata (R-0223), kept only in `morm-mgr`'s build.
fn metadata(ir: &StructIr, def: &ModelDef) -> TokenStream {
    let ident = &ir.ident;
    let rust_name = ident.to_string();
    let table = &def.table;
    let meta = quote!(::morm::__private::meta);
    let columns = def.cols.iter().filter(|c| c.stored()).map(|c| {
        let name = &c.name;
        let field = c.field.to_string();
        let field = field.strip_prefix("r#").unwrap_or(&field).to_owned();
        let ty = &c.ty;
        let sql_type = match &c.sql {
            Some(s) => quote!(#s),
            None => quote!(<#ty as ::morm::SqlType>::CAST),
        };
        let nullable = c.nullable();
        let default = opt_str(c.default.as_ref());
        let identity = c.identity;
        let generated = opt_str(c.generated.as_ref());
        let was = names_slice(c.was.as_ref());
        let comment = opt_str(c.comment.as_ref());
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
        })
    });
    let pk = def.cols.iter().filter(|c| c.pk).map(|c| &c.name);
    let was = names_slice(def.was.as_ref());
    quote!(::morm::__model_meta! {
        impl #ident {
            /// The model's schema metadata: built only into `morm-mgr`.
            #[doc(hidden)]
            pub const __MORM_META: #meta::ModelMeta = #meta::ModelMeta {
                rust_name: #rust_name,
                schema: ::core::option::Option::None,
                table: #table,
                columns: &[#(#columns),*],
                primary_key: &[#(#pk),*],
                indexes: &[],
                constraints: &[],
                was: #was,
                comment: ::core::option::Option::None,
            };
        }
    })
}

/// Appends the core items for `ir`.
fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    let def = parse(ir)?;
    let ident = &ir.ident;
    let vis = &ir.vis;
    let markers_mod = format_ident!("__morm_{}", ident);
    let columns_ty = format_ident!("__{}Columns", ident);
    let read: Vec<&ColDef> = def.cols.iter().filter(|c| c.read()).collect();

    // F: one zero-sized marker per column, so each column is its own type
    // (proof 8), with the capability traits on it.
    let markers = read.iter().map(|c| &c.field);
    let caps = read.iter().map(|c| {
        let m = &c.field;
        let by = c
            .stored()
            .then(|| quote!(impl ::morm::cap::By for #markers_mod::#m {}));
        let set = c.writable().then(|| {
            quote!(
                impl ::morm::cap::Set for #markers_mod::#m {}
                impl ::morm::cap::SetExpr for #markers_mod::#m {}
            )
        });
        quote!(#by #set)
    });
    let column_fields = read.iter().map(|c| {
        let (f, ty) = (&c.field, &c.ty);
        quote!(pub #f: ::morm::Column<#ident, #ty, #markers_mod::#f>)
    });
    let column_values = read.iter().map(|c| {
        let (f, name) = (&c.field, &c.name);
        let t = sql_type(&c.ty);
        let ty = quote!(::morm::__private::tokio_postgres::types::Type);
        // A const's own `&` lives for 'static; one in a call's argument
        // wouldn't, since a Type has a destructor.
        quote!(#f: {
            const CARRIER: &#ty = &#t::CARRIER;
            const LIST_CARRIER: &#ty = &#t::LIST_CARRIER;
            ::morm::Column::new(#name, #t::CAST, #t::CAST_LIST, CARRIER, LIST_CARRIER)
        })
    });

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
    let defaults = def.cols.iter().map(|c| {
        let f = &c.field;
        let v = default_value(c);
        quote!(#f: #v)
    });
    let default_impl = (!def.no_default).then(|| {
        quote!(
            impl ::core::default::Default for #ident {
                fn default() -> Self {
                    #ident { #(#defaults),* }
                }
            }
        )
    });
    let args = def.cols.iter().filter(|c| c.required()).map(|c| {
        let (f, ty) = (&c.field, &c.ty);
        quote!(#f: #ty)
    });
    let new_values = def.cols.iter().map(|c| {
        let f = &c.field;
        if c.required() {
            quote!(#f)
        } else {
            let v = default_value(c);
            quote!(#f: #v)
        }
    });

    // Debug and Serialize.
    let debug_fields = def.cols.iter().map(|c| {
        let f = &c.field;
        let name = c.field.to_string();
        let name = name.strip_prefix("r#").unwrap_or(&name).to_owned();
        quote!(.field(#name, &self.#f))
    });
    let rust_name = ident.to_string();
    let serialized: Vec<&ColDef> = def.cols.iter().filter(|c| !c.deprecated).collect();
    let n_serialized = serialized.len();
    let serialize_fields = serialized.iter().map(|c| {
        let f = &c.field;
        let name = c.field.to_string();
        let name = name.strip_prefix("r#").unwrap_or(&name).to_owned();
        quote!(::morm::__private::serde::ser::SerializeStruct::serialize_field(&mut s, #name, &self.#f)?;)
    });

    // Model and HasPk.
    let pk: Vec<&ColDef> = def.cols.iter().filter(|c| c.pk).collect();
    let pk_ty = match pk.as_slice() {
        [] => quote!(()),
        [one] => one.ty.to_token_stream(),
        many => {
            let tys = many.iter().map(|c| &c.ty);
            quote!((#(#tys,)*))
        }
    };
    let has_pk = (!pk.is_empty()).then(|| quote!(impl ::morm::HasPk for #ident {}));
    let table_quoted = quote_ident(&def.table);
    let reads = |how: &dyn Fn(usize, &ColDef) -> TokenStream| {
        let mut i = 0;
        def.cols
            .iter()
            .map(|c| {
                let f = &c.field;
                if c.read() {
                    let at = how(i, c);
                    i += 1;
                    quote!(#f: row.try_get(#at).map_err(::morm::__private::pg_error)?)
                } else {
                    quote!(#f: ::core::default::Default::default())
                }
            })
            .collect::<Vec<_>>()
    };
    let by_position = reads(&|i, _| quote!(#i));
    let by_name = reads(&|_, c| {
        let n = &c.name;
        quote!(#n)
    });
    let by_decoder = reads(&|i, _| quote!(decoders.slot(#i).column));
    let meta = metadata(ir, &def);
    let row = quote!(::morm::__private::tokio_postgres::Row);

    out.extend(quote!(
        #[doc(hidden)]
        #[allow(non_snake_case, non_camel_case_types)]
        #vis mod #markers_mod {
            #(
                /// The marker type of one column in `F`.
                #[derive(Clone, Copy, Debug)]
                pub struct #markers;
            )*
        }

        #(#caps)*

        /// The model's columns, as `F` holds them.
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Debug)]
        #vis struct #columns_ty {
            #(#column_fields,)*
        }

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
                    #n_serialized,
                )?;
                #(#serialize_fields)*
                ::morm::__private::serde::ser::SerializeStruct::end(s)
            }
        }

        impl ::morm::Model for #ident {
            type Pk = #pk_ty;
            type Global = ();
            type Scoped = ();
            const TABLE: &'static str = #table_quoted;
            const SELECT: &'static str = #ident::SELECT;

            fn from_row(row: &#row) -> ::morm::Result<Self> {
                ::core::result::Result::Ok(#ident { #(#by_position),* })
            }

            fn from_row_named(row: &#row) -> ::morm::Result<Self> {
                ::core::result::Result::Ok(#ident { #(#by_name),* })
            }

            fn from_row_as(
                row: &#row,
                decoders: &::morm::Decoders<Self>,
            ) -> ::morm::Result<Self> {
                ::core::result::Result::Ok(#ident { #(#by_decoder),* })
            }
        }

        #has_pk

        #meta
    ));
    Ok(())
}
