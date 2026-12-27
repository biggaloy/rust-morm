//! Step 07: views, input, patch and secret.
//!
//! - A model's `Debug` and `Serialize`, and with `#[model(deserialize)]` its
//!   `Deserialize`: a `#[col(secret)]` field prints as `***` and is never
//!   serialized (R-0258 to R-0262, R-0175, R-0157, R-0245).
//! - A derived `Debug`, `Serialize` or `Deserialize` on a model is refused
//!   (R-0262, R-0754).
//! - Each `#[view(..)]` on the model's struct: a sibling struct with only
//!   that view's fields, its own `F`, `SELECT`, decoders, `Debug`,
//!   `Serialize`, `From<Model>`, and for an `input` or `patch` view its
//!   `Deserialize` (proof 1, R-0226 to R-0251).
//!
//! An attribute macro can't read another struct's fields, so views are
//! declared on the full model, and `#[model]` writes them out.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, Ident, Meta, Token, Visibility};

use crate::expand::{Feature, no_constraints};
use crate::groups::{Groups, Name};
use crate::ir::{Kind, StructIr, key};
use crate::model_core::{
    ColDef, Errors, ItemDef, ModelDef, Sql, Wrapper, bare, column_list, column_value,
    default_value, flag, parse, text,
};
use crate::sql_type::is_bytea;

/// The feature's entry in [`crate::expand::FEATURES`].
pub(crate) const FEATURE: Feature = Feature {
    name: "views",
    kinds: &[Kind::Model],
    args: &["deserialize"],
    col: &["secret"],
    expand,
    constraints: no_constraints,
    reader: None,
};

/// The keys `#[view(..)]` takes after the view's name. `groups` is step
/// 08's (R-0275).
const VIEW_KEYS: &[&str] = &[
    "read_hide",
    "write_hide",
    "fields",
    "input",
    "patch",
    "groups",
];

/// The column names `input` and `patch` can't list, whatever their options
/// (R-0243).
const SET_BY_THE_DATABASE: &[&str] = &["created_at", "updated_at"];

/// How a view's field holds its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// As the model does.
    Plain,
    /// `WriteOnly<T>`: written, never read (R-0230, R-0244).
    WriteOnly,
    /// `Patch<T>` (R-0247).
    Patch,
    /// `Patch<WriteOnly<T>>`: a `secret` field of a `patch` view (R-0244).
    PatchWriteOnly,
}

impl Slot {
    /// Whether the field's column is read, so it's in `F` and `SELECT`.
    fn read(self) -> bool {
        matches!(self, Slot::Plain | Slot::Patch)
    }
}

/// What a view lists.
enum Shape {
    /// `read_hide` and `write_hide`, either or both, or neither: every field
    /// but those hidden from both.
    Hide {
        read: Vec<String>,
        write: Vec<String>,
    },
    /// `fields`: an allow-list for reads (R-0240).
    Fields(Vec<String>),
    /// `input`: an allow-list for request bodies (R-0241).
    Input(Vec<String>),
    /// `patch`: an allow-list for partial updates (R-0247).
    Patch(Vec<String>),
}

/// One `#[view(..)]`: `#[view(pub User, read_hide = "password")]`.
struct ViewHead {
    vis: Visibility,
    ident: Ident,
    args: Punctuated<Meta, Token![,]>,
}

impl Parse for ViewHead {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let vis = input.parse()?;
        let ident = input.parse()?;
        let args = if input.is_empty() {
            Punctuated::new()
        } else {
            input.parse::<Token![,]>()?;
            Punctuated::parse_terminated(input)?
        };
        Ok(ViewHead { vis, ident, args })
    }
}

/// One field of a view: the model's field and how the view holds it.
#[derive(Clone, Copy)]
struct ViewField {
    item: ItemDef,
    slot: Slot,
    /// Whether its column takes `.set()` through the view: not when
    /// `write_hide` hides it.
    settable: bool,
}

/// One view, its options read.
struct ViewDef {
    /// The view, as an `#[view]` IR: its name, visibility and arguments.
    ir: StructIr,
    /// Its fields, in order.
    fields: Vec<ViewField>,
    /// Whether it parses request bodies: `input` or `patch`.
    parses: bool,
    /// A `groups` view's groups (R-0275), else empty.
    groups: Vec<Name>,
}

/// `#[col(secret)]` on `c`.
pub(crate) fn secret(c: &ColDef) -> bool {
    flag(&c.metas, "secret").unwrap_or(false)
}

/// A field's name as Rust and JSON write it, without `r#`.
fn item_name(def: &ModelDef, item: ItemDef) -> String {
    bare(item_ident(def, item))
}

fn item_ident(def: &ModelDef, item: ItemDef) -> &Ident {
    match item {
        ItemDef::Col(i) => &def.cols[i].field,
        ItemDef::Flat(j) => &def.flats[j].field,
    }
}

/// A list of fields, `"id, name, email"`, each checked to be the model's.
fn list(
    ir: &StructIr,
    def: &ModelDef,
    args: &[Meta],
    k: &str,
    errors: &mut Errors,
) -> Option<(Vec<String>, Span)> {
    let (text, span) = errors.check(text(args, k)).flatten()?;
    let mut names: Vec<String> = Vec::new();
    for name in text.split(',').map(str::trim) {
        if name.is_empty() {
            errors.push(syn::Error::new(
                span,
                format!("`{k}` lists the model's fields, separated by commas, as in `{k} = \"name, email\"`"),
            ));
            return None;
        }
        if names.iter().any(|n| n == name) {
            errors.push(syn::Error::new(span, format!("`{k}` lists `{name}` twice")));
            continue;
        }
        if !def.items.iter().any(|i| item_name(def, *i) == name) {
            let all: Vec<String> = def.items.iter().map(|i| item_name(def, *i)).collect();
            errors.push(syn::Error::new(
                span,
                format!(
                    "`{k}` names `{name}`, which isn't a field of `{}`: its fields are {}",
                    ir.ident,
                    all.iter()
                        .map(|n| format!("`{n}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
            continue;
        }
        names.push(name.to_owned());
    }
    Some((names, span))
}

/// Why `input` and `patch` can't list `c`, if they can't (R-0243).
fn protected(c: &ColDef) -> Option<&'static str> {
    if c.pk {
        Some("the primary key")
    } else if c.identity {
        Some("an identity column")
    } else if c.generated.is_some() {
        Some("a generated column")
    } else if c.expr.is_some() {
        Some("an `expr` column")
    } else if c
        .metas
        .iter()
        .any(|m| key(m).is_some_and(|k| k == "version"))
    {
        Some("the `version` column")
    } else if c.auto_now {
        Some("an `auto_now` column")
    } else if c.deprecated {
        Some("a `deprecated` column")
    } else if SET_BY_THE_DATABASE.contains(&c.name.as_str()) {
        Some("a column Postgres keeps")
    } else {
        None
    }
}

/// Reads one `#[view(..)]`.
fn view(ir: &StructIr, def: &ModelDef, attr: &Attribute, errors: &mut Errors) -> Option<ViewDef> {
    let head: ViewHead = match attr.parse_args() {
        Ok(h) => h,
        Err(e) => {
            errors.push(syn::Error::new(
                e.span(),
                format!(
                    "{e}: `#[view]` takes the view's visibility and name first, then its \
                     options, as in `#[view(pub User, read_hide = \"password\")]`"
                ),
            ));
            return None;
        }
    };
    let view = StructIr {
        kind: Kind::View,
        args: head.args.into_iter().collect(),
        attrs: Vec::new(),
        views: Vec::new(),
        vis: head.vis,
        ident: head.ident,
        generics: syn::Generics::default(),
        fields: Vec::new(),
    };
    let mut ok = true;
    for meta in &view.args {
        if !key(meta).is_some_and(|k| VIEW_KEYS.iter().any(|v| k == v)) {
            ok = false;
            errors.push(syn::Error::new_spanned(
                meta,
                format!(
                    "{} doesn't take this argument: it takes `read_hide`, `write_hide`, \
                     `fields`, `input`, `patch` and `groups`",
                    Kind::View.attribute()
                ),
            ));
        }
    }
    if !ok {
        return None;
    }
    let args = &view.args;
    if args.iter().any(|m| m.path().is_ident("groups")) {
        return group_view(ir, def, view, errors);
    }
    let read = list(ir, def, args, "read_hide", errors);
    let write = list(ir, def, args, "write_hide", errors);
    let allow = ["fields", "input", "patch"]
        .into_iter()
        .filter_map(|k| list(ir, def, args, k, errors).map(|l| (k, l)))
        .collect::<Vec<_>>();
    let shape = match (allow.as_slice(), &read, &write) {
        ([], _, _) => Shape::Hide {
            read: read.map(|(l, _)| l).unwrap_or_default(),
            write: write.map(|(l, _)| l).unwrap_or_default(),
        },
        ([(k, (names, span))], None, None) => match *k {
            "fields" => Shape::Fields(names.clone()),
            "input" => {
                check_input(def, k, names, *span, errors);
                Shape::Input(names.clone())
            }
            _ => {
                check_input(def, k, names, *span, errors);
                Shape::Patch(names.clone())
            }
        },
        _ => {
            errors.push(syn::Error::new_spanned(
                &view.ident,
                "a view takes one of `fields`, `input` and `patch`, or `read_hide` and \
                 `write_hide`: an allow-list and a hide list can't be mixed, and each \
                 allow-list makes a view of its own",
            ));
            return None;
        }
    };
    let find = |name: &str| {
        *def.items
            .iter()
            .find(|i| item_name(def, **i) == name)
            .expect("checked by list")
    };
    let is_secret = |item: ItemDef| matches!(item, ItemDef::Col(i) if secret(&def.cols[i]));
    let (fields, parses) = match &shape {
        Shape::Hide { read, write } => {
            let fields: Vec<ViewField> = def
                .items
                .iter()
                .filter_map(|item| {
                    let name = item_name(def, *item);
                    let (r, w) = (read.contains(&name), write.contains(&name));
                    (!(r && w)).then_some(ViewField {
                        item: *item,
                        slot: if r { Slot::WriteOnly } else { Slot::Plain },
                        settable: !w,
                    })
                })
                .collect();
            (fields, false)
        }
        Shape::Fields(names) => (
            names
                .iter()
                .map(|n| ViewField {
                    item: find(n),
                    slot: Slot::Plain,
                    settable: true,
                })
                .collect(),
            false,
        ),
        Shape::Input(names) => (
            names
                .iter()
                .map(|n| {
                    let item = find(n);
                    ViewField {
                        item,
                        slot: if is_secret(item) {
                            Slot::WriteOnly
                        } else {
                            Slot::Plain
                        },
                        settable: true,
                    }
                })
                .collect(),
            true,
        ),
        Shape::Patch(names) => (
            names
                .iter()
                .map(|n| {
                    let item = find(n);
                    ViewField {
                        item,
                        slot: if is_secret(item) {
                            Slot::PatchWriteOnly
                        } else {
                            Slot::Patch
                        },
                        settable: true,
                    }
                })
                .collect(),
            true,
        ),
    };
    if fields.is_empty() {
        errors.push(syn::Error::new_spanned(
            &view.ident,
            "this view hides every field: a view needs at least one",
        ));
        return None;
    }
    Some(ViewDef {
        ir: view,
        fields,
        parses,
        groups: Vec::new(),
    })
}

/// `#[view(pub Moderator, groups = "moderator")]`: the model's ungrouped
/// fields and those in any of the groups listed, global or scoped (R-0275).
/// It takes no other option.
fn group_view(
    ir: &StructIr,
    def: &ModelDef,
    view: StructIr,
    errors: &mut Errors,
) -> Option<ViewDef> {
    if let Some(other) = view.args.iter().find(|m| !m.path().is_ident("groups")) {
        errors.push(syn::Error::new_spanned(
            other,
            "a `groups` view takes the ungrouped fields and those groups' fields, so it takes \
             no other option",
        ));
        return None;
    }
    // The model's own groups are checked by the groups feature, which
    // reports their errors once.
    let groups = Groups::read(ir, &mut Errors::default());
    let (text, span) = errors.check(text(&view.args, "groups")).flatten()?;
    let mut names: Vec<Name> = Vec::new();
    for name in text.split(',').map(str::trim) {
        if name.is_empty() || syn::parse_str::<Ident>(name).is_err() || name.starts_with("r#") {
            errors.push(syn::Error::new(
                span,
                "`groups` lists group names, separated by commas, as in `groups = \"moderator\"`",
            ));
            return None;
        }
        if names.iter().any(|n| n.name == name) {
            errors.push(syn::Error::new(
                span,
                format!("`groups` lists `{name}` twice"),
            ));
            continue;
        }
        names.push(groups.resolve(name.to_owned(), span));
    }
    let fields: Vec<ViewField> = def
        .items
        .iter()
        .filter(|item| {
            let name = item_name(def, **item);
            groups.fields.iter().any(|(f, gs)| {
                *f == name
                    && (gs.is_empty() || gs.iter().any(|g| names.iter().any(|n| n.name == g.name)))
            })
        })
        .map(|item| ViewField {
            item: *item,
            slot: Slot::Plain,
            settable: true,
        })
        .collect();
    if fields.is_empty() {
        errors.push(syn::Error::new_spanned(
            &view.ident,
            "this view has no field: every field of the model is in a group it doesn't list",
        ));
        return None;
    }
    Some(ViewDef {
        ir: view,
        fields,
        parses: false,
        groups: names,
    })
}

/// R-0243: `input` and `patch` can't list a column the client mustn't set,
/// nor a flattened set holding one, such as a set whose column flattens to
/// `created_at`.
fn check_input(def: &ModelDef, k: &str, names: &[String], span: Span, errors: &mut Errors) {
    for name in names {
        let Some(item) = def.items.iter().find(|i| item_name(def, **i) == *name) else {
            continue;
        };
        let cols = match *item {
            ItemDef::Col(i) => i..i + 1,
            ItemDef::Flat(j) => def.flats[j].cols.clone(),
        };
        for c in &def.cols[cols] {
            if let Some(why) = protected(c) {
                let what = if c.flat.is_some() {
                    format!("whose column `{}` is {why}", c.name)
                } else {
                    why.to_owned()
                };
                errors.push(syn::Error::new(
                    span,
                    format!(
                        "`{k}` lists `{name}`, {what}, which a request body must not set: \
                         `input` and `patch` can't list a primary key, identity, \
                         generated, `expr`, `version`, `auto_now` or `deprecated` \
                         column, or `created_at` or `updated_at`"
                    ),
                ));
            }
        }
    }
}

/// The `#[derive(..)]` traits `#[model]` refuses, with why.
fn refused_derive(name: &str) -> Option<&'static str> {
    match name {
        "Debug" | "Serialize" => Some(
            "#[model] generates `Debug` and `Serialize` itself, so a `#[col(secret)]` field \
             prints as `***` and is never serialized: a derived one could expose it. \
             Remove it from the derive",
        ),
        "Deserialize" => Some(
            "a model has no `Deserialize`, so a request body can't set every column (mass \
             assignment): parse a request into a view with `input` or `patch`, or, for \
             trusted data such as a cache or a file, write `#[model(deserialize)]`",
        ),
        _ => None,
    }
}

/// R-0262, R-0754: a derived `Debug`, `Serialize` or `Deserialize` on the
/// model is a compile error naming why.
fn check_derives(ir: &StructIr, errors: &mut Errors) {
    for attr in &ir.attrs {
        if !attr.path().is_ident("derive") {
            continue;
        }
        let Ok(paths) = attr.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)
        else {
            continue;
        };
        for path in paths {
            let Some(last) = path.segments.last() else {
                continue;
            };
            if let Some(why) = refused_derive(&last.ident.to_string()) {
                errors.push(syn::Error::new_spanned(&path, why));
            }
        }
    }
}

/// One field of a struct whose `Debug`, `Serialize` and `Deserialize` this
/// module writes: the model's or a view's.
struct Out<'a> {
    ident: &'a Ident,
    slot: Slot,
    secret: bool,
    deprecated: bool,
    /// The type a body's value is parsed as: the field's own, inside
    /// `WriteOnly` and `Patch`, and a `not_null` `Option`'s inner type in a
    /// patch.
    value_ty: TokenStream,
    /// What a deprecated field is filled with when parsed: it isn't read.
    default: Option<TokenStream>,
    /// A flattened set in a `patch` view, parsed through its `SetPatch`.
    set_patch: bool,
}

/// A `patch` view's field for a `#[col(not_null)] Option<T>` column holds
/// `Patch<T>`: `null` is refused while parsing, as on any `NOT NULL` column
/// (R-0251, R-0248). The inner type, `T`, or `None` when the field isn't
/// one.
fn not_null_inner(c: &ColDef) -> Option<TokenStream> {
    if !(c.not_null && c.option && c.wrapper == Wrapper::None) {
        return None;
    }
    let ty = &c.emit_ty;
    if let syn::Type::Path(p) = ty
        && p.qself.is_none()
        && let Some(last) = p.path.segments.last()
        && last.ident == "Option"
        && let syn::PathArguments::AngleBracketed(args) = &last.arguments
        && let [syn::GenericArgument::Type(inner)] = args.args.iter().collect::<Vec<_>>()[..]
    {
        return Some(inner.to_token_stream());
    }
    Some(quote!(<#ty as ::morm::__private::NotNullOption>::Inner))
}

/// Whether a view field's slot is a patch.
fn is_patch(slot: Slot) -> bool {
    matches!(slot, Slot::Patch | Slot::PatchWriteOnly)
}

/// A view field's type inside its `Patch` or `WriteOnly`.
fn inner_ty(def: &ModelDef, f: &ViewField) -> TokenStream {
    match f.item {
        ItemDef::Col(i) => {
            let c = &def.cols[i];
            match not_null_inner(c) {
                Some(inner) if is_patch(f.slot) => inner,
                _ => c.emit_ty.to_token_stream(),
            }
        }
        ItemDef::Flat(j) => def.flats[j].path.to_token_stream(),
    }
}

/// Whether a view field is a `not_null` `Option` held as `Patch<T>`.
fn strips(def: &ModelDef, f: &ViewField) -> bool {
    is_patch(f.slot) && matches!(f.item, ItemDef::Col(i) if not_null_inner(&def.cols[i]).is_some())
}

fn outs<'a>(def: &'a ModelDef, fields: &[ViewField]) -> Vec<Out<'a>> {
    fields
        .iter()
        .map(|f| match f.item {
            ItemDef::Col(i) => {
                let c = &def.cols[i];
                Out {
                    ident: &c.field,
                    slot: f.slot,
                    secret: secret(c),
                    deprecated: c.deprecated,
                    value_ty: inner_ty(def, f),
                    default: c.deprecated.then(|| default_value(c)),
                    set_patch: false,
                }
            }
            ItemDef::Flat(j) => {
                let flat = &def.flats[j];
                Out {
                    ident: &flat.field,
                    slot: f.slot,
                    secret: false,
                    deprecated: false,
                    value_ty: flat.path.to_token_stream(),
                    default: None,
                    set_patch: is_patch(f.slot),
                }
            }
        })
        .collect()
}

/// `Debug` (R-0260, R-0230) and `Serialize` (R-0175, R-0229, R-0758) for
/// `ident`.
fn debug_and_serialize(ident: &Ident, fields: &[Out<'_>]) -> TokenStream {
    debug_and_serialize_as(&ident.to_token_stream(), &ident.to_string(), fields)
}

/// The same for the type `ty`, named `rust_name`: a view's or a model's, or
/// a view's borrowed form.
fn debug_and_serialize_as(ty: &TokenStream, rust_name: &str, fields: &[Out<'_>]) -> TokenStream {
    let debug_fields = fields.iter().map(|o| {
        let (f, name) = (o.ident, bare(o.ident));
        let value = match o.slot {
            Slot::Plain | Slot::Patch if !o.secret => quote!(&self.#f),
            Slot::PatchWriteOnly => quote!(&::morm::__private::RedactedPatch(&self.#f)),
            _ => quote!(&::morm::__private::Redacted),
        };
        quote!(.field(#name, #value))
    });
    let ser = quote!(::morm::__private::serde::ser::SerializeStruct);
    let sent: Vec<&Out<'_>> = fields
        .iter()
        .filter(|o| !o.deprecated && !o.secret && matches!(o.slot, Slot::Plain | Slot::Patch))
        .collect();
    let plain = sent.iter().filter(|o| o.slot == Slot::Plain).count();
    let patches = sent.iter().filter(|o| o.slot == Slot::Patch).map(|o| {
        let f = o.ident;
        quote!(+ usize::from(::core::matches!(self.#f, ::morm::Patch::Set(_))))
    });
    let serialize_fields = sent.iter().map(|o| {
        let (f, name) = (o.ident, bare(o.ident));
        match o.slot {
            Slot::Patch => quote!(
                if let ::morm::Patch::Set(v) = &self.#f {
                    #ser::serialize_field(&mut s, #name, v)?;
                } else {
                    #ser::skip_field(&mut s, #name)?;
                }
            ),
            _ => quote!(#ser::serialize_field(&mut s, #name, &self.#f)?;),
        }
    });
    quote!(
        impl ::core::fmt::Debug for #ty {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(#rust_name)
                    #(#debug_fields)*
                    .finish()
            }
        }

        impl ::morm::__private::serde::Serialize for #ty {
            fn serialize<S: ::morm::__private::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                let mut s = ::morm::__private::serde::Serializer::serialize_struct(
                    serializer,
                    #rust_name,
                    #plain #(#patches)*,
                )?;
                #(#serialize_fields)*
                #ser::end(s)
            }
        }
    )
}

/// What a parsed field's value becomes in the struct.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finish {
    /// The value; a missing key is `None` for an `Option`, else an error.
    Required,
    /// The value, with a missing key an error even for an `Option`: a
    /// set's field in a patch, which takes the set whole.
    Present,
    /// `Some(value)`, with a missing key an error: a set's `not_null`
    /// `Option` field in a patch (R-0251).
    SomeRequired,
    /// `WriteOnly::new(value)`.
    WriteOnly,
    /// `Set(value)`, or `Missing` for a missing key.
    Patch,
    /// `Set(WriteOnly::new(value))`, or `Missing`.
    PatchWriteOnly,
}

/// One field a generated `Deserialize` takes.
pub(crate) struct DeField {
    /// The struct's field.
    pub(crate) ident: Ident,
    /// The type its value parses as, inside `Patch`, `WriteOnly` or `Some`.
    pub(crate) store: TokenStream,
    /// Parses `store`.
    pub(crate) seed: TokenStream,
    pub(crate) finish: Finish,
}

/// How a field's value of type `store` is parsed: strictly where its own
/// `Deserialize` would change a value (`Decimal`, S7-4), and for a `secret`
/// field with an error that never echoes the value (R-0175, S7-1).
pub(crate) fn seed_for(store: &TokenStream, name: &str, secret: bool) -> TokenStream {
    let seed = quote!(::morm::__private::Body::<#store>::SEED);
    if secret {
        quote!(::morm::__private::SecretSeed(#name, #seed))
    } else {
        seed
    }
}

/// The body of a `deserialize` function for `ident`, over `deserializer`
/// of type `__D: Deserializer<'de>`: only `taken` are read, an unknown or
/// repeated field is refused (R-0242), and each `fixed` field is set to its
/// expression. `bounds` is the `where` clause, if any, that the enclosing
/// impl has too.
pub(crate) fn de_body(
    ident: &Ident,
    taken: &[DeField],
    fixed: &[(Ident, TokenStream)],
    bounds: &TokenStream,
) -> TokenStream {
    let rust_name = ident.to_string();
    let de = quote!(::morm::__private::serde::de);
    let names: Vec<String> = taken.iter().map(|o| bare(&o.ident)).collect();
    let vars: Vec<Ident> = (0..taken.len())
        .map(|i| format_ident!("__f{}", i))
        .collect();
    let tys = taken.iter().map(|o| &o.store);
    let arms = taken.iter().enumerate().map(|(i, o)| {
        let (var, seed, name) = (&vars[i], &o.seed, &names[i]);
        quote!(
            #i => {
                if #var.is_some() {
                    return ::core::result::Result::Err(
                        <__A::Error as #de::Error>::duplicate_field(#name),
                    );
                }
                #var = ::core::option::Option::Some(
                    #de::MapAccess::next_value_seed(&mut map, #seed)?,
                );
            }
        )
    });
    let values = taken.iter().enumerate().map(|(i, o)| {
        let (f, var, ty, name) = (&o.ident, &vars[i], &o.store, &names[i]);
        let required = quote!(match #var {
            ::core::option::Option::Some(v) => v,
            ::core::option::Option::None => {
                ::morm::__private::missing_field::<#ty, __A::Error>(#name)?
            }
        });
        let absent = quote!(
            return ::core::result::Result::Err(
                <__A::Error as #de::Error>::missing_field(#name),
            )
        );
        let value = match o.finish {
            Finish::Required => required,
            Finish::Present => quote!(match #var {
                ::core::option::Option::Some(v) => v,
                ::core::option::Option::None => #absent,
            }),
            Finish::SomeRequired => quote!(match #var {
                ::core::option::Option::Some(v) => ::core::option::Option::Some(v),
                ::core::option::Option::None => #absent,
            }),
            Finish::WriteOnly => quote!(::morm::WriteOnly::new(#required)),
            Finish::Patch => quote!(match #var {
                ::core::option::Option::Some(v) => ::morm::Patch::Set(v),
                ::core::option::Option::None => ::morm::Patch::Missing,
            }),
            Finish::PatchWriteOnly => quote!(match #var {
                ::core::option::Option::Some(v) => ::morm::Patch::Set(::morm::WriteOnly::new(v)),
                ::core::option::Option::None => ::morm::Patch::Missing,
            }),
        };
        quote!(#f: #value)
    });
    let fixed = fixed.iter().map(|(f, v)| quote!(#f: #v));
    quote!(
        const FIELDS: &[&str] = &[#(#names),*];
        struct __Visitor;
        impl<'de> #de::Visitor<'de> for __Visitor #bounds {
            type Value = #ident;

            fn expecting(
                &self,
                f: &mut ::core::fmt::Formatter<'_>,
            ) -> ::core::fmt::Result {
                f.write_str(::core::concat!("struct ", #rust_name))
            }

            fn visit_map<__A: #de::MapAccess<'de>>(
                self,
                mut map: __A,
            ) -> ::core::result::Result<#ident, __A::Error> {
                #[allow(unused_imports)]
                use ::morm::__private::PlainBody as _;
                #(let mut #vars: ::core::option::Option<#tys> = ::core::option::Option::None;)*
                while let ::core::option::Option::Some(i) =
                    #de::MapAccess::next_key_seed(
                        &mut map,
                        ::morm::__private::FieldSeed(FIELDS),
                    )?
                {
                    match i {
                        #(#arms)*
                        _ => {
                            #de::MapAccess::next_value::<#de::IgnoredAny>(&mut map)?;
                        }
                    }
                }
                ::core::result::Result::Ok(#ident { #(#values,)* #(#fixed,)* })
            }
        }
        ::morm::__private::serde::Deserializer::deserialize_struct(
            deserializer,
            #rust_name,
            FIELDS,
            __Visitor,
        )
    )
}

/// `impl Deserialize` for `ident`, with `body` and `bounds` as given to
/// [`de_body`].
pub(crate) fn deserialize_impl(
    ident: &Ident,
    body: &TokenStream,
    bounds: &TokenStream,
) -> TokenStream {
    quote!(
        impl<'de> ::morm::__private::serde::Deserialize<'de> for #ident #bounds {
            fn deserialize<__D: ::morm::__private::serde::Deserializer<'de>>(
                deserializer: __D,
            ) -> ::core::result::Result<Self, __D::Error> {
                #body
            }
        }
    )
}

/// `Deserialize` for a model or view `ident`: only its non-deprecated
/// fields are taken, a missing `Option` is `None` and a missing `Patch` is
/// `Missing` (R-0249); a deprecated one is filled as `Default` does.
fn deserialize(ident: &Ident, fields: &[Out<'_>]) -> TokenStream {
    let mut taken = Vec::new();
    let mut fixed = Vec::new();
    for o in fields {
        if let Some(default) = &o.default {
            fixed.push((o.ident.clone(), default.clone()));
            continue;
        }
        let name = bare(o.ident);
        let seed = if o.set_patch {
            let ty = &o.value_ty;
            quote!(::morm::__private::SetPatchSeed::<#ty>::SEED)
        } else {
            seed_for(&o.value_ty, &name, o.secret)
        };
        taken.push(DeField {
            ident: o.ident.clone(),
            store: o.value_ty.clone(),
            seed,
            finish: match o.slot {
                Slot::Plain => Finish::Required,
                Slot::WriteOnly => Finish::WriteOnly,
                Slot::Patch => Finish::Patch,
                Slot::PatchWriteOnly => Finish::PatchWriteOnly,
            },
        });
    }
    let none = TokenStream::new();
    deserialize_impl(ident, &de_body(ident, &taken, &fixed, &none), &none)
}

/// The model's own `Debug`, `Serialize` and, opted in, `Deserialize`.
fn model_items(ir: &StructIr, def: &ModelDef, errors: &mut Errors) -> TokenStream {
    let all: Vec<ViewField> = def
        .items
        .iter()
        .map(|item| ViewField {
            item: *item,
            slot: Slot::Plain,
            settable: true,
        })
        .collect();
    let fields = outs(def, &all);
    let mut out = debug_and_serialize(&ir.ident, &fields);
    // R-0157, R-0245.
    if errors.check(flag(&ir.args, "deserialize")).unwrap_or(false) {
        // A flattened set parses as a nested object, through the set's own
        // `Deserialize`.
        out.extend(deserialize(&ir.ident, &fields));
    } else {
        out.extend(no_deserialize(
            &ir.ident,
            "a model has no `Deserialize`, so a request body can't set every column (mass \
             assignment): parse a request into a view with `input` or `patch`, or, for \
             trusted data such as a cache or a file, write `#[model(deserialize)]` instead \
             of deriving or implementing it",
        ));
    }
    out
}

/// R-0241, R-0754: a const assertion that `ident` has no `Deserialize`, so
/// one derived above `#[model]`, where the macro can't see it, or written by
/// hand, is a compile error with `why`.
fn no_deserialize(ident: &Ident, why: &str) -> TokenStream {
    let message = format!("`{ident}`: {why}");
    quote!(
        const _: () = {
            #[allow(unused_imports)]
            use ::morm::__private::NoDeserialize as _;
            ::core::assert!(
                !::morm::__private::DeserializeProbe::<#ident>::DESERIALIZE,
                #message
            );
        };
    )
}

/// One view's items.
fn view_items(model: &StructIr, def: &ModelDef, v: &ViewDef) -> TokenStream {
    let ident = &v.ir.ident;
    let vis = &v.ir.vis;
    let model_ident = &model.ident;
    // Step 08: the view's group table, over its fields, with its model's
    // masks' types (written out, not through the model, which may be less
    // visible than the view), and a `groups` view's names checked against
    // `G`.
    let (global_ty, scoped_ty) = crate::groups::mask_types(model);
    let group_items = {
        let groups = Groups::read(model, &mut Errors::default());
        let names: Vec<String> = v.fields.iter().map(|f| item_name(def, f.item)).collect();
        let mut items = groups.owner_items(ident, vis, &names, true);
        if !v.groups.is_empty() {
            items.extend(groups.view_checks(&v.groups));
        }
        items
    };
    let markers_mod = format_ident!("__morm_{}", ident);
    let columns_ty = format_ident!("__{}Columns", ident);

    // The struct, each field with the model's visibility and doc comment.
    let field_of = |item: ItemDef| {
        let id = item_ident(def, item);
        model
            .fields
            .iter()
            .find(|f| f.ident == *id)
            .expect("each item is one of the struct's fields")
    };
    let struct_fields = v.fields.iter().map(|f| {
        let field = field_of(f.item);
        let (fvis, fid) = (&field.vis, &field.ident);
        let docs = field.attrs.iter().filter(|a| a.path().is_ident("doc"));
        let ty = inner_ty(def, f);
        let ty = match f.slot {
            Slot::Plain => ty,
            Slot::WriteOnly => quote!(::morm::WriteOnly<#ty>),
            Slot::Patch => quote!(::morm::Patch<#ty>),
            Slot::PatchWriteOnly => quote!(::morm::Patch<::morm::WriteOnly<#ty>>),
        };
        quote!(#(#docs)* #fvis #fid: #ty)
    });
    let doc = format!("A view of [`{model_ident}`]: the same table, with only this view's fields.");

    // The columns the view reads, in its field order: F and SELECT.
    let mut read_cols: Vec<usize> = Vec::new();
    for f in &v.fields {
        if !f.slot.read() {
            continue;
        }
        match f.item {
            ItemDef::Col(i) if def.cols[i].read() => read_cols.push(i),
            ItemDef::Col(_) => {}
            ItemDef::Flat(j) => read_cols.extend(def.flats[j].cols.clone()),
        }
    }
    let position = |i: usize| read_cols.iter().position(|c| *c == i);
    let settable = |i: usize| {
        v.fields.iter().any(|f| match f.item {
            ItemDef::Col(c) => c == i && f.settable,
            ItemDef::Flat(j) => def.flats[j].cols.contains(&i) && f.settable,
        })
    };
    let marker = |c: &ColDef| {
        let m = &c.member;
        match c.flat {
            None => quote!(#markers_mod::#m),
            Some(j) => {
                let set = &def.flats[j].field;
                quote!(#markers_mod::#set::#m)
            }
        }
    };
    let column_type = |c: &ColDef| {
        let (ty, m) = (&c.emit_ty, marker(c));
        quote!(::morm::Column<#ident, #ty, #m>)
    };
    let mut own_markers = Vec::new();
    let mut flat_markers = Vec::new();
    let mut column_fields = Vec::new();
    let mut column_values = Vec::new();
    let mut flat_columns = Vec::new();
    for f in v.fields.iter().filter(|f| f.slot.read()) {
        match f.item {
            ItemDef::Col(i) => {
                let c = &def.cols[i];
                if !c.read() {
                    continue;
                }
                own_markers.push(&c.member);
                let (name, t, value) = (&c.field, column_type(c), column_value(c));
                column_fields.push(quote!(pub #name: #t));
                column_values.push(quote!(#name: #value));
            }
            ItemDef::Flat(j) => {
                let flat = &def.flats[j];
                let set = &flat.field;
                let cols = &def.cols[flat.cols.clone()];
                let ms = cols.iter().map(|c| &c.member);
                flat_markers.push(quote!(
                    pub mod #set {
                        #(
                            /// The marker type of one column in `F`.
                            #[derive(Clone, Copy, Debug)]
                            pub struct #ms;
                        )*
                    }
                ));
                let set_ty = format_ident!("__{}Columns_{}", ident, bare(set));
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
                column_fields.push(quote!(pub #set: #set_ty));
                column_values.push(quote!(#set: #set_ty { #(#names: #values,)* }));
            }
        }
    }
    let caps = read_cols.iter().map(|&i| {
        let c = &def.cols[i];
        let m = marker(c);
        let by = c.stored().then(|| quote!(impl ::morm::cap::By for #m {}));
        let set = (c.writable() && settable(i)).then(|| {
            quote!(
                impl ::morm::cap::Set for #m {}
                impl ::morm::cap::SetExpr for #m {}
            )
        });
        let read = crate::model_types::column_read(&m, c);
        quote!(#by #set #read)
    });
    let mut select_sql = Sql::default();
    column_list(&mut select_sql, read_cols.iter().map(|&i| &def.cols[i]));
    let select = select_sql.tokens();
    // R-1309, R-0217: the view's choice of decoders and its read items.
    let decoders = crate::model_core::decoders_body(read_cols.iter().map(|&i| &def.cols[i]));
    let decoders_named =
        crate::model_core::decoders_named_body(read_cols.iter().map(|&i| &def.cols[i]));
    let items = crate::model_core::read_items(read_cols.iter().map(|&i| &def.cols[i]));
    let lookups = crate::model_core::lookups(read_cols.iter().map(|&i| &def.cols[i]));
    let order_by = crate::model_core::order_by(def);

    // The readers: each read field through the model's reader; a write-only
    // one unread, a patch one `Set`.
    let read_as =
        |i: usize, ty: &TokenStream, how: &dyn Fn(usize, &ColDef) -> TokenStream, family: bool| {
            let c = &def.cols[i];
            match position(i) {
                Some(at) => {
                    let at = how(at, c);
                    crate::expand::read(c, ty, &at, family)
                }
                None => default_value(c),
            }
        };
    let value_of = |f: &ViewField, how: &dyn Fn(usize, &ColDef) -> TokenStream, family: bool| {
        let read = |i: usize| read_as(i, &def.cols[i].emit_ty.to_token_stream(), how, family);
        match (f.slot, f.item) {
            (Slot::WriteOnly, _) => quote!(::morm::WriteOnly::__unread()),
            (Slot::PatchWriteOnly, _) => quote!(::morm::Patch::Missing),
            (Slot::Plain, ItemDef::Col(i)) => read(i),
            // A NOT NULL column always holds a value: `Set(v)`.
            (Slot::Patch, ItemDef::Col(i)) if strips(def, f) => {
                let r = read(i);
                quote!(::morm::__private::NotNullOption::into_patch(#r))
            }
            (Slot::Patch, ItemDef::Col(i)) => {
                let r = read(i);
                quote!(::morm::Patch::Set(#r))
            }
            (slot, ItemDef::Flat(j)) => {
                let flat = &def.flats[j];
                let path = &flat.path;
                let values = flat.cols.clone().map(read);
                let set = quote!(<#path>::__morm_new(#(#values),*));
                if slot == Slot::Patch {
                    quote!(::morm::Patch::Set(#set))
                } else {
                    set
                }
            }
        }
    };
    let reads = |how: &dyn Fn(usize, &ColDef) -> TokenStream, family: bool| {
        v.fields
            .iter()
            .map(|f| {
                let name = item_ident(def, f.item);
                let value = value_of(f, how, family);
                quote!(#name: #value)
            })
            .collect::<Vec<_>>()
    };
    // Step 15 (R-0398): the view's borrowed form, `<View>Ref<'r>`, as a
    // model's: each field the view reads, a read `String` column as
    // `&'r str` and a `bytea` `Vec<u8>` as `&'r [u8]` (or `Option` of
    // either); a patch field and a flattened set owned, as in the view. A
    // write-only field has no reader, so it isn't there.
    let ref_fields: Vec<&ViewField> = v.fields.iter().filter(|f| f.slot.read()).collect();
    let ref_ty = |f: &ViewField| -> TokenStream {
        if let (Slot::Plain, ItemDef::Col(i)) = (f.slot, f.item) {
            let c = &def.cols[i];
            if position(i).is_some()
                && c.flat.is_none()
                && let Some(b) =
                    crate::model_types::borrowed(&c.ty, c.sql.as_deref().is_none_or(is_bytea))
            {
                return b;
            }
        }
        let ty = inner_ty(def, f);
        match f.slot {
            Slot::Patch => quote!(::morm::Patch<#ty>),
            _ => ty,
        }
    };
    let ref_reads = |how: &dyn Fn(usize, &ColDef) -> TokenStream, family: bool| {
        ref_fields
            .iter()
            .map(|&f| {
                let name = item_ident(def, f.item);
                let value = match (f.slot, f.item) {
                    (Slot::Plain, ItemDef::Col(i)) => read_as(i, &ref_ty(f), how, family),
                    _ => value_of(f, how, family),
                };
                quote!(#name: #value)
            })
            .collect::<Vec<_>>()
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
    let row = quote!(::morm::__private::tokio_postgres::Row);
    let ref_ident = format_ident!("{}Ref", ident);
    let ref_decls = ref_fields.iter().map(|&f| {
        let field = field_of(f.item);
        let (fvis, fid) = (&field.vis, &field.ident);
        let docs = field.attrs.iter().filter(|a| a.path().is_ident("doc"));
        let ty = ref_ty(f);
        quote!(#(#docs)* #fvis #fid: #ty)
    });
    let ref_by_position = ref_reads(&|i, _| quote!(#i), false);
    let ref_by_name = ref_reads(
        &|_, c| {
            let n = &c.name;
            quote!(#n)
        },
        false,
    );
    let ref_by_decoder = ref_reads(&|i, _| quote!(decoders.slot(#i).column), true);
    let ref_doc = format!(
        "`{ident}` borrowed from a row: each `String` field read as `&'r str` and each \
         `Vec<u8>` on `bytea` as `&'r [u8]`, and `Option` of either as `Option` of the borrowed \
         form, so decoding it allocates nothing of its own; a write-only field isn't in it. \
         Read `{ident}` to keep a row past the row it came from."
    );
    let ref_owned: Vec<ViewField> = ref_fields.iter().map(|&&f| f).collect();
    let ref_outs = outs(def, &ref_owned);
    let ref_debug_serialize =
        debug_and_serialize_as(&quote!(#ref_ident<'_>), &ref_ident.to_string(), &ref_outs);

    let pk: Vec<&ColDef> = def.cols.iter().filter(|c| c.pk).collect();
    let pk_ty = match pk.as_slice() {
        [] => quote!(()),
        [one] => one.emit_ty.to_token_stream(),
        many => {
            let tys = many.iter().map(|c| &c.emit_ty);
            quote!((#(#tys,)*))
        }
    };
    let table = def.qualified();
    // R-0335: `get` on a view reads the view's columns by the model's key.
    let has_pk = (!pk.is_empty()).then(|| {
        let mut get = Sql::default();
        get.text("SELECT ")
            .append(&select_sql)
            .text(&format!(" FROM {table} WHERE "));
        crate::model_core::pk_condition(&mut get, def);
        let get = get.tokens();
        let carriers = pk.iter().map(|c| crate::model_core::key_carrier(c));
        quote!(
            impl ::morm::HasPk for #ident {
                const __GET: &'static str = #get;
                const __KEY: &'static [&'static ::morm::__private::tokio_postgres::types::Type] =
                    &[#(#carriers),*];
            }
        )
    });

    // R-0233: From<Model> for the view, and nothing the other way.
    let from_fields = v.fields.iter().map(|f| {
        let name = item_ident(def, f.item);
        // A `not_null` `Option` that's `None` is the column's default, not
        // yet written: `Missing`.
        let strip = strips(def, f);
        let value = match f.slot {
            Slot::Plain => quote!(m.#name),
            Slot::WriteOnly => quote!(::morm::WriteOnly::new(m.#name)),
            Slot::Patch if strip => quote!(::morm::__private::NotNullOption::into_patch(m.#name)),
            Slot::Patch => quote!(::morm::Patch::Set(m.#name)),
            Slot::PatchWriteOnly if strip => quote!(
                match ::morm::__private::NotNullOption::into_patch(m.#name) {
                    ::morm::Patch::Set(v) => ::morm::Patch::Set(::morm::WriteOnly::new(v)),
                    ::morm::Patch::Missing => ::morm::Patch::Missing,
                }
            ),
            Slot::PatchWriteOnly => quote!(::morm::Patch::Set(::morm::WriteOnly::new(m.#name))),
        };
        quote!(#name: #value)
    });

    let fields = outs(def, &v.fields);
    let debug_serialize = debug_and_serialize(ident, &fields);
    let deserialize = if v.parses {
        deserialize(ident, &fields)
    } else {
        no_deserialize(
            ident,
            "only a view with `input` or `patch` has `Deserialize`, which takes only the \
             fields it lists: parse a request body into one of those",
        )
    };

    quote!(
        #[doc = #doc]
        #vis struct #ident {
            #(#struct_fields,)*
        }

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

        /// The view's columns, as `F` holds them.
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Debug)]
        #vis struct #columns_ty {
            #(#column_fields,)*
        }

        #(#flat_columns)*

        impl #ident {
            /// The view's columns: typed, quoted column references.
            pub const F: #columns_ty = #columns_ty { #(#column_values,)* };
            /// The column list rows are read with, in field order.
            pub const SELECT: &'static str = #select;
        }

        impl ::core::convert::From<#model_ident> for #ident {
            fn from(m: #model_ident) -> Self {
                #ident { #(#from_fields,)* }
            }
        }

        #debug_serialize

        #deserialize

        impl ::morm::Model for #ident {
            type Pk = #pk_ty;
            type Global = #global_ty;
            type Scoped = #scoped_ty;
            const TABLE: &'static str = #table;
            const SELECT: &'static str = #ident::SELECT;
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
            const ORDER_BY: &'static str = #order_by;
            const ITEMS: &'static [(&'static str, &'static str, &'static str)] = &[#(#items),*];

            fn from_row_at(row: &#row, at: usize) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ident { #(#at_offset),* })
            }
        }

        impl #columns_ty {
            /// The view's columns under the table alias `prefix`, for a
            /// JOIN that reads two models in one row (R-0217).
            pub const fn alias(&self, prefix: &'static str) -> ::morm::Alias<#ident> {
                ::morm::Alias::new(prefix)
            }
        }

        #[doc = #ref_doc]
        #vis struct #ref_ident<'r> {
            #(#ref_decls,)*
            /// Ties the struct to the row it borrows from. Not public API.
            #[doc(hidden)]
            pub __morm_row: ::core::marker::PhantomData<&'r ()>,
        }

        impl<'r> #ref_ident<'r> {
            /// Reads a row whose columns are in `SELECT`'s order, by position.
            pub fn from_row(row: &'r #row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#ref_by_position,)*
                    __morm_row: ::core::marker::PhantomData,
                })
            }

            /// Reads a row by column name, whatever the columns' order, as
            /// a raw query's rows are read.
            pub fn from_row_named(row: &'r #row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#ref_by_name,)*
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
                    #(#ref_by_decoder,)*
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

        #ref_debug_serialize

        #has_pk

        #group_items
    )
}

/// Appends the model's `Debug`, `Serialize` and `Deserialize`, and its
/// views. A model `model_core` refuses has none: it reports why.
fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    let Ok(def) = parse(ir) else {
        return Ok(());
    };
    let mut errors = Errors::default();
    check_derives(ir, &mut errors);
    let mut items = model_items(ir, &def, &mut errors);
    let mut views: Vec<ViewDef> = Vec::new();
    for attr in &ir.views {
        let Some(v) = view(ir, &def, attr, &mut errors) else {
            continue;
        };
        if v.ir.ident == ir.ident {
            errors.push(syn::Error::new_spanned(
                &v.ir.ident,
                "a view needs a name of its own, not the model's",
            ));
            continue;
        }
        if views.iter().any(|w| w.ir.ident == v.ir.ident) {
            errors.push(syn::Error::new_spanned(
                &v.ir.ident,
                format!("two views are named `{}`", v.ir.ident),
            ));
            continue;
        }
        views.push(v);
    }
    // Each struct's borrowed form is `<name>Ref` (R-0398), so no view may
    // take that name for itself.
    let names: Vec<String> = std::iter::once(ir.ident.to_string())
        .chain(views.iter().map(|v| v.ir.ident.to_string()))
        .collect();
    for v in &views {
        let name = v.ir.ident.to_string();
        if let Some(of) = names.iter().find(|n| format!("{n}Ref") == name) {
            errors.push(syn::Error::new_spanned(
                &v.ir.ident,
                format!(
                    "a view can't be named `{name}`: that's `{of}`'s borrowed form, which \
                     `fetch_ref` reads"
                ),
            ));
        }
    }
    errors.finish()?;
    for v in &views {
        items.extend(view_items(ir, &def, v));
    }
    out.extend(items);
    Ok(())
}
