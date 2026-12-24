//! The expansion layout: `#[model]` and `#[view]` run one module per feature.
//!
//! Each model step adds its feature as a module of its own and one entry in
//! [`FEATURES`]; it doesn't edit another feature's code or a shared function.
//! An entry names the attribute keys its module reads, so a key no feature
//! owns is refused here, once, for every feature.
//!
//! `model_core` writes the model's metadata and its readers, and takes two
//! hooks from the features for them (`contracts.md`, "Expansion layout"):
//! each feature's column constraints, which it collects from every feature,
//! and the row reader, which at most one feature gives. A field's column type
//! and `F`'s casts come from `SqlType` and `morm::__private::Probe`, which a
//! step extends in `morm`.

use proc_macro2::TokenStream;
use quote::quote;

use crate::ir::{Kind, StructIr, key};
use crate::model_core::{ColDef, ModelDef};

/// One feature of the expansion.
pub(crate) struct Feature {
    /// The feature's name, for messages.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "no message names a feature yet")
    )]
    pub(crate) name: &'static str,
    /// The attributes it runs under.
    pub(crate) kinds: &'static [Kind],
    /// The `#[model(..)]` or `#[view(..)]` keys it reads.
    pub(crate) args: &'static [&'static str],
    /// The `#[col(..)]` keys it reads.
    pub(crate) col: &'static [&'static str],
    /// Appends the feature's items to the expansion.
    pub(crate) expand: fn(&StructIr, &mut TokenStream) -> syn::Result<()>,
    /// A model's column constraints the feature adds to its metadata, each
    /// an `Option<morm::__private::meta::ConstraintMeta>` const expression,
    /// `None` where a column needs none: [`no_constraints`] for none.
    /// `model_core` collects them from every model feature, in order.
    pub(crate) constraints: fn(&ModelDef) -> Vec<TokenStream>,
    /// How a model's readers read a field from a row, if this feature owns
    /// it. At most one feature does.
    pub(crate) reader: Option<Reader>,
}

/// The row reader a feature gives `model_core`.
pub(crate) struct Reader {
    /// Reads a column's field, of type `ty` (the second argument), from
    /// `row` at a position or a name (the third), as an expression of the
    /// field's type that returns early with the error; with the fourth,
    /// through the decoder for whichever type of the column's family the
    /// row holds, as `from_row_as` reads (R-1103).
    pub(crate) read: fn(&ColDef, &TokenStream, &TokenStream, bool) -> TokenStream,
    /// What each reader's body starts with, such as a trait in scope.
    pub(crate) scope: fn() -> TokenStream,
}

/// A feature's [`Feature::constraints`] when it adds none.
pub(crate) fn no_constraints(_: &ModelDef) -> Vec<TokenStream> {
    Vec::new()
}

/// Every model feature's column constraints for `def`, in feature order.
pub(crate) fn constraints(def: &ModelDef) -> Vec<TokenStream> {
    FEATURES
        .iter()
        .filter(|f| f.kinds.contains(&Kind::Model))
        .flat_map(|f| (f.constraints)(def))
        .collect()
}

/// The feature that reads a field from a row, if one does.
fn reader() -> Option<&'static Reader> {
    FEATURES.iter().find_map(|f| f.reader.as_ref())
}

/// Reads `col`'s field, of type `ty`, from `row` at `at`: through the
/// feature's reader, or tokio-postgres's `try_get` with none.
pub(crate) fn read(col: &ColDef, ty: &TokenStream, at: &TokenStream, family: bool) -> TokenStream {
    match reader() {
        Some(r) => (r.read)(col, ty, at, family),
        None => quote!(row.try_get(#at).map_err(::morm::__private::pg_error)?),
    }
}

/// What each reader's body starts with.
pub(crate) fn read_scope() -> TokenStream {
    reader().map(|r| (r.scope)()).unwrap_or_default()
}

/// The features, in the order their items are written. Each model step adds
/// its own entry.
pub(crate) const FEATURES: &[Feature] = &[
    crate::model_core::FEATURE,
    crate::model_types::FEATURE,
    crate::schema::FEATURE,
    crate::rules::FEATURE,
    crate::views::FEATURE,
    crate::groups::FEATURE,
];

/// The whole expansion of `ir`.
pub(crate) fn expand(ir: &StructIr) -> syn::Result<TokenStream> {
    expand_with(ir, FEATURES)
}

fn expand_with(ir: &StructIr, features: &[Feature]) -> syn::Result<TokenStream> {
    let running: Vec<&Feature> = features
        .iter()
        .filter(|f| f.kinds.contains(&ir.kind))
        .collect();
    let mut errors: Option<syn::Error> = None;
    let mut refuse = |e: syn::Error| match &mut errors {
        Some(all) => all.combine(e),
        None => errors = Some(e),
    };
    for meta in &ir.args {
        if !owned(meta, running.iter().flat_map(|f| f.args)) {
            refuse(syn::Error::new_spanned(
                meta,
                format!("{} doesn't take this argument", ir.kind.attribute()),
            ));
        }
    }
    for field in &ir.fields {
        for meta in &field.col {
            if !owned(meta, running.iter().flat_map(|f| f.col)) {
                refuse(syn::Error::new_spanned(
                    meta,
                    "#[col] doesn't take this argument",
                ));
            }
        }
    }
    let mut out = TokenStream::new();
    for feature in &running {
        if let Err(e) = (feature.expand)(ir, &mut out) {
            refuse(e);
        }
    }
    match errors {
        Some(e) => Err(e),
        None => Ok(out),
    }
}

fn owned<'a>(meta: &syn::Meta, mut keys: impl Iterator<Item = &'a &'static str>) -> bool {
    key(meta).is_some_and(|k| keys.any(|owned| k == owned))
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use super::*;

    fn parse(kind: Kind, args: TokenStream, item: TokenStream) -> StructIr {
        StructIr::parse(kind, args, item).unwrap()
    }

    fn table(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
        let ident = &ir.ident;
        out.extend(quote!(
            const TABLE: &str = stringify!(#ident);
        ));
        Ok(())
    }

    fn columns(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
        let n = ir.fields.len();
        out.extend(quote!(const COLUMNS: usize = #n;));
        Ok(())
    }

    fn refuses(_: &StructIr, _: &mut TokenStream) -> syn::Result<()> {
        Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "refused by its feature",
        ))
    }

    const TABLE: Feature = Feature {
        name: "table",
        kinds: &[Kind::Model, Kind::View],
        args: &["schema"],
        col: &[],
        expand: table,
        constraints: no_constraints,
        reader: None,
    };
    const COLUMNS: Feature = Feature {
        name: "columns",
        kinds: &[Kind::Model],
        args: &[],
        col: &["sql"],
        expand: columns,
        constraints: no_constraints,
        reader: None,
    };

    #[test]
    fn steps_04_to_09_register_their_features() {
        let names: Vec<_> = FEATURES.iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            [
                "model core",
                "model types",
                "bases and indexes",
                "rules",
                "views",
                "groups"
            ]
        );
        // S5-7: one feature owns the reader; constraints come from each.
        let readers: Vec<_> = FEATURES
            .iter()
            .filter(|f| f.reader.is_some())
            .map(|f| f.name)
            .collect();
        assert_eq!(readers, ["model types"]);
        let ir = parse(
            Kind::Model,
            quote!(),
            quote!(
                struct S {
                    a: i32,
                }
            ),
        );
        assert!(!expand(&ir).unwrap().is_empty());
        // A key no step has built yet is still refused.
        let ir = parse(
            Kind::Model,
            quote!(colour = "red"),
            quote!(
                struct S {
                    a: i32,
                }
            ),
        );
        assert!(expand(&ir).is_err());
    }

    #[test]
    fn each_feature_appends_its_items_in_order() {
        let ir = parse(
            Kind::Model,
            quote!(schema = "shop"),
            quote!(
                struct S {
                    #[col(sql = "int8")]
                    a: i64,
                }
            ),
        );
        let out = expand_with(&ir, &[TABLE, COLUMNS]).unwrap();
        assert_eq!(
            out.to_string(),
            quote!(
                const TABLE: &str = stringify!(S);
                const COLUMNS: usize = 1usize;
            )
            .to_string()
        );
        assert_eq!([TABLE.name, COLUMNS.name], ["table", "columns"]);
    }

    #[test]
    fn a_feature_runs_only_under_its_attributes() {
        let ir = parse(
            Kind::View,
            quote!(),
            quote!(
                struct V {
                    a: i64,
                }
            ),
        );
        let out = expand_with(&ir, &[TABLE, COLUMNS]).unwrap();
        assert_eq!(
            out.to_string(),
            quote!(
                const TABLE: &str = stringify!(V);
            )
            .to_string()
        );
    }

    #[test]
    fn a_key_no_feature_reads_is_refused_with_every_other() {
        let ir = parse(
            Kind::Model,
            quote!(schema = "shop", colour = "red"),
            quote!(
                struct S {
                    #[col(sql = "int8", shade)]
                    a: i64,
                }
            ),
        );
        let err = expand_with(&ir, &[TABLE, COLUMNS]).err().unwrap();
        let messages: Vec<_> = err.into_iter().map(|e| e.to_string()).collect();
        assert_eq!(
            messages,
            [
                "#[model] doesn't take this argument",
                "#[col] doesn't take this argument"
            ]
        );
        // A key only a model feature reads is refused under #[view].
        let ir = parse(
            Kind::View,
            quote!(),
            quote!(
                struct V {
                    #[col(sql = "int8")]
                    a: i64,
                }
            ),
        );
        assert!(expand_with(&ir, &[TABLE, COLUMNS]).is_err());
    }

    #[test]
    fn a_feature_error_is_reported_beside_the_others() {
        let refusing = Feature {
            name: "refusing",
            kinds: &[Kind::Model],
            args: &[],
            col: &[],
            expand: refuses,
            constraints: no_constraints,
            reader: None,
        };
        let ir = parse(
            Kind::Model,
            quote!(odd),
            quote!(
                struct S {
                    a: i64,
                }
            ),
        );
        let err = expand_with(&ir, &[refusing]).err().unwrap();
        let messages: Vec<_> = err.into_iter().map(|e| e.to_string()).collect();
        assert_eq!(
            messages,
            [
                "#[model] doesn't take this argument",
                "refused by its feature"
            ]
        );
    }
}
