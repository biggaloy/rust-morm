//! `ModelMeta`, the metadata every model emits: what the manifest prints and
//! what migrations and `check_schema` compare against the database.
//!
//! `#[model]` writes each of these as a constant in the user's crate, so every
//! field is public and the types have no constructor of their own. A step that
//! adds a field updates the macro that writes it in the same PR.

/// One model's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelMeta {
    /// The Rust type's name, as written.
    pub rust_name: &'static str,
    /// The schema, or `None` for the connection's `search_path`.
    pub schema: Option<&'static str>,
    /// The table's name.
    pub table: &'static str,
    /// The columns, in the order the model declares them, base columns first.
    pub columns: &'static [ColumnMeta],
    /// The primary key's columns, in key order; empty for a model with none.
    pub primary_key: &'static [&'static str],
    /// The indexes.
    pub indexes: &'static [IndexMeta],
    /// The constraints other than the primary key and `NOT NULL`.
    pub constraints: &'static [ConstraintMeta],
    /// Names the table had before, newest first (`was` hints).
    pub was: &'static [&'static str],
    /// The table's comment.
    pub comment: Option<&'static str>,
}

/// One column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnMeta {
    /// The column's name.
    pub name: &'static str,
    /// The Rust field it's read into.
    pub field: &'static str,
    /// Its SQL type, as morm's DDL writes it.
    pub sql_type: &'static str,
    /// Whether it may hold `NULL`.
    pub nullable: bool,
    /// Its default, as SQL text.
    pub default: Option<&'static str>,
    /// Names the column had before, newest first (`was` hints).
    pub was: &'static [&'static str],
    /// The column's comment.
    pub comment: Option<&'static str>,
}

/// One index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexMeta {
    /// Its name.
    pub name: &'static str,
    /// Its key, as SQL text inside the parentheses: columns or expressions.
    pub key: &'static str,
    /// Whether it's a unique index.
    pub unique: bool,
    /// Its access method, such as `btree`.
    pub method: &'static str,
    /// A partial index's `WHERE` condition.
    pub predicate: Option<&'static str>,
}

/// What kind of constraint a [`ConstraintMeta`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ConstraintKind {
    /// `UNIQUE`.
    Unique,
    /// `CHECK`.
    Check,
    /// `FOREIGN KEY`.
    ForeignKey,
    /// `EXCLUDE`.
    Exclude,
}

/// One constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstraintMeta {
    /// Its name.
    pub name: &'static str,
    /// Its kind.
    pub kind: ConstraintKind,
    /// Its definition, as SQL text after the name.
    pub definition: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    // A model's metadata is a constant, built the way #[model] writes it.
    const ORDER: ModelMeta = ModelMeta {
        rust_name: "Order",
        schema: None,
        table: "order",
        columns: &[ColumnMeta {
            name: "id",
            field: "id",
            sql_type: "bigint",
            nullable: false,
            default: None,
            was: &[],
            comment: None,
        }],
        primary_key: &["id"],
        indexes: &[],
        constraints: &[ConstraintMeta {
            name: "order__UNQ_code",
            kind: ConstraintKind::Unique,
            definition: "UNIQUE (\"code\")",
        }],
        was: &["orders"],
        comment: Some("customer orders"),
    };

    #[test]
    fn metadata_is_a_constant() {
        assert_eq!(ORDER.columns[0].name, "id");
        assert_eq!(ORDER.constraints[0].kind, ConstraintKind::Unique);
    }
}
