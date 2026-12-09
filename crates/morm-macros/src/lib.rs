//! Procedural macros for morm.
//!
//! Step 03 froze two things here that the model steps share:
//!
//! - `ir`, the field IR: the parsed form of `#[model]`, `#[view]` and their
//!   fields' `#[col]`, which every model step reads.
//! - `expand`, the expansion layout: `#[model]` runs one module per feature,
//!   listed in `expand::FEATURES`, so a model step adds its module and one
//!   line there, and doesn't edit a shared function.
//!
//! Step 04 adds `#[model]` itself and its core feature, `model_core`.

mod expand;
mod ir;
mod model_core;

use proc_macro::TokenStream;

use crate::ir::{Kind, StructIr};

/// Makes a plain struct a model: one table's row type, with everything it
/// needs generated at compile time.
///
/// ```ignore
/// #[morm::model(table = "products", ordering = "name, -price")]
/// pub struct Product {
///     #[col(pk)]
///     pub id: i64,
///     #[col(sql = "varchar(255)", was = "title")]
///     pub name: String,
///     #[col(default = "true")]
///     pub active: bool,
/// }
/// ```
///
/// Model options: `table`, `keep_case`, `ordering`, `was`, `no_default`.
/// Field options, in `#[col(..)]`: `sql`, `default`, `pk`, `not_null`,
/// `expr`, `generated`, `identity`, `deprecated`, `help`, `auto_now`,
/// `db_set`, `name`, `keep_case`, `was`.
///
/// It generates `Product::F`, the SQL constants (`SELECT`, `GET`, `INSERT`,
/// `DELETE`, `RETURNING`, `ORDER_BY`), `Default` (unless `no_default`),
/// `Product::new(..)`, `Debug`, `Serialize`, `morm::Model`, `morm::HasPk`
/// for a model with a primary key, and the schema metadata `morm-mgr`
/// reads.
#[proc_macro_attribute]
pub fn model(args: TokenStream, item: TokenStream) -> TokenStream {
    attribute(Kind::Model, args.into(), item.into()).into()
}

/// The expansion of `#[model]` or `#[view]`: the struct, as written but for
/// its `#[col]` attributes, then every feature's items, or the errors. The
/// struct is written even when there are errors, so they aren't buried under
/// errors about a missing type.
fn attribute(
    kind: Kind,
    args: proc_macro2::TokenStream,
    item: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    let ir = match StructIr::parse(kind, args, item) {
        Ok(ir) => ir,
        Err(e) => return e.to_compile_error(),
    };
    let mut out = ir.struct_tokens();
    match expand::expand(&ir) {
        Ok(items) => out.extend(items),
        Err(e) => out.extend(e.to_compile_error()),
    }
    out
}

#[cfg(test)]
mod tests;
