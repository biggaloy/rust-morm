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
use crate::ir::{Kind, StructIr, key};
use crate::model_core::{
    ColDef, Errors, ItemDef, ModelDef, Sql, bare, column_list, column_value, default_value, flag,
    parse, text,
};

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
/// 08's.
const VIEW_KEYS: &[&str] = &["read_hide", "write_hide", "fields", "input", "patch"];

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
}

/// `#[col(secret)]` on `c`.
fn secret(c: &ColDef) -> bool {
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
                     `fields`, `input` and `patch`",
                    Kind::View.attribute()
                ),
            ));
        }
    }
    if !ok {
        return None;
    }
    let args = &view.args;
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
    })
}

/// R-0243: `input` and `patch` can't list a column the client mustn't set.
/// A flattened set has no `Deserialize`, so they can't list one either.
fn check_input(def: &ModelDef, k: &str, names: &[String], span: Span, errors: &mut Errors) {
    for name in names {
        let Some(item) = def.items.iter().find(|i| item_name(def, **i) == *name) else {
            continue;
        };
        match *item {
            ItemDef::Col(i) => {
                if let Some(why) = protected(&def.cols[i]) {
                    errors.push(syn::Error::new(
                        span,
                        format!(
                            "`{k}` lists `{name}`, {why}, which a request body must not set: \
                             `input` and `patch` can't list a primary key, identity, \
                             generated, `expr`, `version`, `auto_now` or `deprecated` \
                             column, or `created_at` or `updated_at`"
                        ),
                    ));
                }
            }
            ItemDef::Flat(_) => errors.push(syn::Error::new(
                span,
                format!(
                    "`{k}` lists `{name}`, a flattened `#[morm::columns]` set, which has no \
                     `Deserialize`: an `input` or `patch` view can't list one"
                ),
            )),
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
    /// `WriteOnly` and `Patch`.
    value_ty: TokenStream,
    /// What a deprecated field is filled with when parsed: it isn't read.
    default: Option<TokenStream>,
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
                    value_ty: c.emit_ty.to_token_stream(),
                    default: c.deprecated.then(|| default_value(c)),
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
                }
            }
        })
        .collect()
}

/// `Debug` (R-0260, R-0230) and `Serialize` (R-0175, R-0229, R-0758) for
/// `ident`.
fn debug_and_serialize(ident: &Ident, fields: &[Out<'_>]) -> TokenStream {
    let rust_name = ident.to_string();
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
                    #plain #(#patches)*,
                )?;
                #(#serialize_fields)*
                #ser::end(s)
            }
        }
    )
}

/// `Deserialize` for `ident`: only its non-deprecated fields are taken, an
/// unknown or repeated one is refused (R-0242), a missing `Option` is
/// `None` and a missing `Patch` is `Missing` (R-0249).
fn deserialize(ident: &Ident, fields: &[Out<'_>]) -> TokenStream {
    let rust_name = ident.to_string();
    let de = quote!(::morm::__private::serde::de);
    let taken: Vec<&Out<'_>> = fields.iter().filter(|o| !o.deprecated).collect();
    let names: Vec<String> = taken.iter().map(|o| bare(o.ident)).collect();
    let vars: Vec<Ident> = (0..taken.len())
        .map(|i| format_ident!("__f{}", i))
        .collect();
    let tys: Vec<&TokenStream> = taken.iter().map(|o| &o.value_ty).collect();
    let arms = taken.iter().enumerate().map(|(i, o)| {
        let (var, ty, name) = (&vars[i], &o.value_ty, bare(o.ident));
        quote!(
            #i => {
                if #var.is_some() {
                    return ::core::result::Result::Err(
                        <__A::Error as #de::Error>::duplicate_field(#name),
                    );
                }
                #var = ::core::option::Option::Some(#de::MapAccess::next_value::<#ty>(&mut map)?);
            }
        )
    });
    let mut k = 0;
    let values = fields.iter().map(|o| {
        let f = o.ident;
        if let Some(default) = &o.default {
            return quote!(#f: #default);
        }
        let (var, ty, name) = (&vars[k], &o.value_ty, bare(o.ident));
        k += 1;
        let required = quote!(match #var {
            ::core::option::Option::Some(v) => v,
            ::core::option::Option::None => {
                ::morm::__private::missing_field::<#ty, __A::Error>(#name)?
            }
        });
        let value = match o.slot {
            Slot::Plain => required,
            Slot::WriteOnly => quote!(::morm::WriteOnly::new(#required)),
            Slot::Patch => quote!(match #var {
                ::core::option::Option::Some(v) => ::morm::Patch::Set(v),
                ::core::option::Option::None => ::morm::Patch::Missing,
            }),
            Slot::PatchWriteOnly => quote!(match #var {
                ::core::option::Option::Some(v) => ::morm::Patch::Set(::morm::WriteOnly::new(v)),
                ::core::option::Option::None => ::morm::Patch::Missing,
            }),
        };
        quote!(#f: #value)
    });
    let values: Vec<TokenStream> = values.collect();
    quote!(
        impl<'de> ::morm::__private::serde::Deserialize<'de> for #ident {
            fn deserialize<__D: ::morm::__private::serde::Deserializer<'de>>(
                deserializer: __D,
            ) -> ::core::result::Result<Self, __D::Error> {
                const FIELDS: &[&str] = &[#(#names),*];
                struct __Visitor;
                impl<'de> #de::Visitor<'de> for __Visitor {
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
                        ::core::result::Result::Ok(#ident { #(#values,)* })
                    }
                }
                ::morm::__private::serde::Deserializer::deserialize_struct(
                    deserializer,
                    #rust_name,
                    FIELDS,
                    __Visitor,
                )
            }
        }
    )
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
        for flat in &def.flats {
            errors.push(syn::Error::new_spanned(
                &flat.field,
                "`#[model(deserialize)]` can't take a flattened `#[morm::columns]` set, which \
                 has no `Deserialize`",
            ));
        }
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
        let ty = match f.item {
            ItemDef::Col(i) => def.cols[i].emit_ty.to_token_stream(),
            ItemDef::Flat(j) => def.flats[j].path.to_token_stream(),
        };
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
        quote!(#by #set)
    });
    let mut select = Sql::default();
    column_list(&mut select, read_cols.iter().map(|&i| &def.cols[i]));
    let select = select.tokens();

    // The readers: each read field through the model's reader; a write-only
    // one unread, a patch one `Set`.
    let reads = |how: &dyn Fn(usize, &ColDef) -> TokenStream, family: bool| {
        let read = |i: usize| {
            let c = &def.cols[i];
            match position(i) {
                Some(at) => {
                    let at = how(at, c);
                    crate::expand::read(c, &c.emit_ty.to_token_stream(), &at, family)
                }
                None => default_value(c),
            }
        };
        v.fields
            .iter()
            .map(|f| {
                let name = item_ident(def, f.item);
                let value = match (f.slot, f.item) {
                    (Slot::WriteOnly, _) => quote!(::morm::WriteOnly::__unread()),
                    (Slot::PatchWriteOnly, _) => quote!(::morm::Patch::Missing),
                    (Slot::Plain, ItemDef::Col(i)) => read(i),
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
    let row = quote!(::morm::__private::tokio_postgres::Row);

    let pk: Vec<&ColDef> = def.cols.iter().filter(|c| c.pk).collect();
    let pk_ty = match pk.as_slice() {
        [] => quote!(()),
        [one] => one.emit_ty.to_token_stream(),
        many => {
            let tys = many.iter().map(|c| &c.emit_ty);
            quote!((#(#tys,)*))
        }
    };
    let has_pk = (!pk.is_empty()).then(|| quote!(impl ::morm::HasPk for #ident {}));
    let table = def.qualified();

    // R-0233: From<Model> for the view, and nothing the other way.
    let from_fields = v.fields.iter().map(|f| {
        let name = item_ident(def, f.item);
        let value = match f.slot {
            Slot::Plain => quote!(m.#name),
            Slot::WriteOnly => quote!(::morm::WriteOnly::new(m.#name)),
            Slot::Patch => quote!(::morm::Patch::Set(m.#name)),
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
            type Global = ();
            type Scoped = ();
            const TABLE: &'static str = #table;
            const SELECT: &'static str = #ident::SELECT;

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
        }

        #has_pk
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
    errors.finish()?;
    for v in &views {
        items.extend(view_items(ir, &def, v));
    }
    out.extend(items);
    Ok(())
}
