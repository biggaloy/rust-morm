//! Step 06, the schema a model declares beyond its columns: indexes and their
//! field shortcuts, unique constraints, typed foreign keys, CHECKs (a
//! column's `check` and the model's `checks`), `storage`, `extensions`, and
//! `Product::UK`, each with morm's generated names (R-0303 to R-0330).
//!
//! - **One object for `unique`** (R-0316): a unique key over columns, with no
//!   `filter`, `expr`, `ops` or sort order, is a `UNIQUE` constraint, which
//!   Postgres backs with a unique index of the same name; any other unique
//!   key is a unique index only.
//! - **Duplicates are compile errors** (R-0317): a second index with the same
//!   method and columns, in the same order and sort order (or that order
//!   reversed on every column, which Postgres reads backwards), as another or
//!   as the primary key, unless it differs in `ops`, `filter`, `expr` or
//!   `include`. Base fields are the model's fields by now, so they're
//!   included.
//! - **Names** (R-0320 to R-0330) come from `morm_core::names`: a generated
//!   one is cut with a hash at 63 bytes; an explicit one is used as written,
//!   and over 63 bytes is an error; a name used twice is an error asking for
//!   an explicit `name`. The CHECKs other features generate are fitted, and
//!   checked against these, where `model_core` writes the metadata, so step
//!   05's `_range__` and `_shape__` names and any later feature's are covered
//!   alike.
//! - **What Postgres refuses** fails at compile time instead: `unique` on any
//!   method but `btree`; `include` on `hash`, `gin` or `brin`; `ASC`, `DESC`
//!   and `NULLS` on any method but `btree`; several columns on `hash` or
//!   `spgist`; a deferrable unique key as an upsert target or a foreign key's
//!   target.
//!
//! `model_core` reads [`meta`] into the model's metadata; this feature's own
//! items are the compile-time checks, `Product::UK` and the `UniqueKey` impls
//! on unique columns (proof 8), which `keyset` also uses.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::spanned::Spanned;
use syn::{Expr, ExprLit, Ident, Lit, Meta};

use crate::expand::{Feature, no_constraints};
use crate::ir::{Kind, StructIr, key};
use crate::model_core::{
    ColDef, Errors, ModelDef, check_name, column_sql_tokens, flag, is_flatten, nullable_tokens,
    parse as parse_model, quote_ident, take, text,
};
use morm_core::names::{MAX_NAME_BYTES, NameKind, expr_name, object_name};

/// The feature's entry in [`crate::expand::FEATURES`].
pub(crate) const FEATURE: Feature = Feature {
    name: "bases and indexes",
    kinds: &[Kind::Model],
    args: &["base", "indexes", "extensions", "checks", "storage"],
    col: &[
        "unique",
        "index",
        "deferrable",
        "fk",
        "on_delete",
        "on_update",
        "check",
        "fk_name",
        "check_name",
    ],
    expand,
    constraints: no_constraints,
    reader: None,
};

/// The index methods Postgres has (R-0309).
const METHODS: &[&str] = &["btree", "hash", "gin", "gist", "brin", "spgist"];

/// The foreign key actions (R-0167).
const ACTIONS: &[&str] = &[
    "cascade",
    "restrict",
    "set null",
    "set default",
    "no action",
];

/// A deferrable constraint's start state (R-0165, R-0307).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Defer {
    /// `deferrable`: `DEFERRABLE`, checked at each statement until a
    /// transaction defers it.
    Plain,
    /// `deferrable = "initially immediate"`.
    InitiallyImmediate,
    /// `deferrable = "initially deferred"`: checked at commit.
    InitiallyDeferred,
}

impl Defer {
    fn sql(self) -> &'static str {
        match self {
            Defer::Plain => " DEFERRABLE",
            Defer::InitiallyImmediate => " DEFERRABLE INITIALLY IMMEDIATE",
            Defer::InitiallyDeferred => " DEFERRABLE INITIALLY DEFERRED",
        }
    }
}

/// One key column of an index, with its sort options (R-0304).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct KeyCol {
    pub(crate) name: String,
    pub(crate) desc: bool,
    /// `Some(true)` for `NULLS FIRST`, `Some(false)` for `NULLS LAST`.
    pub(crate) nulls_first: Option<bool>,
}

/// One index or unique key.
#[derive(Clone, Debug)]
pub(crate) struct IndexDef {
    /// Its name: explicit, or generated and fitted to 63 bytes.
    pub(crate) name: String,
    pub(crate) explicit: bool,
    /// `{name}` (R-0327): the column names joined by `_`, or the
    /// expression's name part; or the explicit name. `Product::UK`'s name.
    pub(crate) part: String,
    pub(crate) cols: Vec<KeyCol>,
    pub(crate) expr: Option<String>,
    pub(crate) unique: bool,
    pub(crate) defer: Option<Defer>,
    pub(crate) nulls_not_distinct: bool,
    pub(crate) using: String,
    pub(crate) ops: Option<String>,
    pub(crate) filter: Option<String>,
    pub(crate) include: Vec<String>,
    span: Span,
    /// Where it's declared, for messages.
    what: String,
}

impl IndexDef {
    fn sorted(&self) -> bool {
        self.cols.iter().any(|c| c.desc || c.nulls_first.is_some())
    }

    /// A `UNIQUE` constraint, rather than an index (R-0316).
    pub(crate) fn is_constraint(&self) -> bool {
        self.unique
            && self.expr.is_none()
            && self.filter.is_none()
            && self.ops.is_none()
            && !self.sorted()
    }

    /// The key as SQL inside the parentheses, with sort options or not.
    fn key_sql(&self, sort: bool) -> String {
        let ops = self
            .ops
            .as_ref()
            .map(|o| format!(" {o}"))
            .unwrap_or_default();
        if let Some(expr) = &self.expr {
            return format!("({expr}){ops}");
        }
        self.cols
            .iter()
            .map(|c| {
                let mut s = format!("{}{ops}", quote_ident(&c.name));
                if sort {
                    if c.desc {
                        s.push_str(" DESC");
                    }
                    match c.nulls_first {
                        Some(true) => s.push_str(" NULLS FIRST"),
                        Some(false) => s.push_str(" NULLS LAST"),
                        None => {}
                    }
                }
                s
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn include_sql(&self) -> Option<String> {
        (!self.include.is_empty()).then(|| {
            self.include
                .iter()
                .map(|c| quote_ident(c))
                .collect::<Vec<_>>()
                .join(", ")
        })
    }

    /// The constraint's definition, after its name.
    fn constraint_sql(&self) -> String {
        let mut s = String::from("UNIQUE");
        if self.nulls_not_distinct {
            s.push_str(" NULLS NOT DISTINCT");
        }
        s.push_str(&format!(" ({})", self.key_sql(false)));
        if let Some(inc) = self.include_sql() {
            s.push_str(&format!(" INCLUDE ({inc})"));
        }
        if let Some(d) = self.defer {
            s.push_str(d.sql());
        }
        s
    }

    /// The upsert conflict target (proof 8): `("a", "b")`, `((lower(email)))`,
    /// `("code") WHERE ..`.
    pub(crate) fn conflict(&self) -> String {
        let key = match &self.expr {
            Some(expr) => {
                let ops = self
                    .ops
                    .as_ref()
                    .map(|o| format!(" {o}"))
                    .unwrap_or_default();
                format!("(({expr}){ops})")
            }
            None => format!("({})", self.key_sql(false)),
        };
        match &self.filter {
            Some(f) => format!("{key} WHERE {f}"),
            None => key,
        }
    }

    /// What R-0317 compares: method, columns in order with their sort
    /// order, `ops`, `filter`, `expr` and `include`.
    fn identity(&self) -> Identity {
        (
            self.using.clone(),
            self.cols
                .iter()
                .map(|c| (c.name.clone(), c.desc, c.nulls_first.unwrap_or(c.desc)))
                .collect(),
            self.ops.clone(),
            self.filter.clone(),
            self.expr.clone(),
            self.include.clone(),
        )
    }
}

/// An index's method, columns (each with `DESC` and whether its NULLs come
/// first, `DESC`'s default), `ops`, `filter`, `expr` and `include`.
type Identity = (
    String,
    Vec<(String, bool, bool)>,
    Option<String>,
    Option<String>,
    Option<String>,
    Vec<String>,
);

/// Whether two indexes are one for R-0317: the same identity, or the same
/// with every column's direction and NULLs order reversed, since Postgres
/// reads a btree index backwards (`a DESC, b DESC` serves what `a, b`
/// serves, but `a, b DESC` doesn't).
fn same_index(a: &Identity, b: &Identity) -> bool {
    if a == b {
        return true;
    }
    let reversed: Vec<(String, bool, bool)> =
        b.1.iter().map(|(n, d, f)| (n.clone(), !d, !f)).collect();
    a.0 == b.0 && a.1 == reversed && a.2 == b.2 && a.3 == b.3 && a.4 == b.4 && a.5 == b.5
}

/// One foreign key (R-0167).
pub(crate) struct FkDef {
    /// The column, as an index into [`ModelDef::cols`].
    pub(crate) col: usize,
    /// The target model and its field, as written: `Tenant::id`.
    pub(crate) target: syn::Path,
    pub(crate) field: Ident,
    /// For a base's field, the base and the field's position in it: the
    /// target then resolves where the base is written, through
    /// `<Base as morm::__private::BaseFk<I>>` (R-0139, R-0141).
    pub(crate) via: Option<(syn::Path, usize)>,
    pub(crate) on_delete: Option<String>,
    pub(crate) on_update: Option<String>,
    pub(crate) defer: Option<Defer>,
    pub(crate) name: String,
    /// `fk_name` gave the name, used as written (R-0137, R-0330).
    explicit: bool,
    span: Span,
    what: String,
}

/// One CHECK (R-0158, R-1297).
pub(crate) struct CheckDef {
    pub(crate) name: String,
    /// `check_name` or `checks(constraint = ..)` gave the name, used as
    /// written (R-0137, R-0330).
    explicit: bool,
    pub(crate) sql: String,
    span: Span,
    what: String,
}

/// An explicit constraint or index name, used as written (R-0330): over 63
/// bytes, or holding a NUL byte, it's refused.
fn explicit_name(errors: &mut Errors, name: &str, span: Span, what: &str) {
    if name.len() > MAX_NAME_BYTES {
        errors.push(syn::Error::new(
            span,
            format!(
                "{what} name `{name}` is {} bytes, over Postgres's 63-byte limit: Postgres \
                 would silently cut it, so morm refuses an explicit name that long",
                name.len()
            ),
        ));
    } else if name.is_empty() || name.contains('\0') {
        errors.push(syn::Error::new(
            span,
            format!("{what} name can't be empty or hold a NUL byte"),
        ));
    }
}

/// What this feature reads from a model.
pub(crate) struct SchemaDef {
    pub(crate) indexes: Vec<IndexDef>,
    pub(crate) fks: Vec<FkDef>,
    pub(crate) checks: Vec<CheckDef>,
    pub(crate) extensions: Vec<String>,
    pub(crate) storage: Option<String>,
}

/// A string literal's value.
fn lit_str(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(s), ..
        }) => Some(s.value()),
        _ => None,
    }
}

/// `deferrable` among `metas`: a flag, or `"initially deferred"` or
/// `"initially immediate"`.
fn defer(metas: &[Meta]) -> syn::Result<Option<Defer>> {
    let Some(meta) = take(metas, "deferrable")? else {
        return Ok(None);
    };
    let refuse = || {
        syn::Error::new_spanned(
            meta,
            "`deferrable` is a flag, or `deferrable = \"initially deferred\"` or \
             `\"initially immediate\"`",
        )
    };
    match meta {
        Meta::Path(_) => Ok(Some(Defer::Plain)),
        Meta::NameValue(nv) => match lit_str(&nv.value)
            .map(|s| {
                s.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            })
            .as_deref()
        {
            Some("initially deferred") => Ok(Some(Defer::InitiallyDeferred)),
            Some("initially immediate") => Ok(Some(Defer::InitiallyImmediate)),
            _ => Err(refuse()),
        },
        Meta::List(_) => Err(refuse()),
    }
}

/// Reads one index's options: `indexes(index(..))`'s, or on a field,
/// `index(..)`'s with `on` its column, or `unique` and `index` as flags.
struct IndexCx<'a> {
    def: &'a ModelDef,
    errors: &'a mut Errors,
}

impl IndexCx<'_> {
    /// The stored column `name`, or an error naming it (R-0224).
    fn column(&mut self, name: &str, span: Span, what: &str) -> bool {
        if self.def.cols.iter().any(|c| c.stored() && c.name == name) {
            return true;
        }
        let known: Vec<&str> = self
            .def
            .cols
            .iter()
            .filter(|c| c.stored())
            .map(|c| c.name.as_str())
            .collect();
        self.errors.push(syn::Error::new(
            span,
            format!(
                "{what} names `{name}`, which isn't a stored column of this model; its columns \
                 are {}",
                known
                    .iter()
                    .map(|k| format!("`{k}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
        false
    }

    /// `cols = ".."`, each column with `ASC`/`DESC` and `NULLS FIRST`/`LAST`.
    fn key_cols(&mut self, cols: &str, span: Span) -> Option<Vec<KeyCol>> {
        let mut out = Vec::new();
        for item in cols.split(',') {
            let words: Vec<&str> = item.split_whitespace().collect();
            let Some((name, rest)) = words.split_first() else {
                self.errors.push(syn::Error::new(
                    span,
                    "`cols` lists columns, each with optional `ASC` or `DESC` and `NULLS FIRST` \
                     or `NULLS LAST`, as in `cols = \"price DESC NULLS LAST, id\"`",
                ));
                return None;
            };
            let mut col = KeyCol {
                name: (*name).to_owned(),
                desc: false,
                nulls_first: None,
            };
            let rest: Vec<String> = rest.iter().map(|w| w.to_uppercase()).collect();
            let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
            let (dir, nulls) = match rest.as_slice() {
                [] => (None, None),
                [d @ ("ASC" | "DESC")] => (Some(*d), None),
                ["NULLS", n @ ("FIRST" | "LAST")] => (None, Some(*n)),
                [d @ ("ASC" | "DESC"), "NULLS", n @ ("FIRST" | "LAST")] => (Some(*d), Some(*n)),
                _ => {
                    self.errors.push(syn::Error::new(
                        span,
                        format!(
                            "`{}` in `cols`: after a column come only `ASC` or `DESC`, then \
                             `NULLS FIRST` or `NULLS LAST`",
                            item.trim()
                        ),
                    ));
                    return None;
                }
            };
            col.desc = dir == Some("DESC");
            col.nulls_first = nulls.map(|n| n == "FIRST");
            if !self.column(&col.name, span, "`cols`") {
                return None;
            }
            out.push(col);
        }
        Some(out)
    }

    /// One index from `metas`. `on` is the field's column for a field's
    /// `index(..)`, whose `cols` and `expr` it gives.
    fn index(
        &mut self,
        metas: &[Meta],
        on: Option<&ColDef>,
        span: Span,
        what: String,
    ) -> Option<IndexDef> {
        let before = self.errors.0.is_some();
        let allowed: &[&str] = &[
            "cols",
            "expr",
            "unique",
            "deferrable",
            "nulls_not_distinct",
            "using",
            "ops",
            "filter",
            "include",
            "name",
        ];
        for meta in metas {
            let k = key(meta).map(ToString::to_string);
            let ok = k.as_deref().is_some_and(|k| allowed.contains(&k));
            if !ok {
                self.errors.push(syn::Error::new_spanned(
                    meta,
                    "`index(..)` takes `cols`, `expr`, `unique`, `deferrable`, \
                     `nulls_not_distinct`, `using`, `ops`, `filter`, `include` and `name`",
                ));
            } else if on.is_some() && matches!(k.as_deref(), Some("cols" | "expr")) {
                self.errors.push(syn::Error::new_spanned(
                    meta,
                    "a field's `index(..)` is on its own column: `cols` and `expr` go in the \
                     model's `indexes(..)`",
                ));
            }
        }
        let cols_text = self.errors.check(text(metas, "cols")).flatten();
        let expr = self.errors.check(text(metas, "expr")).flatten();
        let unique = self.errors.check(flag(metas, "unique")).unwrap_or(false);
        let deferrable = self.errors.check(defer(metas)).flatten();
        let nnd = self
            .errors
            .check(flag(metas, "nulls_not_distinct"))
            .unwrap_or(false);
        let using = self.errors.check(text(metas, "using")).flatten();
        let ops = self
            .errors
            .check(text(metas, "ops"))
            .flatten()
            .map(|(s, _)| s);
        let filter = self
            .errors
            .check(text(metas, "filter"))
            .flatten()
            .map(|(s, _)| s);
        let include = self.errors.check(text(metas, "include")).flatten();
        let name = self.errors.check(text(metas, "name")).flatten();
        let cols = match (on, &cols_text, &expr) {
            (Some(c), _, _) => Some(vec![KeyCol {
                name: c.name.clone(),
                desc: false,
                nulls_first: None,
            }]),
            (None, Some((cols, s)), None) => self.key_cols(cols, *s),
            (None, None, Some(_)) => Some(Vec::new()),
            (None, Some(_), Some(_)) => {
                self.errors.push(syn::Error::new(
                    span,
                    "an index takes `cols` or `expr`, not both",
                ));
                None
            }
            (None, None, None) => {
                self.errors.push(syn::Error::new(
                    span,
                    "an index needs `cols`, as in `index(cols = \"a, b\")`, or `expr`, as in \
                     `index(expr = \"lower(email)\")`",
                ));
                None
            }
        };
        let using_name = using
            .as_ref()
            .map_or("btree".to_owned(), |(u, _)| u.trim().to_lowercase());
        if !METHODS.contains(&using_name.as_str()) {
            self.errors.push(syn::Error::new(
                using.as_ref().map_or(span, |(_, s)| *s),
                format!(
                    "`using = \"{using_name}\"` isn't an index method: use one of {}",
                    METHODS
                        .iter()
                        .map(|m| format!("`{m}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
        let mut include_cols = Vec::new();
        if let Some((inc, s)) = &include {
            for c in inc.split(',') {
                let c = c.trim();
                if self.column(c, *s, "`include`") {
                    include_cols.push(c.to_owned());
                }
            }
        }
        let cols = cols?;
        let mut refuse = |m: String| self.errors.push(syn::Error::new(span, m));
        if deferrable.is_some() && !unique {
            refuse("`deferrable` goes with `unique`: only a unique key is a constraint".into());
        }
        if nnd && !unique {
            refuse("`nulls_not_distinct` goes with `unique`".into());
        }
        if unique && using_name != "btree" {
            refuse(format!(
                "a unique index is a `btree`: Postgres's `{using_name}` doesn't support unique \
                 indexes"
            ));
        }
        if !include_cols.is_empty() && matches!(using_name.as_str(), "hash" | "gin" | "brin") {
            refuse(format!(
                "Postgres's `{using_name}` doesn't support `include`: only `btree`, `gist` and \
                 `spgist` do"
            ));
        }
        if using_name != "btree" && cols.iter().any(|c| c.desc || c.nulls_first.is_some()) {
            refuse(format!(
                "`ASC`, `DESC` and `NULLS FIRST`/`LAST` are `btree`'s: Postgres's \
                 `{using_name}` doesn't support them"
            ));
        }
        if cols.len() > 1 && matches!(using_name.as_str(), "hash" | "spgist") {
            refuse(format!(
                "Postgres's `{using_name}` doesn't support an index on several columns"
            ));
        }
        let draft = IndexDef {
            name: String::new(),
            explicit: false,
            part: String::new(),
            cols,
            expr: expr.map(|(e, _)| e),
            unique,
            defer: deferrable,
            nulls_not_distinct: nnd,
            using: using_name,
            ops,
            filter,
            include: include_cols,
            span,
            what,
        };
        if draft.defer.is_some() && draft.unique && !draft.is_constraint() {
            self.errors.push(syn::Error::new(
                span,
                "only a unique constraint can be `deferrable`: a unique key with `filter`, \
                 `expr`, `ops` or a sort order is an index, which Postgres can't defer",
            ));
        }
        if self.errors.0.is_some() && !before {
            return None;
        }
        Some(self.named(draft, name))
    }

    /// `draft` with its name: `name` as written (R-0330), or generated.
    fn named(&mut self, mut draft: IndexDef, name: Option<(String, Span)>) -> IndexDef {
        let part = match &draft.expr {
            Some(e) => expr_name(e),
            None => draft
                .cols
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join("_"),
        };
        let table = &self.def.table;
        match name {
            Some((n, span)) => {
                explicit_name(self.errors, &n, span, "index");
                draft.part = n.clone();
                draft.name = n;
                draft.explicit = true;
            }
            None => {
                draft.name = if draft.unique {
                    object_name(table, NameKind::Unique, &[&part])
                } else {
                    object_name(table, NameKind::Index, &[&part, &draft.using])
                };
                draft.part = part;
            }
        }
        draft
    }
}

/// Reads this feature's keys from the model.
pub(crate) fn parse(ir: &StructIr, def: &ModelDef) -> syn::Result<SchemaDef> {
    let mut errors = Errors::default();
    let mut indexes = Vec::new();
    let mut fks = Vec::new();
    let mut checks = Vec::new();
    let table = def.table.clone();

    // R-0224: `ordering` names columns of the model.
    for (name, _) in &def.ordering {
        if !def.cols.iter().any(|c| &c.name == name) {
            errors.push(syn::Error::new(
                take(&ir.args, "ordering")
                    .ok()
                    .flatten()
                    .map_or(ir.ident.span(), Spanned::span),
                format!("`ordering` names `{name}`, which isn't a column of this model"),
            ));
        }
    }

    // Field shortcuts (R-0164), foreign keys (R-0167) and checks (R-1297).
    for field in ir.fields.iter().filter(|f| !is_flatten(f)) {
        let metas = &field.col;
        let Some(ci) = def
            .cols
            .iter()
            .position(|c| c.flat.is_none() && c.member == field.ident)
        else {
            continue;
        };
        let col = &def.cols[ci];
        let ours = metas
            .iter()
            .filter(|m| key(m).is_some_and(|k| FEATURE.col.iter().any(|c| k == c)))
            .collect::<Vec<_>>();
        if ours.is_empty() {
            continue;
        }
        let path = &col.path;
        if !col.stored() {
            errors.push(syn::Error::new_spanned(
                ours[0],
                format!(
                    "`{path}` is computed in SELECT (`expr`), not stored, so it takes no index, \
                     key or CHECK"
                ),
            ));
            continue;
        }
        let deferrable = errors.check(defer(metas)).flatten();
        let unique = errors.check(flag(metas, "unique")).unwrap_or(false);
        let fk = errors.check(take(metas, "fk")).flatten();
        let mut cx = IndexCx {
            def,
            errors: &mut errors,
        };
        if deferrable.is_some() && !unique && fk.is_none() {
            cx.errors.push(syn::Error::new(
                field.ident.span(),
                format!("`deferrable` on `{path}` goes with `unique` or `fk`"),
            ));
        }
        if unique {
            let draft = IndexDef {
                name: String::new(),
                explicit: false,
                part: String::new(),
                cols: vec![KeyCol {
                    name: col.name.clone(),
                    desc: false,
                    nulls_first: None,
                }],
                expr: None,
                unique: true,
                defer: deferrable,
                nulls_not_distinct: false,
                using: "btree".into(),
                ops: None,
                filter: None,
                include: Vec::new(),
                span: field.ident.span(),
                what: format!("`#[col(unique)]` on `{path}`"),
            };
            indexes.push(cx.named(draft, None));
        }
        match cx.errors.check(take(metas, "index")).flatten() {
            None => {}
            Some(Meta::Path(p)) => {
                let what = format!("`#[col(index)]` on `{path}`");
                if let Some(ix) = cx.index(&[], Some(col), p.span(), what) {
                    indexes.push(ix);
                }
            }
            Some(Meta::NameValue(nv)) => match lit_str(&nv.value) {
                Some(methods) if !methods.trim().is_empty() => {
                    for m in methods.split(',') {
                        let m = m.trim();
                        let using: Meta = syn::parse_quote!(using = #m);
                        let what = format!("`#[col(index = \"{methods}\")]`'s `{m}` on `{path}`");
                        if let Some(ix) = cx.index(&[using], Some(col), nv.span(), what) {
                            indexes.push(ix);
                        }
                    }
                }
                _ => cx.errors.push(syn::Error::new_spanned(
                    nv,
                    "`index = \"..\"` lists methods, as in `index = \"hash,btree\"`",
                )),
            },
            Some(Meta::List(list)) => {
                match list.parse_args_with(
                    syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated,
                ) {
                    Ok(inner) => {
                        let inner: Vec<Meta> = inner.into_iter().collect();
                        let what = format!("`#[col(index(..))]` on `{path}`");
                        if let Some(ix) = cx.index(&inner, Some(col), list.span(), what) {
                            indexes.push(ix);
                        }
                    }
                    Err(e) => cx.errors.push(e),
                }
            }
        }
        // Foreign keys.
        let on_delete = action(&mut errors, metas, "on_delete");
        let on_update = action(&mut errors, metas, "on_update");
        let fk_name = errors.check(text(metas, "fk_name")).flatten();
        match fk {
            None => {
                let named = fk_name.as_ref().map(|_| "fk_name");
                for (k, v) in [
                    ("on_delete", on_delete.as_deref()),
                    ("on_update", on_update.as_deref()),
                    ("fk_name", named),
                ] {
                    if v.is_some() {
                        errors.push(syn::Error::new(
                            field.ident.span(),
                            format!("`{k}` on `{path}` goes with `fk`"),
                        ));
                    }
                }
            }
            Some(meta) => match fk_target(meta) {
                Some((ty, f)) => {
                    if col.deprecated {
                        errors.push(syn::Error::new_spanned(
                            meta,
                            format!("`{path}` is `deprecated`, so it can't be a foreign key"),
                        ));
                    }
                    let what = format!("the foreign key on `{path}`");
                    let (name, explicit) = match &fk_name {
                        Some((n, span)) => {
                            explicit_name(&mut errors, n, *span, "foreign key");
                            (n.clone(), true)
                        }
                        None => (
                            object_name(&table, NameKind::ForeignKey, &[&col.name]),
                            false,
                        ),
                    };
                    fks.push(FkDef {
                        col: ci,
                        target: ty,
                        field: f,
                        via: field.base.clone(),
                        on_delete,
                        on_update,
                        defer: deferrable,
                        name,
                        explicit,
                        span: meta.span(),
                        what,
                    });
                }
                None => errors.push(syn::Error::new_spanned(
                    meta,
                    "`fk` names a model's field, as in `fk = Tenant::id`",
                )),
            },
        }
        // A column's check (R-1297), named `check_name` or by R-0326.
        let check_name = errors.check(text(metas, "check_name")).flatten();
        match errors.check(text(metas, "check")).flatten() {
            Some((sql, span)) => {
                let (name, explicit) = match &check_name {
                    Some((n, nspan)) => {
                        explicit_name(&mut errors, n, *nspan, "CHECK");
                        (n.clone(), true)
                    }
                    None => (object_name(&table, NameKind::Check, &[&col.name]), false),
                };
                checks.push(CheckDef {
                    name,
                    explicit,
                    sql,
                    span,
                    what: format!("`#[col(check)]` on `{path}`"),
                });
            }
            None => {
                if let Some((_, span)) = check_name {
                    errors.push(syn::Error::new(
                        span,
                        format!("`check_name` on `{path}` goes with `check`"),
                    ));
                }
            }
        }
    }

    // indexes(..) (R-0151, R-0303), a base's first.
    for meta in ir
        .args
        .iter()
        .filter(|m| key(m).is_some_and(|k| k == "indexes"))
    {
        let Meta::List(list) = meta else {
            errors.push(syn::Error::new_spanned(
                meta,
                "`indexes` lists indexes, as in `indexes(index(cols = \"a, b\"))`",
            ));
            continue;
        };
        let items = match list
            .parse_args_with(syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated)
        {
            Ok(items) => items,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        for item in items {
            match &item {
                Meta::List(l) if l.path.is_ident("index") => {
                    match l.parse_args_with(
                        syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated,
                    ) {
                        Ok(inner) => {
                            let inner: Vec<Meta> = inner.into_iter().collect();
                            let what = format!("`{}`", quote!(#item));
                            let mut cx = IndexCx {
                                def,
                                errors: &mut errors,
                            };
                            if let Some(ix) = cx.index(&inner, None, item.span(), what) {
                                indexes.push(ix);
                            }
                        }
                        Err(e) => errors.push(e),
                    }
                }
                _ => errors.push(syn::Error::new_spanned(
                    &item,
                    "each entry of `indexes(..)` is `index(..)`",
                )),
            }
        }
    }

    // checks(..) (R-0158): one `checks(name = .., sql = ..)`, or several as
    // `checks(check(name = .., sql = ..), ..)`.
    for meta in ir
        .args
        .iter()
        .filter(|m| key(m).is_some_and(|k| k == "checks"))
    {
        let Meta::List(list) = meta else {
            errors.push(syn::Error::new_spanned(
                meta,
                "`checks` takes `checks(name = \"..\", sql = \"..\")`",
            ));
            continue;
        };
        let items: Vec<Meta> = match list
            .parse_args_with(syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated)
        {
            Ok(items) => items.into_iter().collect(),
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        let several = items
            .iter()
            .all(|m| matches!(m, Meta::List(l) if l.path.is_ident("check")));
        let groups: Vec<(Vec<Meta>, Span)> = if several && !items.is_empty() {
            items
                .iter()
                .filter_map(|m| match m {
                    Meta::List(l) => l
                        .parse_args_with(
                            syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated,
                        )
                        .map_err(|e| errors.push(e))
                        .ok()
                        .map(|p| (p.into_iter().collect(), l.span())),
                    _ => None,
                })
                .collect()
        } else {
            vec![(items, list.span())]
        };
        for (metas, span) in groups {
            for m in &metas {
                if !key(m).is_some_and(|k| k == "name" || k == "constraint" || k == "sql") {
                    errors.push(syn::Error::new_spanned(
                        m,
                        "a table CHECK takes `name` (or `constraint`) and `sql`, as in \
                         `checks(name = \"ends_after_starts\", sql = \"ends_at > starts_at\")`",
                    ));
                }
            }
            let name = errors.check(text(&metas, "name")).flatten();
            let constraint = errors.check(text(&metas, "constraint")).flatten();
            let sql = errors.check(text(&metas, "sql")).flatten();
            match (name, constraint, sql) {
                (Some((n, nspan)), None, Some((sql, _))) => {
                    errors.check(check_name(&n, true, "check", nspan));
                    checks.push(CheckDef {
                        name: object_name(&table, NameKind::Check, &[&n]),
                        explicit: false,
                        sql,
                        span: nspan,
                        what: format!("`checks(name = \"{n}\")`"),
                    });
                }
                // R-0137: the whole name, as an existing table has it.
                (None, Some((n, nspan)), Some((sql, _))) => {
                    explicit_name(&mut errors, &n, nspan, "CHECK");
                    checks.push(CheckDef {
                        name: n.clone(),
                        explicit: true,
                        sql,
                        span: nspan,
                        what: format!("`checks(constraint = \"{n}\")`"),
                    });
                }
                (Some((_, nspan)), Some(_), _) => errors.push(syn::Error::new(
                    nspan,
                    "a table CHECK takes `name`, which morm makes `__CHK_{table}_{name}__`, or \
                     `constraint`, the whole name as written, not both",
                )),
                _ => errors.push(syn::Error::new(
                    span,
                    "a table CHECK needs `name` (or `constraint`, the whole name as written) and \
                     `sql`, as in `checks(name = \"ends_after_starts\", sql = \"ends_at > \
                     starts_at\")`",
                )),
            }
        }
    }

    // extensions and storage (R-0152, R-0159).
    let mut extensions = Vec::new();
    if let Some((list, span)) = errors.check(text(&ir.args, "extensions")).flatten() {
        for e in list.split(',') {
            let e = e.trim();
            if e.is_empty()
                || !e
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
            {
                errors.push(syn::Error::new(
                    span,
                    format!(
                        "`extensions` lists extension names, as in `extensions = \"pg_trgm, \
                         citext\"`; `{e}` isn't one"
                    ),
                ));
            } else if !extensions.iter().any(|x: &String| x == e) {
                extensions.push(e.to_owned());
            }
        }
    }
    let storage = errors
        .check(text(&ir.args, "storage"))
        .flatten()
        .map(|(s, _)| s);

    let dup = duplicates(def, &indexes, &mut errors);
    names(def, &indexes, &dup, &fks, &checks, &mut errors);
    keys(def, &indexes, &mut errors);
    errors.finish()?;
    Ok(SchemaDef {
        indexes,
        fks,
        checks,
        extensions,
        storage,
    })
}

/// `fk = Model::field`'s model and field.
pub(crate) fn fk_target(meta: &Meta) -> Option<(syn::Path, Ident)> {
    let Meta::NameValue(nv) = meta else {
        return None;
    };
    match &nv.value {
        Expr::Path(p) if p.qself.is_none() && p.path.segments.len() >= 2 => {
            let segs: Vec<syn::PathSegment> = p.path.segments.iter().cloned().collect();
            let (last, head) = segs.split_last().expect("two segments");
            let ty = syn::Path {
                leading_colon: p.path.leading_colon,
                segments: head.iter().cloned().collect(),
            };
            matches!(last.arguments, syn::PathArguments::None).then(|| (ty, last.ident.clone()))
        }
        _ => None,
    }
}

/// What a foreign key reads from its target, as const expressions: the
/// table, the column's name and its SQL type. A base's field reads them
/// through the base, where they resolved (R-0141).
fn fk_parts(fk: &FkDef) -> (TokenStream, TokenStream, TokenStream) {
    match &fk.via {
        Some((base, i)) => {
            let at = quote!(<#base as ::morm::__private::BaseFk<#i>>);
            (quote!(#at::TABLE), quote!(#at::COLUMN), quote!(#at::SQL))
        }
        None => {
            let (target, field) = (&fk.target, &fk.field);
            (
                quote!(<#target as ::morm::Model>::TABLE),
                quote!(<#target>::F.#field.name()),
                quote!(::morm::__private::column_sql(&<#target>::F.#field)),
            )
        }
    }
}

/// For `#[morm::base]`: each of the base's own foreign keys resolved where
/// the base is written, as `BaseFk<I>` (`I` the field's position, inherited
/// fields first), and checked to be a unique key of its target; an
/// inherited one through `parent`'s.
pub(crate) fn base_fks(
    base: &Ident,
    parent: Option<&syn::Path>,
    fields: &[crate::ir::FieldIr],
    inherited: usize,
) -> TokenStream {
    let mut out = TokenStream::new();
    for (i, f) in fields.iter().enumerate() {
        let Some(meta) = f.col.iter().find(|m| key(m).is_some_and(|k| k == "fk")) else {
            continue;
        };
        match (parent, i < inherited) {
            (Some(parent), true) => {
                let at = quote!(<#parent as ::morm::__private::BaseFk<#i>>);
                out.extend(quote!(
                    impl ::morm::__private::BaseFk<#i> for #base {
                        const TABLE: &'static str = #at::TABLE;
                        const COLUMN: &'static str = #at::COLUMN;
                        const SQL: &'static str = #at::SQL;
                    }
                ));
            }
            _ => {
                // A wrong `fk` is the model's to report.
                let Some((target, field)) = fk_target(meta) else {
                    continue;
                };
                let impls = quote!(
                    impl ::morm::__private::BaseFk<#i> for #base {
                        const TABLE: &'static str = <#target as ::morm::Model>::TABLE;
                        const COLUMN: &'static str = <#target>::F.#field.name();
                        const SQL: &'static str =
                            ::morm::__private::column_sql(&<#target>::F.#field);
                    }
                    const _: fn() = || {
                        fn unique_key<M, K: ::morm::UniqueKey<M>>(_: &K) {}
                        unique_key::<#target, _>(&<#target>::F.#field);
                    };
                );
                out.extend(crate::model_core::respan(impls, meta.span()));
            }
        }
    }
    out
}

/// `on_delete` or `on_update` among `metas`, lowercased, if it's one of the
/// actions.
fn action(errors: &mut Errors, metas: &[Meta], k: &str) -> Option<String> {
    let (a, span) = errors.check(text(metas, k)).flatten()?;
    let a = a
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if ACTIONS.contains(&a.as_str()) {
        Some(a)
    } else {
        errors.push(syn::Error::new(
            span,
            format!(
                "`{k}` takes one of {}",
                ACTIONS
                    .iter()
                    .map(|x| format!("`{x}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
        None
    }
}

/// R-0317, R-0770: a second index with the same method and columns, in the
/// same order and sort order or all reversed, as another index or the
/// primary key, and the same `ops`, `filter`, `expr` and `include`.
/// Returns which of `indexes` it refused, so their names aren't reported
/// again.
fn duplicates(def: &ModelDef, indexes: &[IndexDef], errors: &mut Errors) -> Vec<bool> {
    let mut dup = vec![false; indexes.len()];
    let pk: Vec<String> = def
        .cols
        .iter()
        .filter(|c| c.pk)
        .map(|c| c.name.clone())
        .collect();
    for (i, ix) in indexes.iter().enumerate() {
        let id = ix.identity();
        let cols = ix
            .cols
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let pk_id: Identity = (
            "btree".to_owned(),
            pk.iter().map(|c| (c.clone(), false, false)).collect(),
            None,
            None,
            None,
            Vec::new(),
        );
        if !pk.is_empty() && same_index(&id, &pk_id) {
            errors.push(syn::Error::new(
                ix.span,
                format!(
                    "{} duplicates the primary key: Postgres already has a unique btree index \
                     on ({cols}). Remove it",
                    ix.what
                ),
            ));
            dup[i] = true;
            continue;
        }
        if let Some(other) = indexes[..i].iter().find(|o| same_index(&o.identity(), &id)) {
            let on = match &ix.expr {
                Some(e) => format!("on `{e}`"),
                None => format!("on ({cols})"),
            };
            errors.push(syn::Error::new(
                ix.span,
                format!(
                    "{} duplicates {}: both are a {} index {on}, in the same order or read \
                     backwards, and one index serves both. Keep one; indexes that differ in \
                     `using`, `ops`, `filter`, `expr`, `include` or a column's sort order are \
                     allowed",
                    ix.what, other.what, ix.using
                ),
            ));
            dup[i] = true;
        }
    }
    dup
}

/// Postgres's own name for an object it names after `name1` and `name2`
/// with `label`, as its `makeObjectName` does: `{name1}_{name2}_{label}`,
/// with the longer of the two names cut, a byte at a time and never inside a
/// character, until the whole fits in 63 bytes.
pub(crate) fn pg_object_name(name1: &str, name2: Option<&str>, label: &str) -> String {
    let mut overhead = label.len() + 1;
    let (mut n1, mut n2) = (name1.len(), name2.map_or(0, str::len));
    if name2.is_some() {
        overhead += 1;
    }
    let avail = MAX_NAME_BYTES.saturating_sub(overhead);
    while n1 + n2 > avail {
        if n1 > n2 {
            n1 -= 1;
        } else {
            n2 -= 1;
        }
    }
    let clip = |s: &str, mut n: usize| {
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s[..n].to_owned()
    };
    let mut out = clip(name1, n1);
    if let Some(n) = name2 {
        out.push('_');
        out.push_str(&clip(n, n2));
    }
    out.push('_');
    out.push_str(label);
    out
}

/// A name Postgres already holds for the table ([`taken`]).
struct Taken {
    name: String,
    /// What holds it, for the error.
    what: String,
    /// A relation in the table's schema: no index or unique constraint may
    /// take its name.
    relation: bool,
    /// One of the table's constraints: no constraint may take its name.
    constraint: bool,
}

/// The names Postgres already holds for the table, in its schema, before
/// any of the model's own (R-0327, R-0330), as Postgres names them: the
/// table itself and each identity or `serial` column's sequence
/// `{table}_{column}_seq` (relations), its primary key's `{table}_pkey` (a
/// constraint and its index), and on Postgres 18 each NOT NULL column's
/// `{table}_{column}_not_null` (constraints, S6-13). A column whose type
/// isn't written as `Option` may still be one behind an alias, so its NOT
/// NULL name is checked in a const assertion instead ([`not_null_names`]).
fn taken(def: &ModelDef) -> Vec<Taken> {
    let table = &def.table;
    let mut out = vec![Taken {
        name: table.clone(),
        what: format!("the table `{table}` itself"),
        relation: true,
        constraint: false,
    }];
    if def.cols.iter().any(|c| c.pk) {
        out.push(Taken {
            name: pg_object_name(table, None, "pkey"),
            what: format!("table `{table}`'s primary key"),
            relation: true,
            constraint: true,
        });
    }
    for c in def.cols.iter().filter(|c| c.stored()) {
        // Bare in any case, or quoted in lower case (S13-24).
        let serial = c.sql.as_deref().is_some_and(|s| {
            let s = s.trim();
            match s.strip_prefix('"').and_then(|q| q.strip_suffix('"')) {
                Some(q) => crate::sql_type::quoted_serial(q).is_some(),
                None => crate::sql_type::quoted_serial(&s.to_lowercase()).is_some(),
            }
        });
        if c.identity || serial {
            out.push(Taken {
                name: pg_object_name(table, Some(&c.name), "seq"),
                what: format!("`{}`'s sequence in table `{table}`", c.path),
                relation: true,
                constraint: false,
            });
        }
        if c.pk || c.identity || (c.option && c.not_null) {
            out.push(Taken {
                name: pg_object_name(table, Some(&c.name), "not_null"),
                what: not_null_what(def, c),
                relation: false,
                constraint: true,
            });
        }
    }
    out
}

/// What holds a NOT NULL column's constraint name, for the error.
fn not_null_what(def: &ModelDef, c: &ColDef) -> String {
    format!(
        "`{}`'s NOT NULL constraint in table `{}` (on Postgres 18)",
        c.path, def.table
    )
}

/// For each column whose type isn't written as `Option`, so whose
/// nullability is known only to the compiler (S5-23), a const assertion
/// that no constraint takes its Postgres 18 NOT NULL name,
/// `{table}_{column}_not_null`, unless the column is nullable (S6-13).
fn not_null_names(def: &ModelDef, sd: &SchemaDef) -> TokenStream {
    let mut named: Vec<(&str, &str, Span)> = Vec::new();
    named.extend(
        sd.indexes
            .iter()
            .filter(|ix| ix.is_constraint())
            .map(|ix| (ix.name.as_str(), ix.what.as_str(), ix.span)),
    );
    named.extend(
        sd.fks
            .iter()
            .map(|f| (f.name.as_str(), f.what.as_str(), f.span)),
    );
    named.extend(
        sd.checks
            .iter()
            .map(|c| (c.name.as_str(), c.what.as_str(), c.span)),
    );
    let mut out = TokenStream::new();
    for c in def
        .cols
        .iter()
        .filter(|c| c.stored() && !c.option && !c.pk && !c.identity)
    {
        let reserved = pg_object_name(&def.table, Some(&c.name), "not_null");
        for (name, what, span) in named.iter().filter(|(n, _, _)| *n == reserved) {
            let message = format!(
                "{what} is named `{name}`, which Postgres already gives {}, so it would refuse \
                 the table: give it another name",
                not_null_what(def, c)
            );
            let nullable = nullable_tokens(c);
            out.extend(crate::model_core::respan(
                quote!(
                    #[allow(clippy::assertions_on_constants)]
                    const _: () = ::core::assert!(#nullable, #message);
                ),
                *span,
            ));
        }
    }
    out
}

/// One named object of the model, for [`names`].
struct Named<'a> {
    name: &'a str,
    explicit: bool,
    what: String,
    span: Span,
    /// An index, or a unique constraint and its index: a relation in the
    /// table's schema.
    relation: bool,
    /// A constraint: a foreign key, a CHECK or a unique constraint.
    constraint: bool,
}

/// R-0329, R-0330: a name two of the model's objects share, or one of them
/// shares with what Postgres already holds for the table.
fn names(
    def: &ModelDef,
    indexes: &[IndexDef],
    dup: &[bool],
    fks: &[FkDef],
    checks: &[CheckDef],
    errors: &mut Errors,
) {
    let mut all: Vec<Named<'_>> = Vec::new();
    for (ix, _) in indexes.iter().zip(dup).filter(|(_, d)| !**d) {
        all.push(Named {
            name: &ix.name,
            explicit: ix.explicit,
            what: ix.what.clone(),
            span: ix.span,
            relation: true,
            constraint: ix.is_constraint(),
        });
    }
    for fk in fks {
        all.push(Named {
            name: &fk.name,
            explicit: fk.explicit,
            what: fk.what.clone(),
            span: fk.span,
            relation: false,
            constraint: true,
        });
    }
    for c in checks {
        all.push(Named {
            name: &c.name,
            explicit: c.explicit,
            what: c.what.clone(),
            span: c.span,
            relation: false,
            constraint: true,
        });
    }
    let taken = taken(def);
    for (i, n) in all.iter().enumerate() {
        let name = n.name;
        if let Some(Taken { what: held, .. }) = taken.iter().find(|t| {
            t.name == name && ((n.relation && t.relation) || (n.constraint && t.constraint))
        }) {
            errors.push(syn::Error::new(
                n.span,
                format!(
                    "{} is named `{name}`, which Postgres already gives {held}, so it would \
                     refuse the table: give it another name",
                    n.what
                ),
            ));
            continue;
        }
        let Some(other) = all[..i].iter().find(|o| o.name == name) else {
            continue;
        };
        let (what, other_what) = (&n.what, &other.what);
        let message = if n.explicit || other.explicit {
            format!(
                "the name `{name}` is used twice in this model, by {other_what} and by {what}: \
                 give one another name"
            )
        } else if what.starts_with("`checks(") || other_what.starts_with("`checks(") {
            format!(
                "{what} and {other_what} both get the name `{name}`: give the `checks(..)` \
                 entry another name"
            )
        } else {
            format!(
                "{what} and {other_what} both get the generated name `{name}`: give one an \
                 explicit `name`, as in `index(.., name = \"..\")`"
            )
        };
        errors.push(syn::Error::new(n.span, message));
    }
}

/// `Product::UK.<name>`'s name for a unique key, which must be a Rust
/// identifier, used once.
fn uk_ident(part: &str) -> Option<Ident> {
    syn::parse_str::<Ident>(part)
        .ok()
        .or_else(|| syn::parse_str::<Ident>(&format!("r#{part}")).ok())
}

/// The unique keys an upsert can target: unique and not deferrable (R-0307).
fn upsert_keys(indexes: &[IndexDef]) -> impl Iterator<Item = &IndexDef> {
    indexes.iter().filter(|ix| ix.unique && ix.defer.is_none())
}

/// `UK`'s name for the primary key, one column or several (step 06's
/// question, option (b)).
const PKEY: &str = "pkey";

/// Each upsert key's `UK` name is a Rust name, used once; with a primary
/// key, `UK.pkey` is taken.
fn keys(def: &ModelDef, indexes: &[IndexDef], errors: &mut Errors) {
    let mut seen: Vec<(String, &str)> = Vec::new();
    if def.cols.iter().any(|c| c.pk) {
        seen.push((PKEY.to_owned(), "the primary key"));
    }
    for ix in upsert_keys(indexes) {
        match uk_ident(&ix.part) {
            None => errors.push(syn::Error::new(
                ix.span,
                format!(
                    "{} is the unique key `UK.{}`, which isn't a Rust name: give it a `name` that \
                     is one",
                    ix.what, ix.part
                ),
            )),
            Some(id) => {
                let id = id.to_string();
                if let Some((_, other)) = seen.iter().find(|(s, _)| *s == id) {
                    errors.push(syn::Error::new(
                        ix.span,
                        format!(
                            "{} and {other} are both the unique key `UK.{}`: give one a `name`",
                            ix.what, ix.part
                        ),
                    ));
                } else {
                    seen.push((id, &ix.what));
                }
            }
        }
    }
}

/// The model's metadata from this feature, for `model_core` (R-0223): empty
/// when the feature's options have errors, which its `expand` reports.
#[derive(Default)]
pub(crate) struct SchemaMeta {
    pub(crate) indexes: Vec<TokenStream>,
    pub(crate) constraints: Vec<TokenStream>,
    pub(crate) index_names: Vec<String>,
    pub(crate) extensions: Vec<String>,
    pub(crate) storage: Option<String>,
}

/// `Model::__UNIQUES` (R-0434): each unique constraint's and unique index's
/// name, the primary key's first, with the fields of its columns, none for an
/// expression, so a `23505` names its field in every build, not only
/// `morm-mgr`'s. Empty when the feature's options have errors, which its
/// `expand` reports.
pub(crate) fn uniques(ir: &StructIr, def: &ModelDef) -> TokenStream {
    let field = |col: &str| {
        def.cols
            .iter()
            .find(|c| c.name == col)
            .map(|c| c.path.clone())
    };
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let pk: Vec<String> = def
        .cols
        .iter()
        .filter(|c| c.pk)
        .map(|c| c.path.clone())
        .collect();
    if !pk.is_empty() {
        out.push((pg_object_name(&def.table, None, PKEY), pk));
    }
    if let Ok(sd) = parse(ir, def) {
        for ix in sd.indexes.iter().filter(|ix| ix.unique) {
            let fields = if ix.expr.is_some() {
                Vec::new()
            } else {
                ix.cols.iter().filter_map(|c| field(&c.name)).collect()
            };
            out.push((ix.name.clone(), fields));
        }
    }
    let entries = out
        .iter()
        .map(|(name, fields)| quote!((#name, &[#(#fields),*])));
    quote!(&[#(#entries),*])
}

pub(crate) fn meta(ir: &StructIr, def: &ModelDef) -> SchemaMeta {
    match parse(ir, def) {
        Ok(sd) => schema_meta(ir, def, &sd),
        Err(_) => SchemaMeta::default(),
    }
}

/// Each constraint this feature adds, as a `ConstraintMeta` const
/// expression: unique constraints, foreign keys, then CHECKs.
fn constraint_tokens(ir: &StructIr, def: &ModelDef, sd: &SchemaDef) -> Vec<TokenStream> {
    let meta = quote!(::morm::__private::meta);
    let mut out = Vec::new();
    for ix in sd.indexes.iter().filter(|ix| ix.is_constraint()) {
        let (name, definition) = (&ix.name, ix.constraint_sql());
        out.push(quote!(#meta::ConstraintMeta {
            name: #name,
            kind: #meta::ConstraintKind::Unique,
            definition: #definition,
        }));
    }
    let ident = &ir.ident;
    for fk in &sd.fks {
        let col = &def.cols[fk.col];
        let head = format!("FOREIGN KEY ({}) REFERENCES ", quote_ident(&col.name));
        let mut tail = String::new();
        if let Some(a) = &fk.on_delete {
            tail.push_str(&format!(" ON DELETE {}", a.to_uppercase()));
        }
        if let Some(a) = &fk.on_update {
            tail.push_str(&format!(" ON UPDATE {}", a.to_uppercase()));
        }
        if let Some(d) = fk.defer {
            tail.push_str(d.sql());
        }
        let name = &fk.name;
        let _ = ident;
        let (table, column, _) = fk_parts(fk);
        out.push(quote!({
            const PARTS: &[&str] = &[
                #head,
                #table,
                " (\"",
                #column,
                "\")",
                #tail,
            ];
            const LEN: usize = ::morm::__private::join_len(PARTS);
            const BYTES: &[u8] = &::morm::__private::join::<LEN>(PARTS);
            #meta::ConstraintMeta {
                name: #name,
                kind: #meta::ConstraintKind::ForeignKey,
                definition: ::morm::__private::utf8(BYTES),
            }
        }));
    }
    for c in &sd.checks {
        let (name, definition) = (&c.name, format!("CHECK ({})", c.sql));
        out.push(quote!(#meta::ConstraintMeta {
            name: #name,
            kind: #meta::ConstraintKind::Check,
            definition: #definition,
        }));
    }
    out
}

fn schema_meta(ir: &StructIr, def: &ModelDef, sd: &SchemaDef) -> SchemaMeta {
    let meta = quote!(::morm::__private::meta);
    let opt = |s: Option<String>| match s {
        Some(s) => quote!(::core::option::Option::Some(#s)),
        None => quote!(::core::option::Option::None),
    };
    let indexes = sd
        .indexes
        .iter()
        .filter(|ix| !ix.is_constraint())
        .map(|ix| {
            let (name, key, unique, method) = (&ix.name, ix.key_sql(true), ix.unique, &ix.using);
            let predicate = opt(ix.filter.clone());
            let include = opt(ix.include_sql());
            let nnd = ix.nulls_not_distinct;
            quote!(#meta::IndexMeta {
                name: #name,
                key: #key,
                unique: #unique,
                method: #method,
                predicate: #predicate,
                include: #include,
                nulls_not_distinct: #nnd,
            })
        })
        .collect();
    SchemaMeta {
        indexes,
        constraints: constraint_tokens(ir, def, sd),
        index_names: sd
            .indexes
            .iter()
            .filter(|ix| !ix.is_constraint())
            .map(|ix| ix.name.clone())
            .collect(),
        extensions: sd.extensions.clone(),
        storage: sd.storage.clone(),
    }
}

/// Appends the feature's items: the foreign keys' compile-time checks,
/// `Product::UK`, the `UniqueKey` impls, and the check that no two
/// constraints share a name.
fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    // `model_core` reports the model's own errors.
    let Ok(def) = parse_model(ir) else {
        return Ok(());
    };
    let sd = parse(ir, &def)?;
    let ident = &ir.ident;
    let vis = &ir.vis;

    // Postgres 18's NOT NULL names, where nullability is the compiler's.
    out.extend(not_null_names(&def, &sd));

    // Each read column's SQL type, on its marker, for foreign keys that
    // point to it (R-0167, R-0224).
    let markers_mod = format_ident!("__morm_{}", ident);
    for c in def.cols.iter().filter(|c| c.read() && c.flat.is_none()) {
        let (m, sql) = (&c.member, column_sql_tokens(c));
        out.extend(quote!(
            impl ::morm::__private::ColumnSql for #markers_mod::#m {
                const SQL: &'static str = #sql;
            }
        ));
    }

    // Foreign keys: the target is a unique key of its model, with the
    // column's SQL type as Postgres's catalog names it (R-0167, R-0224), and
    // `set null` needs a nullable column. A base's foreign key was checked
    // to be a unique key where the base is written.
    for fk in &sd.fks {
        let col = &def.cols[fk.col];
        let (target, field) = (&fk.target, &fk.field);
        let tname = quote!(#target).to_string().replace(' ', "");
        let message = format!(
            "foreign key `{}` -> `{tname}::{field}`: the two columns' SQL types differ, and a \
             foreign key's column must have its target's type. If one column's `sql` is a \
             domain over the other's type, name that type with `sql_base = \"..\"` beside it",
            col.path
        );
        let own = column_sql_tokens(col);
        let (_, _, theirs) = fk_parts(fk);
        let mut check = quote!(
            const _: () = ::core::assert!(
                ::morm::__private::same_column_type(#own, #theirs),
                #message
            );
        );
        if fk.via.is_none() {
            check.extend(quote!(
                const _: fn() = || {
                    fn unique_key<M, K: ::morm::UniqueKey<M>>(_: &K) {}
                    unique_key::<#target, _>(&<#target>::F.#field);
                };
            ));
        }
        out.extend(crate::model_core::respan(check, fk.span));
        let nullable = nullable_tokens(col);
        let has_default = col.default.is_some();
        for (k, a) in [("on_delete", &fk.on_delete), ("on_update", &fk.on_update)] {
            let message = match a.as_deref() {
                Some("set null") => format!(
                    "`{k} = \"set null\"` on `{}` needs a nullable column: make the field an \
                     `Option`",
                    col.path
                ),
                Some("set default") => format!(
                    "`{k} = \"set default\"` on `{}` needs a `default`, or a nullable column",
                    col.path
                ),
                _ => continue,
            };
            let ok = if a.as_deref() == Some("set null") {
                quote!(#nullable)
            } else {
                quote!(#has_default || #nullable)
            };
            out.extend(crate::model_core::respan(
                quote!(
                    #[allow(clippy::assertions_on_constants)]
                    const _: () = ::core::assert!(#ok, #message);
                ),
                fk.span,
            ));
        }
    }

    // Product::UK and the unique columns' UniqueKey impls (R-0221, proof 8).
    let uk_mod = format_ident!("__morm_uk_{}", ident);
    let keys_ty = format_ident!("__{}Keys", ident);
    let mut names = Vec::new();
    let mut impls = Vec::new();
    let mut columns_done: Vec<String> = Vec::new();
    for ix in upsert_keys(&sd.indexes) {
        let Some(name) = uk_ident(&ix.part) else {
            continue;
        };
        let conflict = ix.conflict();
        impls.push(quote!(
            impl ::morm::UniqueKey<#ident> for ::morm::Key<#ident, #uk_mod::#name> {
                const CONFLICT: &'static str = #conflict;
            }
        ));
        if ix.expr.is_none() && ix.filter.is_none() && ix.cols.len() == 1 {
            columns_done.push(ix.cols[0].name.clone());
            if let Some(c) = def.cols.iter().find(|c| c.name == ix.cols[0].name)
                && c.read()
                && c.flat.is_none()
                && columns_done.iter().filter(|n| **n == c.name).count() == 1
            {
                impls.push(column_key(ident, &markers_mod, c, &conflict));
            }
        }
        names.push(name);
    }
    // A one-column primary key is a unique column too.
    let pk: Vec<&ColDef> = def.cols.iter().filter(|c| c.pk).collect();
    if let [c] = pk.as_slice()
        && c.read()
        && c.flat.is_none()
        && !columns_done.contains(&c.name)
    {
        let conflict = format!("({})", quote_ident(&c.name));
        impls.push(column_key(ident, &markers_mod, c, &conflict));
    }
    // Every primary key, one column or several, is `UK.pkey` (step 06's
    // question, option (b)).
    if !pk.is_empty() {
        let name = format_ident!("{}", PKEY);
        let conflict = format!(
            "({})",
            pk.iter()
                .map(|c| quote_ident(&c.name))
                .collect::<Vec<_>>()
                .join(", ")
        );
        impls.push(quote!(
            impl ::morm::UniqueKey<#ident> for ::morm::Key<#ident, #uk_mod::#name> {
                const CONFLICT: &'static str = #conflict;
            }
        ));
        names.insert(0, name);
    }
    out.extend(quote!(
        #[doc(hidden)]
        #[allow(non_snake_case, non_camel_case_types)]
        #vis mod #uk_mod {
            #(
                /// The marker type of one unique key in `UK`.
                #[derive(Clone, Copy, Debug)]
                pub struct #names;
            )*
        }

        /// The model's unique keys, as `UK` holds them.
        #[doc(hidden)]
        #[allow(non_snake_case, non_camel_case_types)]
        #[derive(Clone, Copy, Debug)]
        #vis struct #keys_ty {
            #(pub #names: ::morm::Key<#ident, #uk_mod::#names>,)*
        }

        impl #ident {
            /// The model's unique keys, for `upsert` targets: `pkey`, the
            /// primary key, and one per unique constraint and unique index
            /// that isn't deferrable.
            pub const UK: #keys_ty = #keys_ty { #(#names: ::morm::Key::new(),)* };
        }

        #(#impls)*
    ));

    // R-0329, S5-19, S9-7: every constraint name, the CHECKs other features
    // generate included, is used once, in every build, not only morm-mgr's.
    let feature = crate::expand::constraints(&def);
    let own = constraint_tokens(ir, &def, &sd);
    let index_names: Vec<String> = sd
        .indexes
        .iter()
        .filter(|ix| !ix.is_constraint())
        .map(|ix| ix.name.clone())
        .collect();
    let rust_name = ident.to_string();
    let meta = quote!(::morm::__private::meta);
    out.extend(quote!(
        const _: () = {
            const ALL: &[::core::option::Option<#meta::ConstraintMeta>] =
                &[#(#feature,)* #(::core::option::Option::Some(#own)),*];
            const N: usize = ::morm::__private::count_checks(ALL);
            const RAW: [#meta::ConstraintMeta; N] = ::morm::__private::checks::<N>(ALL);
            ::morm::__private::no_shared_name(#rust_name, &RAW, &[#(#index_names),*]);
        };
    ));
    Ok(())
}

/// `UniqueKey` on a unique column's `Column` type.
fn column_key(ident: &Ident, markers_mod: &Ident, c: &ColDef, conflict: &str) -> TokenStream {
    let (ty, m) = (&c.emit_ty, &c.member);
    quote!(
        impl ::morm::UniqueKey<#ident> for ::morm::Column<#ident, #ty, #markers_mod::#m> {
            const CONFLICT: &'static str = #conflict;
        }
    )
}
