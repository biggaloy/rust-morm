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

mod bases;
mod expand;
mod groups;
mod ir;
mod model_core;
mod model_types;
mod pg_types;
mod rules;
mod schema;
mod sql_type;
mod views;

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
/// Model options: `table`, `schema`, `base`, `keep_case`, `ordering`,
/// `was`, `no_default`, `indexes(index(..), ..)`, `checks(name = "..", sql
/// = "..")` (or `constraint = ".."`, the whole name, in place of `name`),
/// `storage`, `extensions`, `deserialize`. Field options, in `#[col(..)]`: `sql`,
/// `sql_base` (the built-in type a domain in `sql` is over, which a foreign
/// key compares it as), `default`, `pk`, `not_null`, `expr`, `generated`, `identity`,
/// `deprecated`, `help`, `auto_now`, `db_set`, `name`, `keep_case`, `was`,
/// `unique`, `index`, `index = "hash,btree"`, `index(..)`, `deferrable`,
/// `fk = Model::field` with `on_delete`, `on_update` and `fk_name`, `check`
/// with `check_name`, `secret`, and `flatten` for a [`macro@columns`] set. A `///` doc comment on the model
/// or a field is its table's or column's comment.
///
/// `index(..)` takes `cols` (each column with `ASC`/`DESC` and `NULLS
/// FIRST`/`LAST`) or `expr`, and `unique`, `deferrable`,
/// `nulls_not_distinct`, `using`, `ops`, `filter`, `include` and `name`. A
/// unique key over plain columns is one `UNIQUE` constraint; a duplicate
/// index (one with the same columns in the same sort order, or read
/// backwards), a name used twice, an explicit name over 63 bytes, or one
/// Postgres already gives the table's own objects (the table, `{table}_pkey`,
/// a sequence's `{table}_{column}_seq`, and for a constraint a NOT NULL
/// column's `{table}_{column}_not_null`) is a compile error; generated names
/// follow `__UNQ_`, `__IDX_`, `__FK_` and `__CHK_`, shortened with a hash at
/// 63 bytes. A foreign key's column must have its target's SQL type, as
/// Postgres names it.
///
/// It generates `Product::F`, the SQL constants (`SELECT`, `GET`, `INSERT`,
/// `DELETE`, `RETURNING`, `ORDER_BY`), `Default` (unless `no_default`),
/// `Product::new(..)`, `Debug`, `Serialize`, `morm::Model`, `morm::HasPk`
/// for a model with a primary key, `Product::UK`, `pkey` for the primary key
/// and one key per unique constraint and unique index that isn't
/// deferrable, for upserts, and the
/// schema metadata `morm-mgr`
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
///
/// **Secrets.** `#[col(secret)]` marks a field, such as a password hash,
/// that `Debug` prints as `***` and `Serialize` never writes, on every
/// model, with or without views. Code can still read it, so a login can
/// check a hash: keep such a model private with Rust visibility. `Debug`
/// and `Serialize` are generated, so deriving either on a model is a
/// compile error, and so is deriving `Deserialize`.
///
/// **Deserialize.** A model has no `Deserialize`, so a request body can't be
/// parsed into it and set every column (mass assignment): parse requests
/// into a view with `input` or `patch`. `#[model(deserialize)]` opts the
/// full model in, **for trusted data only, such as a cache or a file;
/// never for a request body**, since a client could then set any column,
/// `is_admin` included. It refuses unknown fields, reads a missing `Option`
/// as `None`, and fills a `deprecated` field as `Default` does.
///
/// Wherever a body is parsed (an `input` or `patch` view, or
/// `#[model(deserialize)]`), an error for a `secret` field names the field
/// and never shows what was sent; a `Decimal` takes a string, read exactly,
/// or an integer, and refuses a JSON float, which may already have been
/// rounded; and a flattened `#[morm::columns]` set is a nested object.
///
/// **Views.** `#[view(..)]` attributes below `#[model]` declare restricted
/// models over the same table, each a plain struct of its own beside the
/// model. Return a view from public endpoints, never a full model:
///
/// ```text
/// #[morm::model(table = "users", base = "common")]
/// #[view(pub User, read_hide = "password, expires", write_hide = "expires")]
/// #[view(pub UserOut, fields = "id, name, email")]        // response body
/// #[view(pub UserIn, input = "name, email, password")]    // request body
/// #[view(pub UserPatch, patch = "name, email, bio")]      // partial update
/// pub(in crate::auth) struct UserAdmin {
///     pub name: String,
///     pub email: String,
///     #[col(secret)]
///     pub password: String,
///     pub bio: Option<String>,
///     pub expires: Option<i64>,
/// }
/// ```
///
/// A view takes its visibility and name, then one of:
///
/// - `read_hide` and `write_hide`, either or both, or neither: every field
///   but those both hide. A field only `read_hide` hides is a
///   `morm::WriteOnly<T>`: set, never read, printed or serialized. A field
///   `write_hide` hides has no `.set()` through the view's `F`.
/// - `fields`: an allow-list for reads, so a column added later stays out
///   until it's listed.
/// - `input`: an allow-list for request bodies. The view has `Deserialize`,
///   taking only those fields and refusing any other; a `secret` field is a
///   `WriteOnly<T>` in it, and a flattened set is parsed whole.
/// - `patch`: an allow-list for partial updates, each field a
///   `morm::Patch<T>`: a missing key is `Missing`, a value `Set(v)`, and
///   `null` is `Set(None)` on a nullable column and refused on a `NOT NULL`
///   one, a `#[col(not_null)] Option<T>` field included, which is a
///   `Patch<T>`. A `secret` field is a `Patch<WriteOnly<T>>`. A flattened
///   set is a `Patch<Set>`: missing, or sent whole, every key present.
///
/// `input` and `patch` can't list a primary key, identity, generated,
/// `expr`, `version`, `auto_now` or `deprecated` column, or `created_at` or
/// `updated_at`, nor a flattened set whose column is one. Each view has its own `F`, typed by the
/// view, so a hidden field is absent from both the struct and `F`; its own
/// `SELECT` and decoders, which read rows by position or by name and ignore
/// columns the view lacks; `Debug`, `Serialize` (a `secret` field never),
/// `morm::Model` and `morm::HasPk` as the model has them, and
/// `From<Model>`, with nothing the other way.
///
/// **Groups.** A field with `#[col(groups = "admin, billing")]` needs the
/// caller to be in one of those groups; a field with none is open to
/// everyone. `#[col(sudo)]` is `groups = "sudo"`. A name listed in
/// `#[model(scoped_groups = "billing, support")]` is this model's own group,
/// for its fields only, as `Model::G.billing`; any other name is a global
/// group, a field of the `G` that [`groups!`] emits, found through a plain
/// `use crate::groups::G;`, so a typo is a compile error, and a scoped
/// group with a global group's name is one too. A model with scoped groups
/// checks them against `G`, so it needs `G` in scope. `#[model(groups =
/// "staff")]` and `#[model(sudo)]` put every field without groups of its own
/// into those global groups. `#[view(pub Moderator, groups = "moderator")]`
/// is a view of the ungrouped fields and that group's, of either kind.
/// `Model::groups()` lists the model's groups and
/// `Model::group_fields("billing")` a group's fields.
#[proc_macro_attribute]
pub fn model(args: TokenStream, item: TokenStream) -> TokenStream {
    attribute(Kind::Model, args.into(), item.into()).into()
}

/// Maps a Rust enum to `text` with a CHECK constraint: the recommended form
/// of an enum column, because adding or removing a value is an ordinary
/// migration (R-0187).
///
/// ```text
/// #[derive(morm::TextEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
/// pub enum Status {
///     #[default]
///     Pending,
///     AwaitingPayment,
///     #[text_enum(unknown)]
///     Other,
/// }
/// ```
///
/// Each unit variant is stored as its Rust spelling, `Pending` as `Pending`
/// (R-1055), not snake_case as a `PgEnum` label is. A field of the type sits
/// on `text` or `varchar`, and `#[model]` writes a CHECK on the column,
/// `__CHK_{table}_{column}_enum__`, listing those spellings, into its schema
/// metadata. A stored value the binary doesn't know is
/// `Error::UnknownEnumValue`, with the type's name and the value; or, with
/// `#[text_enum(unknown)]` on one unit variant, that variant, which has no
/// label and returns `Error::Validation` when written (R-1056). Serializing
/// that variant is an error too, so a row read through it can't be returned
/// as JSON as it is: map the variant first, or return a view without the
/// field.
#[proc_macro_derive(TextEnum, attributes(text_enum))]
pub fn derive_text_enum(input: TokenStream) -> TokenStream {
    pg_types::derive(pg_types::Derive::TextEnum, input.into()).into()
}

/// Maps a Rust enum to a Postgres enum type that already exists: morm
/// doesn't create or change it (R-0188, R-0961). Prefer [`macro@TextEnum`]:
/// removing or reordering a Postgres enum value means replacing the whole
/// type.
///
/// ```text
/// #[derive(morm::PgEnum, Clone, Copy, Debug, PartialEq, Eq)]
/// #[pg_type(name = "billing.order_state")]
/// pub enum OrderState {
///     New,
///     AwaitingPayment,                 // awaiting_payment
///     #[pg_enum(value = "paid", was = "settled")]
///     Paid,
///     #[pg_enum(unknown)]
///     Other,
/// }
/// ```
///
/// The type's name is the snake_case of the Rust name, `OrderState` as
/// `order_state`, or `#[pg_type(name = "..")]`, with a schema before a `.`
/// (R-0976). A variant's label is the snake_case of its name, or `#[pg_enum(value
/// = "..")]`; a label that is empty, over 63 bytes, repeated or starts with
/// `_morm_` is a compile error (R-0977). `#[pg_enum(was = "old")]` decodes an
/// old label to the variant too, and writes the current one; a current label
/// beats any `was` (R-0980). A label the binary doesn't know is
/// `Error::UnknownEnumValue`, or the `#[pg_enum(unknown)]` variant, which has
/// no label and returns `Error::Validation` when written (R-0979), and whose
/// serialization is an error, as [`macro@TextEnum`]'s is.
///
/// A value is sent as `text` cast to the type's name, and a column is read as
/// `::text`, so no OID is looked up or sent and an `ADD VALUE` or a type swap
/// can't leave one stale (R-0978, R-1241).
#[proc_macro_derive(PgEnum, attributes(pg_enum, pg_type))]
pub fn derive_pg_enum(input: TokenStream) -> TokenStream {
    pg_types::derive(pg_types::Derive::PgEnum, input.into()).into()
}

/// Maps a one-field struct, such as `pub struct Email(pub String);`, to a
/// Postgres domain over its field's type that already exists: morm doesn't
/// create or change it (R-0961).
///
/// It's named as [`macro@PgEnum`]'s type is, with `#[pg_type(name = "..")]`.
/// A value is sent as its base type's carrier cast to the domain's name, and
/// read as its base type, as Postgres sends it, or as `::text` when the inner
/// type has a text form, so a base morm doesn't map, such as `citext`, is
/// never looked up; an inner type with neither, on a base that isn't a
/// Postgres built-in, is a compile error naming it. A list of a domain over
/// another domain reads as the base's array. A domain over a list type, such
/// as `pub struct Tags(pub Vec<String>);` on a domain over `text[]`, is a
/// field of its own, read as its base's array; a list of one would be a list
/// of lists, a compile error naming the domain. A foreign key compares the
/// column as its base type, so a domain id over `bigint` may point at a
/// `bigint` key. A plain `String` binds to a text domain's column too (T-0142),
/// but a `PgDomain` field names the domain in every cast, so Postgres checks
/// the domain's constraints on a free value as well.
#[proc_macro_derive(PgDomain, attributes(pg_type))]
pub fn derive_pg_domain(input: TokenStream) -> TokenStream {
    pg_types::derive(pg_types::Derive::PgDomain, input.into()).into()
}

/// Maps a struct with named fields, one per attribute in order, to a Postgres
/// composite type that already exists: morm doesn't create or change it
/// (R-0961).
///
/// It's named as [`macro@PgEnum`]'s type is, with `#[pg_type(name = "..")]`.
/// A value is sent as its text form, `(a,b)`, cast to the type's name, and a
/// column is read as `::text` and parsed with no lookup (R-1241). A field may
/// be an integer other than `u8`, a float, `bool`, `String`, `Box<str>`,
/// `Decimal`, `morm::Numeric`, `Uuid`, `morm::Timestamp`, a `time` (or, with
/// the `chrono` feature, chrono) date, time or timestamp, another derived
/// type, or an `Option` or a `Vec` of one (R-1308). A byte list, such as
/// `Vec<u8>`, is `bytea` everywhere else in morm and can't be a field: it's a
/// compile error naming the field. A time is read from Postgres's ISO text,
/// `DateStyle`'s default; another `DateStyle` is an error naming it. A time
/// is written with `+00`, a naive one as its wall time in UTC, so a
/// `timestamptz` attribute stores the same value in any session `TimeZone`.
///
/// morm never reads the composite's attribute types, so nothing checks a
/// field's type against its attribute's unless the field names it with
/// `#[pg_composite(sql = "..")]`, the attribute's type as it was created,
/// checked at compile time as a model field's `sql` is, and refusing too a
/// type whose text form the attribute reads as another value: an integer on
/// `uuid`, an `f32` on `float8`. Give each field a type its attribute maps
/// to inside a composite, as elsewhere in morm but `uuid` only to `Uuid` and
/// `float8` only to `f64`: a time on a narrower attribute loses the rest of
/// its value when written, with no error (an instant on `date` keeps only
/// the date, on `time` only the time of day; a time on `timetz` takes the
/// session's offset), and only the read afterwards fails; an `f64` on
/// `real` is rounded; a `u128` on `uuid` is written as decimal digits, which
/// `uuid` reads as hex, so a 32-digit value is stored as another UUID; an
/// `f32` on `float8` is stored as the `float8` nearest its decimal text. A
/// `PgDomain` field is written as its inner type's text, and nothing checks
/// its domain's base type.
#[proc_macro_derive(PgComposite, attributes(pg_type, pg_composite))]
pub fn derive_pg_composite(input: TokenStream) -> TokenStream {
    pg_types::derive(pg_types::Derive::PgComposite, input.into()).into()
}

/// Declares a view of a model: written below `#[model]` on the model's own
/// struct, which reads it, since an attribute macro can't read another
/// struct's fields. See [`macro@model`]. Anywhere else, it's a compile
/// error saying so.
#[proc_macro_attribute]
pub fn view(args: TokenStream, item: TokenStream) -> TokenStream {
    let _ = args;
    let mut out = proc_macro2::TokenStream::from(item);
    out.extend(
        syn::Error::new(
            proc_macro2::Span::call_site(),
            "#[view(..)] goes below #[model] on the model's struct, which writes the view: \
             #[model(..)] first, then each #[view(..)]",
        )
        .to_compile_error(),
    );
    out.into()
}

/// Declares the app's global groups: call it once per app, in any module,
/// and in a crate every model's crate depends on when models span several.
///
/// ```text
/// // src/groups.rs
/// morm::groups!(admin, staff, moderator);   // sudo is always included
///
/// // src/users/mod.rs
/// use crate::groups::G;
/// ```
///
/// It emits `G`, a constant with one `morm::GlobalGroup<Mask>` field per
/// group, numbered in the order listed with `sudo` as bit 0, and `Mask`,
/// the app's mask, holding the fewest 64-bit words that fit the groups. Bit
/// numbers change when the list does, so store group names and convert
/// them with `Mask::from_names`, where an unknown name is an error.
#[proc_macro]
pub fn groups(input: TokenStream) -> TokenStream {
    groups::global_groups(input.into()).into()
}

/// Makes a plain struct a base: fields, indexes and an `ordering` that
/// models take as their own with `#[model(base = ..)]`.
///
/// ```text
/// #[morm::base(base = "common_uuid")]        // a base can extend another base
/// pub struct Tenanted {
///     #[col(fk = Tenant::id, index)]
///     pub tenant_id: Uuid,
/// }
///
/// #[morm::model(table = "invoices", base = Tenanted)]
/// pub struct Invoice { pub total: i64 }      // invoice.tenant_id is a plain field
/// ```
///
/// The fields become real fields of the model, with every `#[col]` option,
/// so there's no nested struct and no runtime cost. A field defined in both
/// the base and the model is a compile error. A base takes `base`,
/// `indexes` and `ordering`, and works across crates; what its fields name,
/// their types, a foreign key's target and a flattened set, resolves where
/// the base is written. The built-in bases (`"common"`,
/// `"common_uuid"`, `"pk_only"`, `"pk_uuid_only"`) are bases like this one.
#[proc_macro_attribute]
pub fn base(args: TokenStream, item: TokenStream) -> TokenStream {
    let site = proc_macro::Span::call_site();
    let salt = salt(&format!(
        "{}:{}:{}",
        site.file(),
        site.line(),
        site.column()
    ));
    bases::base(args.into(), item.into(), &salt).into()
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
/// `default`, `not_null`, `name`, `keep_case`, `help` and `was`, and never
/// `secret`, so a secret is always a model's own field. It generates
/// `Debug`, `Serialize` and `Deserialize` for the set, the last refusing
/// unknown fields and holding only where every field's type has
/// `Deserialize`, and a hidden constructor the model builds it with, so its
/// fields' types and visibility are the set's own business.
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
    let mut ir = match StructIr::parse(kind, args.clone(), item.clone()) {
        Ok(ir) => ir,
        Err(e) => return e.to_compile_error(),
    };
    if let Some(call) = bases::callback(&ir, &args, &item) {
        return call;
    }
    if let Some(call) = model_core::flatten_callback(&ir, &args, &item) {
        return call;
    }
    if kind == Kind::Model
        && let Err(e) = bases::splice(&mut ir)
    {
        let mut out = ir.struct_tokens();
        out.extend(e.to_compile_error());
        return out;
    }
    let mut out = ir.struct_tokens();
    match expand::expand(&ir) {
        Ok(items) => out.extend(items),
        Err(e) => out.extend(e.to_compile_error()),
    }
    out
}

#[cfg(test)]
mod schema_tests;
#[cfg(test)]
mod tests;
