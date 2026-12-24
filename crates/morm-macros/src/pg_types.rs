//! Step 56: `#[derive(TextEnum)]`, `#[derive(PgEnum)]`, `#[derive(PgDomain)]`
//! and `#[derive(PgComposite)]`.
//!
//! Each derive writes, for its type: `morm::SqlType` (R-1233, R-1241), the
//! conversion layer's `Fits` for a field of its own type and an `Option` of
//! it, `morm::field_value!` (T-0335), tokio-postgres's `ToSql` and `FromSql`,
//! morm's own decoder, `morm::PkValue` for the scalar ones, `Serialize`, and
//! its text form inside a composite. Every type with no fixed OID travels as
//! its carrier, cast to its name, so no OID is looked up or sent (R-0961,
//! R-0978).

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, ExprLit, Fields, Ident, Item, Lit, Meta, Token};

use crate::model_core::{quote_ident, snake_case};
use crate::sql_type::column_type;

/// Which derive.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Derive {
    TextEnum,
    PgEnum,
    PgDomain,
    PgComposite,
}

impl Derive {
    fn name(self) -> &'static str {
        match self {
            Derive::TextEnum => "TextEnum",
            Derive::PgEnum => "PgEnum",
            Derive::PgDomain => "PgDomain",
            Derive::PgComposite => "PgComposite",
        }
    }
}

/// The item under a derive: an enum or a struct.
struct DeriveInput {
    attrs: Vec<Attribute>,
    ident: Ident,
    generics: syn::Generics,
    data: Data,
}

enum Data {
    Enum(Punctuated<syn::Variant, Token![,]>),
    Struct(Fields),
    Other,
}

/// The expansion of one derive, or its errors.
pub(crate) fn derive(which: Derive, input: TokenStream) -> TokenStream {
    let input = match syn::parse2::<Item>(input) {
        Ok(Item::Enum(e)) => DeriveInput {
            attrs: e.attrs,
            ident: e.ident,
            generics: e.generics,
            data: Data::Enum(e.variants),
        },
        Ok(Item::Struct(s)) => DeriveInput {
            attrs: s.attrs,
            ident: s.ident,
            generics: s.generics,
            data: Data::Struct(s.fields),
        },
        Ok(Item::Union(u)) => DeriveInput {
            attrs: u.attrs,
            ident: u.ident,
            generics: u.generics,
            data: Data::Other,
        },
        Ok(other) => {
            return err(
                other.span(),
                format!("`#[derive({})]` goes on an enum or a struct", which.name()),
            )
            .to_compile_error();
        }
        Err(e) => return e.to_compile_error(),
    };
    match expand(which, &input) {
        Ok(t) => t,
        Err(e) => e.to_compile_error(),
    }
}

fn err(span: Span, msg: impl std::fmt::Display) -> syn::Error {
    syn::Error::new(span, msg)
}

/// The `key = "value"` and bare `key` items of every `#[name(..)]` among
/// `attrs`, with each one's span.
fn items(attrs: &[Attribute], name: &str) -> syn::Result<Vec<(String, Option<String>, Span)>> {
    let mut out = Vec::new();
    for attr in attrs.iter().filter(|a| a.path().is_ident(name)) {
        let metas = match &attr.meta {
            Meta::List(list) => {
                Punctuated::<Meta, Token![,]>::parse_terminated.parse2(list.tokens.clone())?
            }
            other => {
                return Err(err(
                    other.span(),
                    format!("write `#[{name}(..)]`, with its keys inside the parentheses"),
                ));
            }
        };
        for m in metas {
            match &m {
                Meta::Path(p) => {
                    let key = p
                        .get_ident()
                        .map(Ident::to_string)
                        .ok_or_else(|| err(p.span(), format!("`#[{name}]` takes plain keys")))?;
                    out.push((key, None, p.span()));
                }
                Meta::NameValue(nv) => {
                    let key = nv.path.get_ident().map(Ident::to_string).ok_or_else(|| {
                        err(nv.path.span(), format!("`#[{name}]` takes plain keys"))
                    })?;
                    let Expr::Lit(ExprLit {
                        lit: Lit::Str(s), ..
                    }) = &nv.value
                    else {
                        return Err(err(
                            nv.value.span(),
                            format!("`{key}` takes a string, as `{key} = \"..\"`"),
                        ));
                    };
                    out.push((key, Some(s.value()), nv.span()));
                }
                Meta::List(l) => {
                    return Err(err(
                        l.span(),
                        format!("`#[{name}]` takes `key` or `key = \"..\"`"),
                    ));
                }
            }
        }
    }
    Ok(out)
}

/// The Postgres type's name: `#[pg_type(name = "..")]`, or the snake_case of
/// the Rust name (R-0976), as `(written, quoted)`: `order_state` and
/// `"order_state"`, or `billing.order_state` and `"billing"."order_state"`.
fn type_name(input: &DeriveInput) -> syn::Result<(String, String)> {
    let mut name = None;
    for (key, value, span) in items(&input.attrs, "pg_type")? {
        match (key.as_str(), value) {
            ("name", Some(v)) if name.is_none() => name = Some((v, span)),
            ("name", Some(_)) => return Err(err(span, "`#[pg_type]` takes one `name`")),
            _ => {
                return Err(err(
                    span,
                    "`#[pg_type]` takes `name = \"..\"`, the Postgres type's name, such as \
                     `name = \"billing.order_state\"`",
                ));
            }
        }
    }
    let written = match name {
        Some((n, span)) => {
            if n.is_empty() || n.split('.').any(str::is_empty) || n.split('.').count() > 2 {
                return Err(err(
                    span,
                    "`name` is a type's name, or a schema and a name joined by `.`, such as \
                     `order_state` or `billing.order_state`",
                ));
            }
            n
        }
        None => snake_case(&input.ident.to_string()),
    };
    let quoted = written
        .split('.')
        .map(quote_ident)
        .collect::<Vec<_>>()
        .join(".");
    Ok((written, quoted))
}

/// The ways a field's `sql` may spell the type, as `CARRIES` compares them
/// (the key `#[model]`'s column check reads from the `sql`), for the type
/// itself or, with `list`, an array of it: from the quoted name, and from the
/// name as written when Postgres wouldn't fold it, so `sql =
/// "billing.order_state"` and `sql = "\"billing\".\"order_state\""` both
/// match; a name with a capital is the type only when quoted.
fn carries(written: &str, quoted: &str, list: bool) -> Vec<String> {
    let suffix = if list { "[]" } else { "" };
    let mut out: Vec<String> = Vec::new();
    let folds = written.chars().any(|c| c.is_uppercase());
    for name in [quoted, written] {
        if folds && name == written {
            continue;
        }
        let key = column_type(&format!("{name}{suffix}")).key();
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

fn expand(which: Derive, input: &DeriveInput) -> syn::Result<TokenStream> {
    if !input.generics.params.is_empty() {
        return Err(err(
            input.generics.span(),
            format!("`#[derive({})]` can't be on a generic type", which.name()),
        ));
    }
    match which {
        Derive::TextEnum | Derive::PgEnum => enum_type(which, input),
        Derive::PgDomain => domain(input),
        Derive::PgComposite => composite(input),
    }
}

/// One enum variant, as the derive reads it.
struct Variant {
    ident: Ident,
    /// Its label, `None` for the `unknown` variant.
    label: Option<String>,
    /// Its `was` labels.
    was: Vec<String>,
}

/// Checks one Postgres enum label (R-0977, T-0150).
fn check_label(label: &str, variant: &Ident, span: Span) -> syn::Result<()> {
    if label.is_empty() {
        return Err(err(
            span,
            format!("variant `{variant}`'s label is empty, which Postgres refuses"),
        ));
    }
    if label.len() > 63 {
        return Err(err(
            span,
            format!(
                "variant `{variant}`'s label `{label}` is {} bytes; Postgres takes at most 63",
                label.len()
            ),
        ));
    }
    if label.starts_with("_morm_") {
        return Err(err(
            span,
            format!(
                "variant `{variant}`'s label `{label}` starts with `_morm_`, which morm keeps for \
                 itself: a retired enum type's labels are renamed `_morm_retired_<random>_<label>`, \
                 and a label of yours with that prefix could collide with one. Give the variant \
                 another label with `#[pg_enum(value = \"..\")]`"
            ),
        ));
    }
    Ok(())
}

/// The variants of a `TextEnum` or `PgEnum`, each checked.
fn variants(which: Derive, input: &DeriveInput) -> syn::Result<Vec<Variant>> {
    let Data::Enum(data) = &input.data else {
        return Err(err(
            input.ident.span(),
            format!("`#[derive({})]` goes on an enum", which.name()),
        ));
    };
    let attr = match which {
        Derive::TextEnum => "text_enum",
        _ => "pg_enum",
    };
    if which == Derive::PgEnum
        && let Some(a) = input.attrs.iter().find(|a| a.path().is_ident("pg_enum"))
    {
        return Err(err(
            a.span(),
            "`#[pg_enum(..)]` goes on a variant; name the type with `#[pg_type(name = \"..\")]`",
        ));
    }
    let mut out: Vec<Variant> = Vec::new();
    let mut unknown: Option<Ident> = None;
    for v in data {
        if !matches!(v.fields, Fields::Unit) {
            return Err(err(
                v.span(),
                format!(
                    "variant `{}` has fields: a `{}` has only unit variants, one per label",
                    v.ident,
                    which.name()
                ),
            ));
        }
        let mut value = None;
        let mut was = Vec::new();
        let mut is_unknown = false;
        let mut deprecated = false;
        for (key, val, span) in items(&v.attrs, attr)? {
            match (which, key.as_str(), val) {
                (_, "unknown", None) => is_unknown = true,
                (Derive::PgEnum, "value", Some(s)) if value.is_none() => value = Some((s, span)),
                (Derive::PgEnum, "value", Some(_)) => {
                    return Err(err(span, format!("variant `{}` has two `value`s", v.ident)));
                }
                (Derive::PgEnum, "was", Some(s)) => was.push((s, span)),
                (Derive::PgEnum, "deprecated", _) => deprecated = true,
                (Derive::TextEnum, _, _) => {
                    return Err(err(
                        span,
                        "`#[text_enum]` on a variant takes `unknown`; a `TextEnum` stores each \
                         variant's Rust spelling",
                    ));
                }
                _ => {
                    return Err(err(
                        span,
                        "`#[pg_enum]` on a variant takes `value = \"..\"`, `was = \"..\"` and \
                         `unknown`",
                    ));
                }
            }
        }
        if is_unknown {
            if value.is_some() || !was.is_empty() || deprecated {
                return Err(err(
                    v.span(),
                    format!(
                        "variant `{}` is the `unknown` variant, which stands for any label this \
                         binary doesn't know, so it has no label: it can't take `value`, `was` or \
                         `deprecated`",
                        v.ident
                    ),
                ));
            }
            if let Some(first) = &unknown {
                return Err(err(
                    v.span(),
                    format!(
                        "two `unknown` variants, `{first}` and `{}`: an enum has at most one",
                        v.ident
                    ),
                ));
            }
            unknown = Some(v.ident.clone());
            out.push(Variant {
                ident: v.ident.clone(),
                label: None,
                was: Vec::new(),
            });
            continue;
        }
        if deprecated {
            return Err(err(
                v.span(),
                "`#[pg_enum]` on a variant takes `value = \"..\"`, `was = \"..\"` and `unknown`",
            ));
        }
        let name = v.ident.to_string();
        let name = name.strip_prefix("r#").unwrap_or(&name).to_owned();
        let label = match which {
            // R-1055: a TextEnum stores the Rust spelling.
            Derive::TextEnum => name,
            _ => {
                let (label, span) = value.unwrap_or_else(|| (snake_case(&name), v.span()));
                check_label(&label, &v.ident, span)?;
                for (w, span) in &was {
                    if w.is_empty() {
                        return Err(err(
                            *span,
                            format!("variant `{}`'s `was` is empty", v.ident),
                        ));
                    }
                }
                label
            }
        };
        if let Some(other) = out
            .iter()
            .find(|o| o.label.as_deref() == Some(label.as_str()))
        {
            return Err(err(
                v.span(),
                format!(
                    "variants `{}` and `{}` have the same label `{label}`",
                    other.ident, v.ident
                ),
            ));
        }
        out.push(Variant {
            ident: v.ident.clone(),
            label: Some(label),
            was: was.into_iter().map(|(w, _)| w).collect(),
        });
    }
    // Two variants naming one old label couldn't both decode it.
    for (i, v) in out.iter().enumerate() {
        for w in &v.was {
            if let Some(o) = out[i + 1..].iter().find(|o| o.was.contains(w)) {
                return Err(err(
                    input.ident.span(),
                    format!(
                        "variants `{}` and `{}` both have `was = \"{w}\"`, so a row holding it \
                         couldn't be decoded to one of them",
                        v.ident, o.ident
                    ),
                ));
            }
        }
    }
    if which == Derive::TextEnum && out.iter().all(|v| v.label.is_none()) {
        return Err(err(
            input.ident.span(),
            "a `TextEnum` needs a variant other than its `unknown` one, or its CHECK would let \
             nothing be stored",
        ));
    }
    Ok(out)
}

/// The tokens every derive's type shares: `Fits` for its own field and an
/// `Option` of it, `field_value!`, `ToSql` through `Fits`, and its text form's
/// `FromSql` and morm's decoder, given `from_text`, an expression of `raw:
/// &[u8]` that gives `Result<Self, BoxError>`, and `accepts`, an expression
/// of `ty: &Type`.
fn common(ident: &Ident, accepts: &TokenStream, encode: &TokenStream) -> TokenStream {
    let p = quote!(::morm::__private);
    let pg = quote!(#p::tokio_postgres::types);
    let ty = quote!(#pg::Type);
    let result = quote!(::core::result::Result<
        #pg::IsNull,
        ::std::boxed::Box<dyn ::std::error::Error + ::core::marker::Sync + ::core::marker::Send>,
    >);
    let rust_name = ident.to_string();
    quote!(
        impl ::morm::Fits<#ident> for #ident {
            #[inline]
            fn encode(&self, carrier: &#ty, out: &mut #p::bytes::BytesMut) -> #result {
                #encode
            }
        }

        impl ::morm::Fits<::core::option::Option<#ident>> for #ident {
            #[inline]
            fn encode(&self, carrier: &#ty, out: &mut #p::bytes::BytesMut) -> #result {
                <Self as ::morm::Fits<#ident>>::encode(self, carrier, out)
            }
        }

        ::morm::field_value!(#ident);

        impl #pg::ToSql for #ident {
            fn to_sql(&self, ty: &#ty, out: &mut #p::bytes::BytesMut) -> #result {
                <Self as ::morm::Fits<#ident>>::encode(self, ty, out)
            }

            fn accepts(ty: &#ty) -> bool {
                #accepts
            }

            fn to_sql_checked(&self, ty: &#ty, out: &mut #p::bytes::BytesMut) -> #result {
                if !<Self as #pg::ToSql>::accepts(ty) {
                    return ::core::result::Result::Err(#p::refused_carrier(#rust_name, ty));
                }
                <Self as #pg::ToSql>::to_sql(self, ty, out)
            }
        }
    )
}

/// The `SqlType` constants for a type cast to its own name, `quoted`.
fn own_name_consts(written: &str, quoted: &str) -> TokenStream {
    let cast_list = format!("{quoted}[]");
    let keys = carries(written, quoted, false);
    let keys_list = carries(written, quoted, true);
    quote!(
        const CAST: &'static str = #quoted;
        const CAST_LIST: &'static str = #cast_list;
        const CARRIES: &'static [&'static str] = &[#(#keys),*];
        const CARRIES_LIST: &'static [&'static str] = &[#(#keys_list),*];
        const TEXT_FORM: bool = false;
    )
}

/// What a text-carried type (an enum or a composite) shares: its `FromSql`
/// and morm's decoder, from `text`, `Self` from `raw: &[u8]`.
fn text_decoders(ident: &Ident, accepts: &TokenStream, from_raw: &TokenStream) -> TokenStream {
    let p = quote!(::morm::__private);
    let pg = quote!(#p::tokio_postgres::types);
    let ty = quote!(#pg::Type);
    let box_error = quote!(
        ::std::boxed::Box<dyn ::std::error::Error + ::core::marker::Sync + ::core::marker::Send>
    );
    quote!(
        impl<'a> #pg::FromSql<'a> for #ident {
            fn from_sql(_: &#ty, raw: &'a [u8]) -> ::core::result::Result<Self, #box_error> {
                #from_raw
            }

            fn accepts(ty: &#ty) -> bool {
                #accepts
            }
        }

        impl<'a> #p::Decode<'a> for #ident {
            #[inline]
            fn accepts(_: u32, ty: &#ty) -> bool {
                #accepts
            }

            #[inline]
            fn decode(_: u32, _: &#ty, raw: &'a [u8]) -> ::core::result::Result<Self, #box_error> {
                #from_raw
            }
        }

        impl #p::Decodes for #ident {}
        impl #p::Elem for #ident {}
    )
}

fn enum_type(which: Derive, input: &DeriveInput) -> syn::Result<TokenStream> {
    let ident = &input.ident;
    let variants = variants(which, input)?;
    let p = quote!(::morm::__private);
    let pg = quote!(#p::tokio_postgres::types);
    let rust_name = ident.to_string();
    let labels: Vec<&str> = variants.iter().filter_map(|v| v.label.as_deref()).collect();

    // label(): each variant to its label.
    let to_label = variants.iter().map(|v| {
        let vi = &v.ident;
        match &v.label {
            Some(l) => quote!(Self::#vi => ::core::option::Option::Some(#l)),
            None => quote!(Self::#vi => ::core::option::Option::None),
        }
    });
    // from_label(): current labels first, then `was` labels no current
    // label has (R-0980: a current label beats any `was`), as bytes.
    let mut arms = Vec::new();
    for v in &variants {
        if let Some(l) = &v.label {
            let vi = &v.ident;
            let lit = syn::LitByteStr::new(l.as_bytes(), Span::call_site());
            arms.push(quote!(#lit => ::core::option::Option::Some(Self::#vi)));
        }
    }
    for v in &variants {
        for w in &v.was {
            if labels.contains(&w.as_str()) {
                continue;
            }
            let vi = &v.ident;
            let lit = syn::LitByteStr::new(w.as_bytes(), Span::call_site());
            arms.push(quote!(#lit => ::core::option::Option::Some(Self::#vi)));
        }
    }
    let fallback = match variants.iter().find(|v| v.label.is_none()) {
        Some(v) => {
            let vi = &v.ident;
            quote!(_ => ::core::option::Option::Some(Self::#vi))
        }
        None => quote!(_ => ::core::option::Option::None),
    };

    let (type_name, consts, accepts, extra) = match which {
        Derive::TextEnum => {
            let in_list = labels
                .iter()
                .map(|l| format!("'{}'", l.replace('\'', "''")))
                .collect::<Vec<_>>()
                .join(", ");
            (
                rust_name.clone(),
                quote!(
                    const CAST: &'static str = "text";
                    const CAST_LIST: &'static str = "text[]";
                    const CARRIER: #pg::Type = #pg::Type::TEXT;
                    const LIST_CARRIER: #pg::Type = #pg::Type::TEXT_ARRAY;
                    const CARRIES: &'static [&'static str] = &["text", "varchar"];
                    const CARRIES_LIST: &'static [&'static str] = &["text[]", "varchar[]"];
                    const TEXT_FORM: bool = false;
                    const READ_AS: &'static str = "";
                    const READ_AS_LIST: &'static str = "";
                ),
                quote!(*ty == #pg::Type::TEXT || *ty == #pg::Type::VARCHAR),
                quote!(
                    impl #p::TextEnumCheck for #ident {
                        const IN_LIST: &'static str = #in_list;
                    }
                ),
            )
        }
        _ => {
            let (written, quoted) = type_name(input)?;
            let own = own_name_consts(&written, &quoted);
            (
                written,
                quote!(
                    #own
                    const CARRIER: #pg::Type = #pg::Type::TEXT;
                    const LIST_CARRIER: #pg::Type = #pg::Type::TEXT_ARRAY;
                    const READ_AS: &'static str = "text";
                    const READ_AS_LIST: &'static str = "text[]";
                ),
                quote!(*ty == #pg::Type::TEXT),
                TokenStream::new(),
            )
        }
    };
    let encode = quote!(
        if !(<Self as #pg::ToSql>::accepts(carrier)) {
            return ::core::result::Result::Err(#p::refused_carrier(#rust_name, carrier));
        }
        #p::put_label(self, out)
    );
    let common = common(ident, &accepts, &encode);
    let decoders = text_decoders(ident, &accepts, &quote!(#p::get_label(raw)));
    let no_label = format!("`{rust_name}`'s `unknown` variant has no label");
    Ok(quote!(
        const _: () = {
            impl #p::EnumLabels for #ident {
                const TYPE_NAME: &'static str = #type_name;
                const RUST_NAME: &'static str = #rust_name;

                #[inline]
                fn label(&self) -> ::core::option::Option<&'static str> {
                    match self {
                        #(#to_label,)*
                    }
                }

                #[inline]
                fn from_label(raw: &[u8]) -> ::core::option::Option<Self> {
                    match raw {
                        #(#arms,)*
                        #fallback,
                    }
                }
            }

            impl ::morm::SqlType for #ident {
                #consts
                const LABELS: &'static [&'static str] = &[#(#labels),*];
            }

            #common
            #decoders
            #extra

            impl ::morm::PkValue for #ident {}

            impl #p::serde::Serialize for #ident {
                fn serialize<S: #p::serde::Serializer>(
                    &self,
                    s: S,
                ) -> ::core::result::Result<S::Ok, S::Error> {
                    match #p::EnumLabels::label(self) {
                        ::core::option::Option::Some(l) => s.serialize_str(l),
                        ::core::option::Option::None => ::core::result::Result::Err(
                            <S::Error as #p::serde::ser::Error>::custom(#no_label),
                        ),
                    }
                }
            }

            impl #p::TextValue for #ident {
                fn write_text(
                    &self,
                    out: &mut #p::bytes::BytesMut,
                ) -> ::core::result::Result<
                    #pg::IsNull,
                    ::std::boxed::Box<dyn ::std::error::Error + ::core::marker::Sync + ::core::marker::Send>,
                > {
                    #p::put_label(self, out)
                }

                fn read_text(
                    text: &str,
                ) -> ::core::result::Result<
                    Self,
                    ::std::boxed::Box<dyn ::std::error::Error + ::core::marker::Sync + ::core::marker::Send>,
                > {
                    #p::get_label(text.as_bytes())
                }
            }
        };
    ))
}

fn domain(input: &DeriveInput) -> syn::Result<TokenStream> {
    let ident = &input.ident;
    let Data::Struct(fields) = &input.data else {
        return Err(err(
            ident.span(),
            "`#[derive(PgDomain)]` goes on a struct with one field, such as `pub struct \
             Email(pub String);`",
        ));
    };
    let field = match fields {
        Fields::Unnamed(f) if f.unnamed.len() == 1 => &f.unnamed[0],
        Fields::Named(f) if f.named.len() == 1 => &f.named[0],
        other => {
            return Err(err(
                other.span(),
                "`#[derive(PgDomain)]` goes on a struct with one field, its base type's value, \
                 such as `pub struct Email(pub String);`",
            ));
        }
    };
    let member: syn::Member = match &field.ident {
        Some(i) => syn::Member::Named(i.clone()),
        None => syn::Member::Unnamed(syn::Index::from(0)),
    };
    let inner = &field.ty;
    let rust_name = ident.to_string();
    let inner_name = quote!(#inner).to_string().replace(' ', "");
    let (written, quoted) = type_name(input)?;
    let cast_list = format!("{quoted}[]");
    let keys = carries(&written, &quoted, false);
    let keys_list = carries(&written, &quoted, true);
    let p = quote!(::morm::__private);
    let pg = quote!(#p::tokio_postgres::types);
    let ty = quote!(#pg::Type);
    let box_error = quote!(
        ::std::boxed::Box<dyn ::std::error::Error + ::core::marker::Sync + ::core::marker::Send>
    );
    let result = quote!(::core::result::Result<#pg::IsNull, #box_error>);
    let encode = quote!(<#inner as ::morm::Fits<#inner>>::encode(&self.#member, carrier, out));
    let accepts = quote!(*ty == <#inner as ::morm::SqlType>::CARRIER);
    let common = common(ident, &accepts, &encode);
    // R-1241: the message refusing a list of a domain over a list. It starts
    // with a backtick, which no cast does, so `Vec<T>` tells it from a cast.
    let no_list = format!(
        "`{rust_name}` is a `PgDomain` over a list, `{inner_name}`, so a list of `{rust_name}` \
         would be a list of lists, which isn't a parameter or field type: use a field of \
         `{rust_name}` itself, or a list of its element type"
    );
    Ok(quote!(
        const _: () = {
            #[allow(unused_imports)]
            use #p::DomainList as _;

            impl ::morm::SqlType for #ident {
                const CAST: &'static str = #quoted;
                // R-1241: a domain over a list type, such as `text[]`, is a
                // scalar field; a list of it is refused by name.
                const CAST_LIST: &'static str = if #p::Probe::<#inner>::DOMAIN_LISTED {
                    #no_list
                } else {
                    #cast_list
                };
                const CARRIES: &'static [&'static str] = &[#(#keys),*];
                const CARRIES_LIST: &'static [&'static str] =
                    if #p::Probe::<#inner>::DOMAIN_LISTED { &[] } else { &[#(#keys_list),*] };
                const TEXT_FORM: bool = false;
                const CARRIER: #ty = <#inner as ::morm::SqlType>::CARRIER;
                const LIST_CARRIER: #ty = #p::Probe::<#inner>::DOMAIN_LIST_CARRIER;
                // R-1241: a domain over an enum, a composite or a type with a
                // text form reads as text; a list of one over a built-in type
                // as its base's array, through a nested domain too.
                const READ_AS: &'static str = #p::domain_read_as::<#inner>();
                const READ_AS_LIST: &'static str = #p::Probe::<#inner>::DOMAIN_READ_AS_LIST;
            }

            // Question 1 (a): a base the driver would look up, with no text
            // form to read it as, is a compile error naming it.
            const _: () = {
                const PARTS: &[&str] = &[
                    "`", #rust_name, "` is a `PgDomain` over `", #inner_name,
                    "`, whose type `", <#inner as ::morm::SqlType>::CAST,
                    "` isn't a Postgres built-in and has no text form, so a column of the \
                     domain would come back as that type, which the driver looks up by OID, \
                     the lookup morm never lets happen (R-1241). Use an inner type with a \
                     text form, such as `String`, or one of morm's derived types",
                ];
                const LEN: usize = #p::join_len(PARTS);
                const BYTES: &[u8] = &#p::join::<LEN>(PARTS);
                #[allow(unused_imports)]
                use #p::NotPgDomain as _;
                if #p::Probe::<#inner>::DOMAIN_BASE_UNKNOWN {
                    ::core::panic!("{}", #p::utf8(BYTES));
                }
            };

            #common

            impl #p::DomainBase for #ident {
                const BASE: &'static str = {
                    #[allow(unused_imports)]
                    use #p::NotRanged as _;
                    #p::Probe::<#inner>::COLUMN
                };
            }

            // Postgres sends a scalar domain as its base type, so it decodes
            // as its base type does.
            impl<'a> #pg::FromSql<'a> for #ident
            where
                #inner: #pg::FromSql<'a>,
            {
                fn from_sql(ty: &#ty, raw: &'a [u8]) -> ::core::result::Result<Self, #box_error> {
                    <#inner as #pg::FromSql<'a>>::from_sql(ty, raw).map(|v| Self { #member: v })
                }

                fn from_sql_null(ty: &#ty) -> ::core::result::Result<Self, #box_error> {
                    <#inner as #pg::FromSql<'a>>::from_sql_null(ty).map(|v| Self { #member: v })
                }

                fn accepts(ty: &#ty) -> bool {
                    <#inner as #pg::FromSql<'a>>::accepts(ty)
                }
            }

            impl<'a> #p::Decode<'a> for #ident
            where
                #inner: #p::Decode<'a>,
            {
                #[inline]
                fn accepts(col: u32, ty: &#ty) -> bool {
                    <#inner as #p::Decode<'a>>::accepts(col, ty)
                }

                #[inline]
                fn decode(col: u32, ty: &#ty, raw: &'a [u8]) -> ::core::result::Result<Self, #box_error> {
                    <#inner as #p::Decode<'a>>::decode(col, ty, raw).map(|v| Self { #member: v })
                }

                #[inline]
                fn decode_null(ty: &#ty) -> ::core::result::Result<Self, #box_error> {
                    <#inner as #p::Decode<'a>>::decode_null(ty).map(|v| Self { #member: v })
                }

                #[inline]
                fn accepts_family(col: u32, ty: &#ty) -> bool {
                    <#inner as #p::Decode<'a>>::accepts_family(col, ty)
                }

                #[inline]
                fn decode_family(
                    col: u32,
                    ty: &#ty,
                    raw: &'a [u8],
                ) -> ::core::result::Result<Self, #box_error> {
                    <#inner as #p::Decode<'a>>::decode_family(col, ty, raw)
                        .map(|v| Self { #member: v })
                }
            }

            // `for<..>` keeps each bound from being trivially false for a
            // base type that has none of these, so the derive still compiles.
            impl #p::Decodes for #ident where for<'__morm> #inner: #p::Decode<'__morm> {}
            impl #p::Elem for #ident where for<'__morm> #inner: #p::Elem {}
            impl ::morm::PkValue for #ident where for<'__morm> #inner: ::morm::PkValue {}

            impl #p::serde::Serialize for #ident {
                fn serialize<S: #p::serde::Serializer>(
                    &self,
                    s: S,
                ) -> ::core::result::Result<S::Ok, S::Error> {
                    #p::serde::Serialize::serialize(&self.#member, s)
                }
            }

            impl #p::TextValue for #ident where for<'__morm> #inner: #p::TextValue {
                fn write_text(&self, out: &mut #p::bytes::BytesMut) -> #result {
                    #p::TextValue::write_text(&self.#member, out)
                }

                fn read_text(text: &str) -> ::core::result::Result<Self, #box_error> {
                    <#inner as #p::TextValue>::read_text(text).map(|v| Self { #member: v })
                }
            }
        };
    ))
}

fn composite(input: &DeriveInput) -> syn::Result<TokenStream> {
    let ident = &input.ident;
    let fields = match &input.data {
        Data::Struct(s) => match s {
            Fields::Named(f) => &f.named,
            other => {
                return Err(err(
                    other.span(),
                    "`#[derive(PgComposite)]` goes on a struct with named fields, one per \
                     attribute of the composite type, in order",
                ));
            }
        },
        _ => {
            return Err(err(
                ident.span(),
                "`#[derive(PgComposite)]` goes on a struct with named fields, one per attribute \
                 of the composite type, in order",
            ));
        }
    };
    // S56-2: a byte list is `bytea` everywhere else in morm, and a
    // composite has no `bytea` text form, so it's refused by name here; any
    // other type without a text form fails the `TextValue` bound below.
    for f in fields {
        if let Some(what) = byte_list(&f.ty) {
            let name = f.ident.as_ref().map(Ident::to_string).unwrap_or_default();
            return Err(err(
                f.ty.span(),
                format!(
                    "field `{name}` is a byte list, `{what}`: morm maps one to `bytea`, and a \
                     `PgComposite` field can't be one, since its text form inside a composite \
                     would be stored as other bytes. Keep the bytes in a `bytea` column of the \
                     table, or use a list of `i16` for a `smallint[]` attribute"
                ),
            ));
        }
    }
    let (written, quoted) = type_name(input)?;
    let own = own_name_consts(&written, &quoted);
    // S56-12: `#[pg_composite(sql = "..")]` names a field's attribute type,
    // checked against the field's type as a model field's `sql` is (step
    // 05's and step 13's rules), so a time on a narrower attribute, which
    // Postgres would cut with no error, doesn't compile; with the composite
    // flag, a type whose text form the attribute reads as another value is
    // refused too, and the messages are worded for an attribute (S56-15,
    // S56-16). morm never reads a composite's attributes, so a field without
    // one isn't checked.
    if let Some((_, _, span)) = items(&input.attrs, "pg_composite")?.first() {
        return Err(err(
            *span,
            "`#[pg_composite(..)]` goes on a field, as `#[pg_composite(sql = \"timestamptz\")]`; \
             name the type with `#[pg_type(name = \"..\")]`",
        ));
    }
    let mut sql_checks = TokenStream::new();
    for f in fields {
        let name = f.ident.as_ref().map(Ident::to_string).unwrap_or_default();
        let mut sql = None;
        for (key, value, span) in items(&f.attrs, "pg_composite")? {
            match (key.as_str(), value) {
                ("sql", Some(v)) if sql.is_none() => sql = Some(v),
                ("sql", Some(_)) => {
                    return Err(err(span, format!("field `{name}` has `sql` twice")));
                }
                _ => {
                    return Err(err(
                        span,
                        format!(
                            "`#[pg_composite]` on field `{name}` takes only `sql = \"..\"`, the \
                             attribute's type, such as `sql = \"timestamptz\"`"
                        ),
                    ));
                }
            }
        }
        if let Some(sql) = sql {
            let fty = &f.ty;
            sql_checks.extend(crate::model_types::sql_fits(
                &name,
                &quote!(#fty),
                fty,
                &sql,
                fty.span(),
                true,
            ));
        }
    }
    let p = quote!(::morm::__private);
    let pg = quote!(#p::tokio_postgres::types);
    let ty = quote!(#pg::Type);
    let box_error = quote!(
        ::std::boxed::Box<dyn ::std::error::Error + ::core::marker::Sync + ::core::marker::Send>
    );
    let result = quote!(::core::result::Result<#pg::IsNull, #box_error>);
    let rust_name = ident.to_string();
    // Each field's type needs a text form, checked at the field's type.
    let bounds = fields.iter().map(|f| {
        let fty = &f.ty;
        quote::quote_spanned!(fty.span()=> #p::text_value::<#fty>();)
    });
    let names: Vec<&Ident> = fields.iter().filter_map(|f| f.ident.as_ref()).collect();
    let keys: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let count = names.len();
    let accepts = quote!(*ty == #pg::Type::TEXT);
    let encode = quote!(
        if *carrier != #pg::Type::TEXT {
            return ::core::result::Result::Err(#p::refused_carrier(#rust_name, carrier));
        }
        #p::TextValue::write_text(self, out)
    );
    let common = common(ident, &accepts, &encode);
    let decoders = text_decoders(
        ident,
        &accepts,
        &quote!(<Self as #p::TextValue>::read_text(#p::text_utf8(raw)?)),
    );
    Ok(quote!(
        const _: () = {
            #[allow(dead_code)]
            fn __morm_text_values() {
                #(#bounds)*
            }

            #sql_checks

            impl ::morm::SqlType for #ident {
                #own
                const CARRIER: #ty = #ty::TEXT;
                const LIST_CARRIER: #ty = #ty::TEXT_ARRAY;
                const READ_AS: &'static str = "text";
                const READ_AS_LIST: &'static str = "text[]";
            }

            #common
            #decoders

            impl #p::TextValue for #ident {
                fn write_text(&self, out: &mut #p::bytes::BytesMut) -> #result {
                    let mut w = #p::RecordWriter::new(out);
                    #(w.field(&self.#names)?;)*
                    w.finish()
                }

                fn read_text(text: &str) -> ::core::result::Result<Self, #box_error> {
                    #p::read_record(text, |r| {
                        ::core::result::Result::Ok(Self {
                            #(#names: r.field()?,)*
                        })
                    })
                }
            }

            impl #p::serde::Serialize for #ident {
                fn serialize<S: #p::serde::Serializer>(
                    &self,
                    s: S,
                ) -> ::core::result::Result<S::Ok, S::Error> {
                    use #p::serde::ser::SerializeStruct as _;
                    let mut st = s.serialize_struct(#rust_name, #count)?;
                    #(st.serialize_field(#keys, &self.#names)?;)*
                    st.end()
                }
            }
        };
    ))
}

/// The byte list `ty` is, as written, through an `Option`: `Vec<u8>`,
/// `[u8; N]`, `[u8]` behind a reference or a `Box`, or `None`.
fn byte_list(ty: &syn::Type) -> Option<String> {
    let is_u8 = |t: &syn::Type| matches!(t, syn::Type::Path(p) if p.qself.is_none() && p.path.is_ident("u8"));
    // The one type argument, beside any lifetime (`Cow<'a, [u8]>`).
    let one_arg = |seg: &syn::PathSegment| match &seg.arguments {
        syn::PathArguments::AngleBracketed(a) => {
            let mut types = a.args.iter().filter_map(|g| match g {
                syn::GenericArgument::Type(t) => Some(t.clone()),
                _ => None,
            });
            let first = types.next();
            if types.next().is_some() { None } else { first }
        }
        _ => None,
    };
    match ty {
        syn::Type::Paren(p) => byte_list(&p.elem),
        syn::Type::Group(g) => byte_list(&g.elem),
        syn::Type::Array(a) if is_u8(&a.elem) => Some("[u8; N]".into()),
        syn::Type::Slice(sl) if is_u8(&sl.elem) => Some("[u8]".into()),
        syn::Type::Reference(r) => byte_list(&r.elem).map(|w| format!("&{w}")),
        syn::Type::Path(p) if p.qself.is_none() => {
            let seg = p.path.segments.last()?;
            let arg = one_arg(seg)?;
            match seg.ident.to_string().as_str() {
                "Vec" if is_u8(&arg) => Some("Vec<u8>".into()),
                "Option" | "Box" | "Cow" => {
                    let inner = byte_list(&arg)?;
                    Some(format!("{}<{inner}>", seg.ident))
                }
                _ => None,
            }
        }
        _ => None,
    }
}
