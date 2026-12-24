//! The field IR: the parsed form of `#[model]`, `#[view]` and `#[col]`.
//!
//! Parsing here is only structural: it splits the struct into its parts and
//! keeps each attribute's arguments as `syn::Meta` items, unread. Each feature
//! module in [`crate::expand`] reads the keys it owns, and [`crate::expand`]
//! refuses a key no module owns.

use proc_macro2::TokenStream;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, Fields, Ident, ItemStruct, Meta, Token, Type, Visibility};

/// Which attribute the struct carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `#[model]`: a table's row type.
    Model,
    /// `#[view]`: a view of a model, declared on the model's struct.
    View,
    /// `#[morm::columns]`: a reusable set of columns a model flattens.
    Columns,
    /// `#[morm::base]`: a base whose fields a model takes as its own.
    Base,
}

impl Kind {
    /// The attribute's name, for messages.
    pub(crate) fn attribute(self) -> &'static str {
        match self {
            Kind::Model => "#[model]",
            Kind::View => "#[view]",
            Kind::Columns => "#[morm::columns]",
            Kind::Base => "#[morm::base]",
        }
    }
}

/// One struct under `#[model]` or `#[view]`.
pub(crate) struct StructIr {
    /// Which attribute it carries.
    pub(crate) kind: Kind,
    /// The attribute's arguments, such as `base = "common"` or `hooks`.
    pub(crate) args: Vec<Meta>,
    /// The struct's other attributes, kept as written.
    pub(crate) attrs: Vec<Attribute>,
    /// A model's `#[view(..)]` attributes, taken out of `attrs`, in order
    /// (step 07): each declares a view of the model.
    pub(crate) views: Vec<Attribute>,
    /// The struct's visibility.
    pub(crate) vis: Visibility,
    /// The struct's name.
    pub(crate) ident: Ident,
    /// The struct's generics.
    pub(crate) generics: syn::Generics,
    /// The fields, in declaration order.
    pub(crate) fields: Vec<FieldIr>,
}

/// One field.
pub(crate) struct FieldIr {
    /// Its position among the struct's fields.
    pub(crate) index: usize,
    /// The arguments of its `#[col(..)]` attributes, in order.
    pub(crate) col: Vec<Meta>,
    /// Its other attributes, kept as written.
    pub(crate) attrs: Vec<Attribute>,
    /// Its visibility.
    pub(crate) vis: Visibility,
    /// Its name.
    pub(crate) ident: Ident,
    /// Its type, as written.
    pub(crate) ty: Type,
    /// The type the struct declares and generated code names, when it isn't
    /// `ty`: a base's field, as `<Base as morm::__private::BaseField<I>>::Ty`,
    /// so it resolves where the base is written (step 06).
    pub(crate) emit_ty: Option<Type>,
    /// For a base's field, the base's path and the field's position in it,
    /// through which what its options name resolves where the base is
    /// written (step 06): `<Base as morm::__private::BaseFk<I>>` for its
    /// `fk`.
    pub(crate) base: Option<(syn::Path, usize)>,
}

impl StructIr {
    /// Parses `item`, the struct under the attribute, with `args`, the
    /// attribute's arguments.
    pub(crate) fn parse(kind: Kind, args: TokenStream, item: TokenStream) -> syn::Result<Self> {
        let args = Punctuated::<Meta, Token![,]>::parse_terminated.parse2(args)?;
        let item: ItemStruct = syn::parse2(item)?;
        let named = match item.fields {
            Fields::Named(named) => named,
            other => {
                return Err(syn::Error::new(
                    other.span(),
                    format!("{} needs a struct with named fields", kind.attribute()),
                ));
            }
        };
        let (views, attrs) = match kind {
            Kind::Model => item.attrs.into_iter().partition(is_view),
            _ => (Vec::new(), item.attrs),
        };
        Ok(StructIr {
            kind,
            args: args.into_iter().collect(),
            attrs,
            views,
            vis: item.vis,
            ident: item.ident,
            generics: item.generics,
            fields: fields_ir(named)?,
        })
    }
}

/// Whether `attr` is `#[view(..)]` or `#[morm::view(..)]`.
pub(crate) fn is_view(attr: &Attribute) -> bool {
    let path = attr.path();
    path.is_ident("view")
        || (path.segments.len() == 2
            && path.segments[0].ident == "morm"
            && path.segments[1].ident == "view")
}

/// Named fields, each with its `#[col(..)]` arguments taken out.
pub(crate) fn fields_ir(named: syn::FieldsNamed) -> syn::Result<Vec<FieldIr>> {
    let mut fields = Vec::with_capacity(named.named.len());
    for (index, field) in named.named.into_iter().enumerate() {
        let mut col = Vec::new();
        let mut attrs = Vec::new();
        for attr in field.attrs {
            if attr.path().is_ident("col") {
                col.extend(attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?);
            } else {
                attrs.push(attr);
            }
        }
        let ident = field.ident.expect("named fields have names");
        fields.push(FieldIr {
            index,
            col,
            attrs,
            vis: field.vis,
            ident,
            ty: field.ty,
            emit_ty: None,
            base: None,
        });
    }
    Ok(fields)
}

impl StructIr {
    /// The struct as written, but for its fields' `#[col]` attributes.
    pub(crate) fn struct_tokens(&self) -> TokenStream {
        let (attrs, vis, ident, generics) = (&self.attrs, &self.vis, &self.ident, &self.generics);
        let where_clause = &generics.where_clause;
        let fields = self.fields.iter().map(|f| {
            let (attrs, vis, ident) = (&f.attrs, &f.vis, &f.ident);
            let ty = f.emit_ty.as_ref().unwrap_or(&f.ty);
            quote::quote!(#(#attrs)* #vis #ident: #ty)
        });
        quote::quote!(
            #(#attrs)*
            #vis struct #ident #generics #where_clause {
                #(#fields,)*
            }
        )
    }
}

/// The key a `Meta` item sets, such as `base` in `base = "common"`, or `None`
/// for a path that isn't one plain name.
pub(crate) fn key(meta: &Meta) -> Option<&Ident> {
    meta.path().get_ident()
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use super::*;

    #[test]
    fn a_struct_parses_into_its_parts() {
        let ir = StructIr::parse(
            Kind::Model,
            quote!(base = "common", hooks),
            quote! {
                /// Products.
                #[derive(Debug)]
                pub struct Product {
                    #[col(sql = "char(5)", unique)]
                    #[doc = "The code."]
                    pub code: String,
                    pub price: Option<i64>,
                }
            },
        )
        .unwrap();
        assert_eq!(ir.kind, Kind::Model);
        assert_eq!(ir.ident, "Product");
        assert!(matches!(ir.vis, Visibility::Public(_)));
        assert!(ir.generics.params.is_empty());
        let keys: Vec<_> = ir
            .args
            .iter()
            .map(|m| key(m).unwrap().to_string())
            .collect();
        assert_eq!(keys, ["base", "hooks"]);
        assert_eq!(ir.attrs.len(), 2, "the doc comment and the derive are kept");
        assert_eq!(ir.fields.len(), 2);
        let code = &ir.fields[0];
        assert_eq!(
            (code.index, code.ident.to_string()),
            (0, "code".to_string())
        );
        let col: Vec<_> = code
            .col
            .iter()
            .map(|m| key(m).unwrap().to_string())
            .collect();
        assert_eq!(col, ["sql", "unique"]);
        assert_eq!(code.attrs.len(), 1, "#[col] is taken out, the doc kept");
        let price = &ir.fields[1];
        assert!(price.col.is_empty());
        let ty = &price.ty;
        assert_eq!(quote!(#ty).to_string(), quote!(Option<i64>).to_string());
        assert!(matches!(price.vis, Visibility::Public(_)));
    }

    #[test]
    fn several_col_attributes_join_in_order() {
        let ir = StructIr::parse(
            Kind::View,
            quote!(),
            quote!(
                struct V {
                    #[col(a)]
                    #[col(b, c = 1)]
                    x: i32,
                }
            ),
        )
        .unwrap();
        let col: Vec<_> = ir.fields[0]
            .col
            .iter()
            .map(|m| key(m).unwrap().to_string())
            .collect();
        assert_eq!(col, ["a", "b", "c"]);
    }

    #[test]
    fn only_a_struct_with_named_fields_is_taken() {
        for item in [
            quote!(
                struct T(i32);
            ),
            quote!(
                struct U;
            ),
        ] {
            let err = StructIr::parse(Kind::Model, quote!(), item).err().unwrap();
            assert_eq!(err.to_string(), "#[model] needs a struct with named fields");
        }
        assert!(
            StructIr::parse(
                Kind::View,
                quote!(),
                quote!(
                    enum E {
                        A,
                    }
                )
            )
            .is_err()
        );
    }

    #[test]
    fn bad_arguments_are_refused() {
        assert!(
            StructIr::parse(
                Kind::Model,
                quote!(= 1),
                quote!(
                    struct S {
                        a: i32,
                    }
                )
            )
            .is_err()
        );
        assert!(
            StructIr::parse(
                Kind::Model,
                quote!(),
                quote!(
                    struct S {
                        #[col(= 1)]
                        a: i32,
                    }
                )
            )
            .is_err()
        );
    }
}
