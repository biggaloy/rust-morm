//! Step 06, bases: `#[morm::base]`, the built-in bases, and how `#[model]`
//! and a base take a base's fields (R-0129 to R-0144, proof 2).
//!
//! A macro can't read another struct's fields, so `#[morm::base]` writes a
//! `macro_rules!` macro holding its fields as tokens, with the `indexes` and
//! `ordering` it carries, at the base's own path (`pub use <macro> as
//! <Base>`; `#[macro_export]` puts the macro at the crate root, so its name
//! carries a hash of where the base is written). `#[model(base = Tenanted)]`
//! first expands to `Tenanted! { @morm_base model [args] <struct> }`, which
//! calls `#[model]` back with the fields in a hidden `__base_fields(..)`
//! argument. [`splice`] then puts them in front of the model's own fields as
//! plain fields, so every feature sees them as the model's, `invoice.id`
//! works, and there's no nested struct. A base that extends a base asks its
//! parent the same way, once, where it's written, so its own macro already
//! holds every field.
//!
//! Each field's type resolves where its base is written: the model declares
//! it as `<Base as morm::__private::BaseField<I>>::Ty`, which the base
//! implements for each of its fields, inherited ones through its parent's.
//! The type as written still travels with the field, for what the macro
//! reads from its shape (`Option`, `String`).
//!
//! The built-in bases (`"common"`, `"common_uuid"`, `"pk_only"`,
//! `"pk_uuid_only"`) are `#[morm::base]` structs in `morm::__private::bases`,
//! so they use this same mechanism (R-0143). `"bare"`, or no `base`, adds
//! nothing.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::parse::{ParseStream, Parser};
use syn::{Expr, ExprLit, Lit, Meta, Token};

use crate::ir::{FieldIr, Kind, StructIr, fields_ir, key};
use crate::model_core::Errors;

/// The hidden argument a base's macro calls `#[model]` or `#[morm::base]`
/// back with.
pub(crate) const BASE_FIELDS: &str = "__base_fields";

/// The arguments a base takes: its own base, and what it carries to models.
const BASE_ARGS: &[&str] = &[
    "base",
    "indexes",
    "ordering",
    BASE_FIELDS,
    crate::model_core::FLATTENED,
];

/// The arguments a base carries to the models that use it (R-0141): with
/// its flattened sets' fields, as each set handed them where the base is
/// written (S6-6).
const CARRIED: &[&str] = &["indexes", "ordering", crate::model_core::FLATTENED];

/// What `base = ..` names.
enum BaseRef {
    /// `"bare"`: nothing.
    Bare,
    /// A base, by its path: a `#[morm::base]` struct, or a built-in one's.
    Path(syn::Path),
}

/// The built-in base `name` names, by its path in morm.
fn built_in(name: &str) -> Option<syn::Path> {
    let ident = match name {
        "common" => "Common",
        "common_uuid" => "CommonUuid",
        "pk_only" => "PkOnly",
        "pk_uuid_only" => "PkUuidOnly",
        _ => return None,
    };
    let ident = format_ident!("{ident}");
    Some(syn::parse_quote!(::morm::__private::bases::#ident))
}

/// What `base = ..` among `args` names, if it's there.
fn base_ref(args: &[Meta]) -> syn::Result<Option<BaseRef>> {
    let Some(meta) = crate::model_core::take(args, "base")? else {
        return Ok(None);
    };
    let refuse = || {
        syn::Error::new_spanned(
            meta,
            "`base` takes \"common\", \"common_uuid\", \"pk_only\", \"pk_uuid_only\", \"bare\", \
             or a `#[morm::base]` struct by its name or path, as in `base = Tenanted`",
        )
    };
    let Meta::NameValue(nv) = meta else {
        return Err(refuse());
    };
    match &nv.value {
        Expr::Lit(ExprLit {
            lit: Lit::Str(s), ..
        }) => {
            let name = s.value();
            if name == "bare" {
                return Ok(Some(BaseRef::Bare));
            }
            built_in(&name)
                .map(|p| Some(BaseRef::Path(p)))
                .ok_or_else(refuse)
        }
        Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() => {
            Ok(Some(BaseRef::Path(p.path.clone())))
        }
        _ => Err(refuse()),
    }
}

/// `base = ".."`'s string, when it's one.
fn take_str(args: &[Meta]) -> Option<String> {
    match crate::model_core::take(args, "base").ok().flatten()? {
        Meta::NameValue(nv) => match &nv.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(s), ..
            }) => Some(s.value()),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `args` hold a base's fields already.
fn has_fields(args: &[Meta]) -> bool {
    args.iter()
        .any(|m| key(m).is_some_and(|k| k == BASE_FIELDS))
}

/// For a model or base whose `base` hasn't handed back its fields yet, the
/// call to the base's macro that does; `None` otherwise, or when `base` is
/// wrong (which [`splice`] reports).
pub(crate) fn callback(
    ir: &StructIr,
    args: &TokenStream,
    item: &TokenStream,
) -> Option<TokenStream> {
    if !matches!(ir.kind, Kind::Model | Kind::Base) || has_fields(&ir.args) {
        return None;
    }
    let Ok(Some(BaseRef::Path(path))) = base_ref(&ir.args) else {
        return None;
    };
    let kind = match ir.kind {
        Kind::Base => format_ident!("base"),
        _ => format_ident!("model"),
    };
    Some(quote!(#path! { @morm_base #kind [#args] #item }))
}

/// A base's fields and carried arguments, as its macro hands them back.
struct Handed {
    fields: Vec<FieldIr>,
    args: Vec<Meta>,
}

/// Reads `__base_fields({ fields } { args })`.
fn handed(meta: &Meta) -> syn::Result<Handed> {
    let Meta::List(list) = meta else {
        return Err(syn::Error::new_spanned(
            meta,
            "`__base_fields` is morm's own",
        ));
    };
    (|input: ParseStream<'_>| {
        let named: syn::FieldsNamed = input.parse()?;
        let content;
        syn::braced!(content in input);
        let args = syn::punctuated::Punctuated::<Meta, Token![,]>::parse_terminated(&content)?;
        Ok(Handed {
            fields: fields_ir(named)?,
            args: args.into_iter().collect(),
        })
    })
    .parse2(list.tokens.clone())
}

/// The base's path, which its fields' types are reached through.
fn base_path(args: &[Meta]) -> Option<syn::Path> {
    match base_ref(args) {
        Ok(Some(BaseRef::Path(p))) => Some(p),
        _ => None,
    }
}

/// Puts a base's handed fields in front of `ir`'s own, as plain fields whose
/// types are reached through the base (`BaseField<I>`), and adds the
/// `indexes` it carries and, when `ir` has none, its `ordering`. A field
/// both define is a compile error (R-0142). Refuses a wrong `base` too.
pub(crate) fn splice(ir: &mut StructIr) -> syn::Result<()> {
    let base = base_ref(&ir.args)?;
    let Some(at) = ir
        .args
        .iter()
        .position(|m| key(m).is_some_and(|k| k == BASE_FIELDS))
    else {
        return Ok(());
    };
    let meta = ir.args.remove(at);
    let handed = handed(&meta)?;
    let Some(BaseRef::Path(path)) = base else {
        return Err(syn::Error::new_spanned(
            meta,
            "`__base_fields` is morm's own",
        ));
    };
    // The base as the user wrote it: `"common"`, or its path.
    let shown = match take_str(&ir.args) {
        Some(name) => format!("\"{name}\""),
        None => quote!(#path).to_string().replace(' ', ""),
    };
    let mut errors = Errors::default();
    for own in &ir.fields {
        if handed.fields.iter().any(|f| f.ident == own.ident) {
            errors.push(syn::Error::new(
                own.ident.span(),
                format!(
                    "`{}` is a field of the base `{}` too: a field is defined once, in the base \
                     or in the {}. Remove it here, or rename it",
                    own.ident,
                    shown,
                    match ir.kind {
                        Kind::Base => "base that extends it",
                        _ => "model",
                    }
                ),
            ));
        }
    }
    errors.finish()?;
    let mut fields: Vec<FieldIr> = handed
        .fields
        .into_iter()
        .enumerate()
        .map(|(i, mut f)| {
            f.emit_ty = Some(syn::parse_quote!(
                <#path as ::morm::__private::BaseField<#i>>::Ty
            ));
            f.base = Some((path.clone(), i));
            f
        })
        .collect();
    let own = std::mem::take(&mut ir.fields);
    fields.extend(own);
    for (index, f) in fields.iter_mut().enumerate() {
        f.index = index;
    }
    ir.fields = fields;
    let has_ordering = ir
        .args
        .iter()
        .any(|m| key(m).is_some_and(|k| k == "ordering"));
    for arg in handed.args {
        let k = key(&arg).map(ToString::to_string);
        match k.as_deref() {
            Some("ordering") if has_ordering => {}
            _ => ir.args.push(arg),
        }
    }
    Ok(())
}

/// The expansion of `#[morm::base]`: the struct as written, its fields'
/// types for the models that use it (`BaseField<I>`), and the macro that
/// hands them every field, inherited ones first, with the `indexes` and
/// `ordering` it carries. `salt` keeps the macro's crate-root name apart from
/// another base's of the same name (proof 2).
pub(crate) fn base(args: TokenStream, item: TokenStream, salt: &str) -> TokenStream {
    let mut ir = match StructIr::parse(Kind::Base, args.clone(), item.clone()) {
        Ok(ir) => ir,
        Err(e) => return e.to_compile_error(),
    };
    if let Some(call) = callback(&ir, &args, &item) {
        return call;
    }
    if let Some(call) = crate::model_core::flatten_callback(&ir, &args, &item) {
        return call;
    }
    let own_count = ir.fields.len();
    let parent = base_path(&ir.args);
    let mut out = TokenStream::new();
    let result = (|| -> syn::Result<TokenStream> {
        let mut errors = Errors::default();
        for meta in &ir.args {
            if !key(meta).is_some_and(|k| BASE_ARGS.iter().any(|a| k == a)) {
                errors.push(syn::Error::new_spanned(
                    meta,
                    "#[morm::base] takes `base`, `indexes` and `ordering`: the other options \
                     belong on the model",
                ));
            }
        }
        if !ir.generics.params.is_empty() || ir.generics.where_clause.is_some() {
            errors.push(syn::Error::new_spanned(
                &ir.generics,
                "a base can't be generic",
            ));
        }
        let model_keys: Vec<&str> = crate::expand::FEATURES
            .iter()
            .filter(|f| f.kinds.contains(&Kind::Model))
            .flat_map(|f| f.col.iter().copied())
            .collect();
        for field in &ir.fields {
            for meta in &field.col {
                if !key(meta).is_some_and(|k| model_keys.iter().any(|m| k == m)) {
                    errors.push(syn::Error::new_spanned(
                        meta,
                        "#[col] doesn't take this argument",
                    ));
                }
            }
        }
        // `base = "bare"` is nothing to extend.
        if let Some(BaseRef::Bare) = base_ref(&ir.args)? {
            errors.push(syn::Error::new_spanned(
                &ir.ident,
                "a base extends a base that adds fields: leave `base` out for none",
            ));
        }
        errors.finish()?;
        splice(&mut ir)?;
        Ok(TokenStream::new())
    })();
    if let Err(e) = result {
        out.extend(ir_struct(&ir, own_count));
        out.extend(e.to_compile_error());
        return out;
    }
    let inherited = ir.fields.len() - own_count;
    let ident = &ir.ident;
    let vis = &ir.vis;
    out.extend(ir_struct(&ir, own_count));
    // Its foreign keys' targets, where the base is written (S6-1).
    out.extend(crate::schema::base_fks(
        ident,
        parent.as_ref(),
        &ir.fields,
        inherited,
    ));
    // Its fields' `clean`, where the base is written (S6-21).
    out.extend(crate::rules::base_cleans(
        ident,
        parent.as_ref(),
        &ir.fields,
        inherited,
    ));
    // Each field's type, where the base is written.
    for (i, f) in ir.fields.iter().enumerate() {
        let ty = match (&parent, i < inherited) {
            (Some(parent), true) => quote!(<#parent as ::morm::__private::BaseField<#i>>::Ty),
            _ => {
                let ty = &f.ty;
                quote!(#ty)
            }
        };
        out.extend(quote!(
            impl ::morm::__private::BaseField<#i> for #ident {
                type Ty = #ty;
            }
        ));
    }
    let handed = ir.fields.iter().map(|f| {
        let (attrs, fvis, name, ty, metas) = (&f.attrs, &f.vis, &f.ident, &f.ty, &f.col);
        let col = (!metas.is_empty()).then(|| quote!(#[col(#(#metas),*)]));
        quote!(#(#attrs)* #col #fvis #name: #ty,)
    });
    let carried = ir
        .args
        .iter()
        .filter(|m| key(m).is_some_and(|k| CARRIED.iter().any(|c| k == c)));
    let macro_name = format_ident!("__morm_base_{}_{}", ident, salt);
    out.extend(quote!(
        /// Hands the base's fields to a model or base that uses it. Not
        /// public API.
        #[doc(hidden)]
        #[macro_export]
        macro_rules! #macro_name {
            (@morm_base $kind:ident [$($args:tt)*] $($item:tt)*) => {
                #[::morm::$kind(__base_fields({ #(#handed)* } { #(#carried),* }), $($args)*)]
                $($item)*
            };
        }

        #[doc(hidden)]
        #[allow(unused_imports)]
        #vis use #macro_name as #ident;
    ));
    out
}

/// The base's struct as written: its own fields, the last `own` of
/// `ir.fields`, with their `#[col]` attributes taken out.
fn ir_struct(ir: &StructIr, own: usize) -> TokenStream {
    let (attrs, vis, ident, generics) = (&ir.attrs, &ir.vis, &ir.ident, &ir.generics);
    let fields = ir.fields[ir.fields.len() - own..].iter().map(|f| {
        let (attrs, fvis, name, ty) = (&f.attrs, &f.vis, &f.ident, &f.ty);
        quote!(#(#attrs)* #fvis #name: #ty)
    });
    quote!(
        #(#attrs)*
        #[allow(dead_code)]
        #vis struct #ident #generics {
            #(#fields,)*
        }
    )
}
