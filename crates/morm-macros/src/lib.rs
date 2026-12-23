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
//! Step 04 adds `#[model]` itself and its core feature, `model_core`; step
//! 05 adds type inference and decoding, `model_types`.

mod expand;
mod ir;
mod model_core;
mod model_types;
mod rules;
mod sql_type;

use proc_macro::TokenStream;

use crate::ir::{Kind, StructIr};

/// Makes a plain struct a model: one table's row type, with everything it
/// needs generated at compile time.
///
/// ```text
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
/// `db_set`, `name`, `keep_case`, `was`, and `flatten` for a
/// [`macro@columns`] set.
///
/// It generates `Product::F`, the SQL constants (`SELECT`, `GET`, `INSERT`,
/// `DELETE`, `RETURNING`, `ORDER_BY`), `Default` (unless `no_default`),
/// `Product::new(..)`, `Debug`, `Serialize`, `morm::Model`, `morm::HasPk`
/// for a model with a primary key, and the schema metadata `morm-mgr`
/// reads.
///
/// A numeric literal `default` reaches any type that holds it exactly, and
/// one it can't hold is a compile error. Every field `new` doesn't take and
/// has no literal default for (`db_set`, `identity`, `generated` and `expr`
/// fields), and every `deprecated` field, is filled with its type's
/// `Default`, so its type needs one; `morm::Timestamp`'s is the epoch. A
/// field wrapped in `morm::OrDefault<T>` takes `T`'s nullability, and starts
/// as `OrDefault::Default`, which `new` never takes. A literal default
/// Postgres would store changed is a compile error: a number past a
/// `numeric(p, s)` column's scale, which Postgres rounds, and a quoted string
/// a `char(n)` column would pad or cut, or a `varchar(n)` column would cut,
/// in any spelling of the type. A float takes a literal in its range, by
/// value. A `morm::WriteOnly<T>` field is a compile
/// error: a model reads every field, so a write-only one belongs in a view.
#[proc_macro_attribute]
pub fn model(args: TokenStream, item: TokenStream) -> TokenStream {
    attribute(Kind::Model, args.into(), item.into()).into()
}

/// Makes a plain struct a reusable set of columns, which a model embeds with
/// `#[col(flatten)]`.
///
/// ```text
/// #[morm::columns]
/// pub struct Address {
///     pub city: String,
///     #[col(sql = "varchar(10)")]
///     pub zip: String,
/// }
///
/// #[morm::model]
/// pub struct Order {
///     #[col(pk)]
///     pub id: i64,
///     #[col(flatten)]
///     pub shipping: Address,   // columns shipping_city and shipping_zip
///     #[col(flatten)]
///     pub billing: Address,    // billing_city and billing_zip
/// }
/// ```
///
/// Each column is named `<field>_<column>`, checked as any column name is,
/// and reached as `Order::F.shipping.city`. Beside `flatten`, `name = ".."`
/// gives the columns another prefix than the field's name, and `was = ".."`
/// the prefix they had, a rename hint for each column. A set's fields take
/// `sql`,
/// `default`, `not_null`, `name`, `keep_case`, `help` and `was`. It
/// generates `Debug` and `Serialize` for the set, and a hidden constructor
/// the model builds it with, so its fields' types and visibility are the
/// set's own business.
#[proc_macro_attribute]
pub fn columns(args: TokenStream, item: TokenStream) -> TokenStream {
    let site = proc_macro::Span::call_site();
    let salt = salt(&format!(
        "{}:{}:{}",
        site.file(),
        site.line(),
        site.column()
    ));
    column_set(args.into(), item.into(), &salt).into()
}

/// A short hash of where an attribute is written, so two sets of one name in
/// one crate get different macro names at the crate root (FNV-1a).
fn salt(site: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in site.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The expansion of `#[morm::columns]`.
fn column_set(
    args: proc_macro2::TokenStream,
    item: proc_macro2::TokenStream,
    salt: &str,
) -> proc_macro2::TokenStream {
    let ir = match StructIr::parse(Kind::Columns, args, item) {
        Ok(ir) => ir,
        Err(e) => return e.to_compile_error(),
    };
    let mut out = ir.struct_tokens();
    match model_core::columns(&ir, salt) {
        Ok(items) => out.extend(items),
        Err(e) => out.extend(e.to_compile_error()),
    }
    out
}

/// The expansion of `#[model]` or `#[view]`: the struct, as written but for
/// its `#[col]` attributes, then every feature's items, or the errors. The
/// struct is written even when there are errors, so they aren't buried under
/// errors about a missing type. A model that flattens a set first asks the
/// set's macro for its fields, which calls the attribute back with them.
fn attribute(
    kind: Kind,
    args: proc_macro2::TokenStream,
    item: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    let ir = match StructIr::parse(kind, args.clone(), item.clone()) {
        Ok(ir) => ir,
        Err(e) => return e.to_compile_error(),
    };
    if let Some(call) = model_core::flatten_callback(&ir, &args, &item) {
        return call;
    }
    let mut out = ir.struct_tokens();
    match expand::expand(&ir) {
        Ok(items) => out.extend(items),
        Err(e) => out.extend(e.to_compile_error()),
    }
    out
}

#[cfg(test)]
mod tests;
