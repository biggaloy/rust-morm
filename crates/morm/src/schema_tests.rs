//! Step 06's end-to-end check, in morm's own tests so the schema metadata is
//! compiled in (`__model_meta!` keeps it under `cfg(test)` as under
//! `cfg(morm_mgr)`): models with every index form and base compile, their
//! metadata matches what's expected word for word, and the generated names
//! follow python-morm's convention, including the hashed long form.
//! `tests/tests/schema.rs` builds the tables from this metadata on Postgres.

use morm_core::meta::{ConstraintKind, ConstraintMeta, IndexMeta, ModelMeta};
use morm_core::names::{NameKind, fit_name, object_name};

use crate::{Column, HasPk, Key, Model, Timestamp, UniqueKey, Uuid, base, model};

/// A tenant, on the UUID base.
#[model(table = "tenants", base = "common_uuid")]
pub struct Tenant {
    #[col(unique)]
    pub name: String,
}

/// A base extending a base (R-0139): its fields, index and ordering reach
/// every model that uses it.
#[base(
    base = "common_uuid",
    indexes(index(cols = "tenant_id, created_at")),
    ordering = "created_at"
)]
pub struct Tenanted {
    /// The tenant the row belongs to.
    #[col(fk = Tenant::id, index, on_delete = "cascade")]
    pub tenant_id: Uuid,
    #[col(help = "who made it")]
    pub created_by: Option<Uuid>,
}

/// An invoice.
#[model(table = "invoices", base = Tenanted)]
pub struct Invoice {
    pub total: i64,
}

/// A category, on the default base, with a self-referencing key.
#[model(table = "categories", base = "common", schema = "shop")]
pub struct Category {
    #[col(fk = Category::id, on_delete = "set null", deferrable)]
    pub parent_id: Option<i64>,
}

/// Products for sale.
#[model(
    table = "products",
    base = "common",
    schema = "shop",
    extensions = "pg_trgm, btree_gin",
    storage = "fillfactor=90",
    checks(name = "stock_positive", sql = "stock >= 0"),
    indexes(
        index(cols = "category_id, created_at"),
        index(cols = "price DESC NULLS LAST, id"),
        index(cols = "sku", using = "hash"),
        index(cols = "attrs", using = "gin", ops = "jsonb_path_ops"),
        index(cols = "created_at", using = "brin"),
        index(cols = "email", unique, filter = "deleted_at IS NULL"),
        index(expr = "lower(email)", unique),
        index(cols = "vendor_id", include = "price, stock"),
        index(name = "products_search_idx", cols = "name, sku"),
        index(cols = "vendor_id, sku", unique, nulls_not_distinct),
    )
)]
pub struct Product {
    /// The product's category.
    #[col(fk = Category::id, on_update = "cascade")]
    pub category_id: i64,
    pub price: i64,
    pub sku: String,
    pub attrs: serde_json::Value,
    pub email: String,
    pub deleted_at: Option<Timestamp>,
    pub vendor_id: Option<i64>,
    pub stock: i32,
    pub name: String,
    #[col(unique)]
    pub code: String,
    #[col(index = "hash,btree")]
    pub slug: String,
    #[col(index(using = "gin", ops = "gin_trgm_ops"))]
    pub title: String,
    #[col(unique, deferrable = "initially deferred")]
    pub serial_no: String,
    #[col(check = "qty >= 0")]
    pub qty: i32,
}

/// Bare: no base, a composite key of its own (R-0134).
#[model(table = "lines")]
pub struct Line {
    #[col(pk)]
    pub order_id: i64,
    #[col(pk)]
    pub no: i32,
}

/// No key at all (R-0134, R-0137).
#[model(table = "events", base = "bare")]
pub struct Event {
    pub at: Timestamp,
}

/// Matching an existing table (R-0137, R-0136): `serial`, with explicit
/// names.
#[model(
    table = "legacy",
    indexes(index(name = "legacy_code_key", cols = "code", unique))
)]
pub struct Legacy {
    #[col(pk, sql = "serial")]
    pub id: i32,
    pub code: String,
}

/// The two smaller bases.
#[model(table = "tags", base = "pk_only")]
pub struct Tag {
    pub label: String,
}

#[model(table = "tokens", base = "pk_uuid_only")]
pub struct Token {
    pub value: String,
}

/// A table name long enough that every generated name passes 63 bytes.
#[model(table = "a_table_with_a_rather_long_name_for_testing_names")]
pub struct Long {
    #[col(pk)]
    pub id: i64,
    #[col(unique)]
    pub created_at_of_the_row: i32,
    #[col(index)]
    pub updated_at_of_the_row: i32,
    /// A `u8` gets a range CHECK, whose generated name is fitted too.
    pub small_number_column: u8,
    #[col(check = "quantity_of_items > 0")]
    pub quantity_of_items: i32,
}

fn index<'a>(meta: &'a ModelMeta, name: &str) -> &'a IndexMeta {
    meta.indexes
        .iter()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("no index {name} in {:#?}", meta.indexes))
}

fn constraint<'a>(meta: &'a ModelMeta, name: &str) -> &'a ConstraintMeta {
    meta.constraints
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no constraint {name} in {:#?}", meta.constraints))
}

fn idx(
    name: &'static str,
    key: &'static str,
    unique: bool,
    method: &'static str,
    predicate: Option<&'static str>,
    include: Option<&'static str>,
) -> IndexMeta {
    IndexMeta {
        name,
        key,
        unique,
        method,
        predicate,
        include,
        nulls_not_distinct: false,
    }
}

// covers: R-0303, R-0304, R-0305, R-0306, R-0308, R-0309, R-0310, R-0311, R-0312
// covers: R-0313, R-0314, R-0315, R-0316, R-0151, R-0164, R-0147, R-0152, R-0158
// covers: R-0159, R-0213, R-0320, R-0321, R-0322, R-0323, R-0324, R-0327, R-0127
#[test]
fn every_index_form_has_the_expected_metadata() {
    let meta = Product::__MORM_META;
    assert_eq!(meta.schema, Some("shop"));
    assert_eq!(meta.table, "products");
    assert_eq!(<Product as Model>::TABLE, "\"shop\".\"products\"");
    assert!(Product::GET.contains("FROM \"shop\".\"products\" WHERE"));
    assert_eq!(meta.comment, Some("Products for sale."));
    assert_eq!(meta.extensions, ["pg_trgm", "btree_gin"]);
    assert_eq!(meta.storage, Some("fillfactor=90"));
    let col = |n: &str| *meta.columns.iter().find(|c| c.name == n).unwrap();
    assert_eq!(col("category_id").comment, Some("The product's category."));
    let want = [
        idx(
            "__IDX_products_category_id_created_at_btree__",
            "\"category_id\", \"created_at\"",
            false,
            "btree",
            None,
            None,
        ),
        idx(
            "__IDX_products_price_id_btree__",
            "\"price\" DESC NULLS LAST, \"id\"",
            false,
            "btree",
            None,
            None,
        ),
        idx(
            "__IDX_products_sku_hash__",
            "\"sku\"",
            false,
            "hash",
            None,
            None,
        ),
        idx(
            "__IDX_products_attrs_gin__",
            "\"attrs\" jsonb_path_ops",
            false,
            "gin",
            None,
            None,
        ),
        idx(
            "__IDX_products_created_at_brin__",
            "\"created_at\"",
            false,
            "brin",
            None,
            None,
        ),
        idx(
            "__UNQ_products_email__",
            "\"email\"",
            true,
            "btree",
            Some("deleted_at IS NULL"),
            None,
        ),
        idx(
            "__UNQ_products_lower_email__",
            "(lower(email))",
            true,
            "btree",
            None,
            None,
        ),
        idx(
            "__IDX_products_vendor_id_btree__",
            "\"vendor_id\"",
            false,
            "btree",
            None,
            Some("\"price\", \"stock\""),
        ),
        idx(
            "products_search_idx",
            "\"name\", \"sku\"",
            false,
            "btree",
            None,
            None,
        ),
    ];
    for w in &want {
        assert_eq!(index(&meta, w.name), w);
    }
    // The field shortcuts.
    assert_eq!(
        index(&meta, "__IDX_products_slug_hash__").method,
        "hash",
        "`index = \"hash,btree\"` makes two"
    );
    assert_eq!(index(&meta, "__IDX_products_slug_btree__").method, "btree");
    assert_eq!(
        *index(&meta, "__IDX_products_title_gin__"),
        idx(
            "__IDX_products_title_gin__",
            "\"title\" gin_trgm_ops",
            false,
            "gin",
            None,
            None
        )
    );
    assert_eq!(meta.indexes.len(), want.len() + 3);

    // `unique` is one object, a constraint (R-0316); a composite one is named
    // by its columns.
    assert_eq!(
        *constraint(&meta, "__UNQ_products_code__"),
        ConstraintMeta {
            name: "__UNQ_products_code__",
            kind: ConstraintKind::Unique,
            definition: "UNIQUE (\"code\")",
        }
    );
    assert_eq!(
        constraint(&meta, "__UNQ_products_vendor_id_sku__").definition,
        "UNIQUE NULLS NOT DISTINCT (\"vendor_id\", \"sku\")"
    );
    assert_eq!(
        constraint(&meta, "__UNQ_products_serial_no__").definition,
        "UNIQUE (\"serial_no\") DEFERRABLE INITIALLY DEFERRED"
    );
    assert!(
        meta.indexes.iter().all(|i| !i.name.contains("code")),
        "a unique constraint isn't also an index"
    );
    // Foreign keys, typed, to a model in a schema.
    assert_eq!(
        *constraint(&meta, "__FK_products_category_id__"),
        ConstraintMeta {
            name: "__FK_products_category_id__",
            kind: ConstraintKind::ForeignKey,
            definition: "FOREIGN KEY (\"category_id\") REFERENCES \"shop\".\"categories\" (\"id\") \
                         ON UPDATE CASCADE",
        }
    );
    // A column's check and the model's checks (R-1297, R-0158, R-0326).
    assert_eq!(
        *constraint(&meta, "__CHK_products_qty__"),
        ConstraintMeta {
            name: "__CHK_products_qty__",
            kind: ConstraintKind::Check,
            definition: "CHECK (qty >= 0)",
        }
    );
    assert_eq!(
        constraint(&meta, "__CHK_products_stock_positive__").definition,
        "CHECK (stock >= 0)"
    );
    // The base's columns come first.
    let names: Vec<_> = meta.columns.iter().take(3).map(|c| c.name).collect();
    assert_eq!(names, ["id", "created_at", "updated_at"]);
}

// covers: R-0165, R-0167, R-0326, R-0325
#[test]
fn foreign_keys_and_deferrable_constraints() {
    let meta = Category::__MORM_META;
    assert_eq!(
        constraint(&meta, "__FK_categories_parent_id__").definition,
        "FOREIGN KEY (\"parent_id\") REFERENCES \"shop\".\"categories\" (\"id\") ON DELETE SET \
         NULL DEFERRABLE"
    );
    let meta = Invoice::__MORM_META;
    assert_eq!(
        constraint(&meta, "__FK_invoices_tenant_id__").definition,
        "FOREIGN KEY (\"tenant_id\") REFERENCES \"tenants\" (\"id\") ON DELETE CASCADE"
    );
}

// covers: R-0129, R-0130, R-0131, R-0132, R-0133, R-0134, R-0135, R-0138, R-0139
// covers: R-0140, R-0141, R-0143, R-0148, R-0023, R-0020, R-0021, R-0022
#[test]
fn bases_give_their_fields_indexes_and_ordering() {
    // common: an identity bigint key and the two timestamps.
    let meta = Product::__MORM_META;
    let col = |m: &ModelMeta, n: &str| *m.columns.iter().find(|c| c.name == n).unwrap();
    let id = col(&meta, "id");
    assert!(id.identity && id.sql_type == "int8" && !id.nullable);
    assert_eq!(meta.primary_key, ["id"]);
    for t in ["created_at", "updated_at"] {
        let c = col(&meta, t);
        assert_eq!(
            (c.sql_type, c.default, c.nullable),
            ("timestamptz", Some("now()"), false)
        );
    }
    assert!(Product::__MORM_AUTO_NOW.contains("\"updated_at\" = now()"));
    assert!(
        !Product::INSERT.contains("\"id\""),
        "BY DEFAULT: Postgres fills it"
    );
    // common_uuid: a UUIDv7 the app makes, and the timestamps.
    let meta = Tenant::__MORM_META;
    let id = col(&meta, "id");
    assert!(!id.identity && id.sql_type == "uuid");
    let t = Tenant::new("a".into());
    assert_eq!(t.id.get_version_num(), 7);
    assert_ne!(Tenant::default().id, Tenant::default().id);
    assert!(Tenant::INSERT.contains("\"id\""));
    // pk_only and pk_uuid_only: the key alone.
    let names = |m: &ModelMeta| m.columns.iter().map(|c| c.name).collect::<Vec<_>>();
    assert_eq!(names(&Tag::__MORM_META), ["id", "label"]);
    assert!(col(&Tag::__MORM_META, "id").identity);
    assert_eq!(names(&Token::__MORM_META), ["id", "value"]);
    assert_eq!(Token::new("v".into()).id.get_version_num(), 7);
    // bare: nothing added.
    assert_eq!(names(&Event::__MORM_META), ["at"]);
    assert_eq!(names(&Line::__MORM_META), ["order_id", "no"]);
    // A custom base extending a base: every field, with its #[col] options,
    // as a plain field of the model, its index and its ordering.
    let meta = Invoice::__MORM_META;
    assert_eq!(
        names(&meta),
        [
            "id",
            "created_at",
            "updated_at",
            "tenant_id",
            "created_by",
            "total"
        ]
    );
    assert_eq!(col(&meta, "created_by").comment, Some("who made it"));
    assert!(col(&meta, "created_by").nullable);
    assert_eq!(
        col(&meta, "tenant_id").comment,
        Some("The tenant the row belongs to.")
    );
    assert_eq!(
        index(&meta, "__IDX_invoices_tenant_id_btree__").key,
        "\"tenant_id\""
    );
    assert_eq!(
        index(&meta, "__IDX_invoices_tenant_id_created_at_btree__").key,
        "\"tenant_id\", \"created_at\""
    );
    assert_eq!(Invoice::ORDER_BY, "ORDER BY \"created_at\"");
    let invoice = Invoice {
        id: Uuid::nil(),
        created_at: Timestamp::default(),
        updated_at: Timestamp::default(),
        tenant_id: Uuid::nil(),
        created_by: None,
        total: 5,
    };
    assert_eq!(invoice.total + 1, 6);
    let _: &Uuid = &invoice.tenant_id;
    let _: Column<Invoice, Uuid, _> = Invoice::F.tenant_id;
}

// covers: R-0137, R-0136
#[test]
fn pk_helpers_come_with_a_key() {
    fn has_pk<M: HasPk>() {}
    has_pk::<Product>();
    has_pk::<Line>();
    has_pk::<Legacy>();
    // `Event` has none: `ui/fail/model_without_a_key_isnt_has_pk.rs`.
    let _: () = <Event as Model>::Pk::default();
    let meta = Legacy::__MORM_META;
    assert_eq!(meta.columns[0].sql_type, "serial");
    assert_eq!(
        constraint(&meta, "legacy_code_key").definition,
        "UNIQUE (\"code\")"
    );
}

// covers: R-0221, R-0307
#[test]
fn unique_keys_are_upsert_targets() {
    fn conflict<M, K: UniqueKey<M>>(_: K) -> &'static str {
        K::CONFLICT
    }
    assert_eq!(conflict(Product::UK.code), "(\"code\")");
    assert_eq!(conflict(Product::F.code), "(\"code\")");
    assert_eq!(
        conflict(Product::UK.email),
        "(\"email\") WHERE deleted_at IS NULL"
    );
    assert_eq!(conflict(Product::UK.lower_email), "((lower(email)))");
    assert_eq!(
        conflict(Product::UK.vendor_id_sku),
        "(\"vendor_id\", \"sku\")"
    );
    // A one-column key is a unique key on its column too, the primary key's
    // included; Product::UK has no deferrable `serial_no` (R-0307).
    assert_eq!(conflict(Product::F.id), "(\"id\")");
    assert_eq!(conflict(Legacy::UK.legacy_code_key), "(\"code\")");
    assert_eq!(conflict(Tenant::F.name), "(\"name\")");
    let _: Key<Product, _> = Product::UK.code;
}

// covers: R-0328, R-1297, T-0004
#[test]
fn long_names_are_hashed_to_63_bytes() {
    let meta = Long::__MORM_META;
    let table = "a_table_with_a_rather_long_name_for_testing_names";
    let unq = object_name(table, NameKind::Unique, &["created_at_of_the_row"]);
    let ix = object_name(table, NameKind::Index, &["updated_at_of_the_row", "btree"]);
    let chk = object_name(table, NameKind::Check, &["quantity_of_items"]);
    for n in [&unq, &ix, &chk] {
        assert_eq!(n.len(), 63, "{n}");
    }
    assert_eq!(constraint(&meta, &unq).kind, ConstraintKind::Unique);
    assert_eq!(index(&meta, &ix).key, "\"updated_at_of_the_row\"");
    assert_eq!(
        constraint(&meta, &chk).definition,
        "CHECK (quantity_of_items > 0)"
    );
    // Step 05's range CHECK, fitted where the metadata is written.
    let range = fit_name(&format!("__CHK_{table}_small_number_column_range__")).into_owned();
    assert_eq!(range.len(), 63);
    assert!(
        constraint(&meta, &range)
            .definition
            .contains("\"small_number_column\" <= 255")
    );
    assert!(meta.constraints.iter().all(|c| c.name.len() <= 63));
}
