//! The `Schema` IR: one typed form for any schema, read from models built in
//! a scratch database or from a live database, always through the same
//! catalog queries ([`crate::catalog`]), so Postgres normalizes everything
//! (R-0546). It holds everything an application's schema depends on
//! (R-0528): tables, columns (type, collation, nullability, default,
//! identity, generated, comment), constraints (with their deferrable and
//! validated state), indexes, enums, domains, composite types, sequences,
//! extensions, views, materialized views, functions, procedures, triggers,
//! RLS policies and grants.
//!
//! No OID, attribute number or sort position is kept, so two databases built
//! the same way read equal whatever their OIDs, and an enum swapped for one
//! with the same labels reads the same (R-0986). Maps are keyed by name, so
//! the order objects were made in doesn't matter: a column added by a later
//! migration reads as the same column a model declares earlier, since
//! Postgres can't put a column anywhere but last. What a child or a partition
//! holds from its parent is read once, on the parent (R-1174), and a
//! partition's identity is the parent's (R-1187).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// A schema-qualified name, each part as Postgres stores it, unquoted.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QualifiedName {
    /// The schema.
    pub schema: String,
    /// The object's name.
    pub name: String,
}

impl QualifiedName {
    /// `schema.name`.
    pub fn new(schema: impl Into<String>, name: impl Into<String>) -> Self {
        QualifiedName {
            schema: schema.into(),
            name: name.into(),
        }
    }
}

impl fmt::Display for QualifiedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.schema, self.name)
    }
}

/// An object that lives on a relation, such as a trigger or a policy: the
/// relation and its own name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OnRelation {
    /// The table or view it's on.
    pub relation: QualifiedName,
    /// Its name.
    pub name: String,
}

/// A function or procedure, by schema, name and the identity arguments
/// `pg_get_function_identity_arguments` gives, since overloads share a name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoutineName {
    /// The schema.
    pub schema: String,
    /// The name.
    pub name: String,
    /// The identity arguments, such as `a integer, b text`.
    pub arguments: String,
}

/// A whole schema, as the catalog reader reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Schema {
    /// The schemas (namespaces) other than Postgres's own and `_morm`.
    pub schemas: BTreeMap<String, Namespace>,
    /// The extensions, by name.
    pub extensions: BTreeMap<String, Extension>,
    /// The enum types.
    pub enums: BTreeMap<QualifiedName, Enum>,
    /// The domains.
    pub domains: BTreeMap<QualifiedName, Domain>,
    /// The composite types made by `CREATE TYPE ... AS (..)`.
    pub composites: BTreeMap<QualifiedName, Composite>,
    /// The sequences, other than identity columns' own.
    pub sequences: BTreeMap<QualifiedName, Sequence>,
    /// The tables, plain and partitioned, children and partitions included.
    pub tables: BTreeMap<QualifiedName, Table>,
    /// The views.
    pub views: BTreeMap<QualifiedName, View>,
    /// The materialized views.
    pub materialized_views: BTreeMap<QualifiedName, MaterializedView>,
    /// The functions and procedures.
    pub routines: BTreeMap<RoutineName, Routine>,
    /// The triggers, on tables and views, other than Postgres's internal
    /// ones and the copies a partition holds of its parent's.
    pub triggers: BTreeMap<OnRelation, Trigger>,
    /// The row-level security policies.
    pub policies: BTreeMap<OnRelation, Policy>,
    /// The privileges these objects' ACLs hold, with the default ACL filled
    /// in and the owner's as [`Grantee::Owner`].
    pub grants: BTreeSet<Grant>,
}

/// A schema (namespace).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Namespace {
    /// Its comment.
    pub comment: Option<String>,
}

/// An extension.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Extension {
    /// The schema its objects are in.
    pub schema: String,
}

/// An enum type.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Enum {
    /// Its labels, in order, read from `pg_enum` by `enumsortorder` (R-0986).
    pub labels: Vec<String>,
    /// Its comment.
    pub comment: Option<String>,
}

/// A domain.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Domain {
    /// Its base type, as `format_type` writes it.
    pub base_type: String,
    /// Its collation, when it isn't the base type's.
    pub collation: Option<String>,
    /// `NOT NULL`.
    pub not_null: bool,
    /// Its default, as Postgres prints it.
    pub default: Option<String>,
    /// Its CHECK constraints, by name, each as `pg_get_constraintdef`
    /// prints it.
    pub checks: BTreeMap<String, String>,
    /// Its comment.
    pub comment: Option<String>,
}

/// A composite type.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Composite {
    /// Its attributes, in order: a composite's order is part of its value.
    pub attributes: Vec<Attribute>,
    /// Its comment.
    pub comment: Option<String>,
}

/// One attribute of a composite type.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Attribute {
    /// Its name.
    pub name: String,
    /// Its type, as `format_type` writes it.
    pub type_name: String,
    /// Its collation, when it isn't its type's.
    pub collation: Option<String>,
}

/// A sequence's options, as `pg_sequence` holds them.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SequenceOptions {
    /// Its type, such as `bigint`.
    pub type_name: String,
    /// `START`.
    pub start: i64,
    /// `INCREMENT`.
    pub increment: i64,
    /// `MINVALUE`.
    pub min: i64,
    /// `MAXVALUE`.
    pub max: i64,
    /// `CACHE`.
    pub cache: i64,
    /// `CYCLE`.
    pub cycle: bool,
}

/// A sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Sequence {
    /// Its options.
    pub options: SequenceOptions,
    /// The column that owns it, `OWNED BY`, if any.
    pub owned_by: Option<(QualifiedName, String)>,
    /// Its comment.
    pub comment: Option<String>,
}

/// A table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Table {
    /// Its columns, by name, inherited ones included: a child's model
    /// declares every column its table has (R-1174).
    pub columns: BTreeMap<String, Column>,
    /// Its own primary key. A partition's key held from its partitioned
    /// table is the parent's, read on the parent, and is in [`Table::held_key`]
    /// instead (R-1183).
    pub primary_key: Option<Key>,
    /// The key a partition holds from its partitioned table, by its name and
    /// columns (R-1183). It's the parent's object, not this table's; see
    /// [`Table::key_matches`].
    pub held_key: Option<HeldKey>,
    /// Its own unique, CHECK, foreign key and exclusion constraints, by name:
    /// none it holds from a parent (R-1174), and no `NOT NULL`, which is a
    /// column's nullability on every version.
    pub constraints: BTreeMap<String, Constraint>,
    /// Its own indexes, by name: none that backs a constraint, and none a
    /// partition holds from its parent's index (R-1174).
    pub indexes: BTreeMap<String, Index>,
    /// Its storage options, such as `fillfactor=90`, sorted.
    pub options: Vec<String>,
    /// `ENABLE ROW LEVEL SECURITY`.
    pub row_security: bool,
    /// `FORCE ROW LEVEL SECURITY`.
    pub force_row_security: bool,
    /// Its comment.
    pub comment: Option<String>,
}

impl Table {
    /// Whether this table's key, read from a live database, is the key a
    /// model declares, `declared`, read from the table scratch built from it,
    /// where every table is plain (R-1183). A partition's model may declare
    /// `pk` as the key it holds from its parent: on the same columns, in the
    /// same order, under the name it has, which for a key that matches is
    /// `<partition>_pkey`, morm's name for a table's key. A model with no
    /// `pk` matches the held key too, since it's the parent's object. Any
    /// other key is compared as on a plain table.
    pub fn key_matches(&self, declared: Option<&Key>) -> bool {
        match (&self.primary_key, &self.held_key, declared) {
            (None, Some(held), None) => held.comment.is_none(),
            (None, Some(held), Some(key)) => {
                held.name == key.name
                    && held.columns == key.columns
                    && !key.deferrable
                    && held.comment == key.comment
            }
            (own, _, declared) => own.as_ref() == declared,
        }
    }

    /// Whether this table, read from a live database, is the table a model
    /// declares, `declared`, read from scratch: equal in everything, with its
    /// key compared by [`Table::key_matches`].
    pub fn matches(&self, declared: &Table) -> bool {
        self.key_matches(declared.primary_key.as_ref())
            && declared.held_key.is_none()
            && self.columns == declared.columns
            && self.constraints == declared.constraints
            && self.indexes == declared.indexes
            && self.options == declared.options
            && self.row_security == declared.row_security
            && self.force_row_security == declared.force_row_security
            && self.comment == declared.comment
    }
}

impl Schema {
    /// Whether this schema, read from a live database, is the one `declared`
    /// reads, built on scratch: equal in everything, each table compared by
    /// [`Table::matches`], so a partition's held key matches its model's
    /// `pk`, or its model with none (R-1183).
    pub fn matches(&self, declared: &Schema) -> bool {
        self.tables.len() == declared.tables.len()
            && self.tables.iter().all(|(name, live)| {
                declared
                    .tables
                    .get(name)
                    .is_some_and(|model| live.matches(model))
            })
            && self.schemas == declared.schemas
            && self.extensions == declared.extensions
            && self.enums == declared.enums
            && self.domains == declared.domains
            && self.composites == declared.composites
            && self.sequences == declared.sequences
            && self.views == declared.views
            && self.materialized_views == declared.materialized_views
            && self.routines == declared.routines
            && self.triggers == declared.triggers
            && self.policies == declared.policies
            && self.grants == declared.grants
    }
}

impl Schema {
    /// Its fingerprint (R-0595, R-0592): the SHA-256, as 64 hex digits, of
    /// its whole IR written out in one fixed form, every map in key order,
    /// so two databases that read the same give the same fingerprint, and
    /// any difference the reader sees gives another. `schema_before` and
    /// `schema_after` in `meta.json` are fingerprints of database A before
    /// and after a migration's up, built from the reader's IR, as step 33
    /// builds them on the live database.
    pub fn fingerprint(&self) -> String {
        use std::fmt::Write as _;
        let text = format!("{self:#?}");
        let mut out = String::with_capacity(64);
        for b in morm_core::names::sha256(text.as_bytes()) {
            let _ = write!(out, "{b:02x}");
        }
        out
    }
}

/// A column.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Column {
    /// Its type, as `format_type` writes it, such as `character varying(20)`
    /// or `public.status`.
    pub type_name: String,
    /// Its collation, when it isn't its type's.
    pub collation: Option<String>,
    /// `NOT NULL`, from `attnotnull` on every version (R-1174).
    pub not_null: bool,
    /// Whether its `NOT NULL` is validated: `false` only for Postgres 18's
    /// `NOT NULL ... NOT VALID` not validated since, whose column may still
    /// hold NULLs; `true` for a nullable column, and always on 15 to 17
    /// (R-1174, R-0528).
    pub not_null_validated: bool,
    /// Its default, as `pg_get_expr` prints it.
    pub default: Option<String>,
    /// Its identity; always `None` on a partition, whose identity is its
    /// parent's (R-1187).
    pub identity: Option<Identity>,
    /// A generated column's expression.
    pub generated: Option<Generated>,
    /// Its comment.
    pub comment: Option<String>,
}

/// An identity column.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Identity {
    /// `GENERATED ALWAYS`, or else `BY DEFAULT`.
    pub always: bool,
    /// Its sequence's options.
    pub options: SequenceOptions,
}

/// A generated column.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Generated {
    /// Its expression, as `pg_get_expr` prints it.
    pub expression: String,
    /// `STORED`, or else virtual (Postgres 18).
    pub stored: bool,
}

/// A primary key.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Key {
    /// Its name.
    pub name: String,
    /// Its columns, in key order.
    pub columns: Vec<String>,
    /// As `pg_get_constraintdef` prints it.
    pub definition: String,
    /// `DEFERRABLE`.
    pub deferrable: bool,
    /// `INITIALLY DEFERRED`.
    pub deferred: bool,
    /// Its comment.
    pub comment: Option<String>,
}

/// The key a partition holds from its partitioned table (R-1183).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HeldKey {
    /// The name it has on the partition: `<partition>_pkey`, or the name of
    /// the key `ATTACH PARTITION` took over, such as `p3_other`.
    pub name: String,
    /// Its columns, in key order: the parent's key's.
    pub columns: Vec<String>,
    /// The partitioned table whose key it is.
    pub parent: QualifiedName,
    /// The parent key's name.
    pub parent_key: String,
    /// Its comment, on the partition's own constraint row, which the
    /// partition's model's `pk` declares as any key's.
    pub comment: Option<String>,
}

impl HeldKey {
    /// A held key, as the reader records it.
    pub fn new(name: &str, columns: &[&str], parent: QualifiedName, parent_key: &str) -> Self {
        HeldKey {
            name: name.to_owned(),
            columns: columns.iter().map(|c| (*c).to_owned()).collect(),
            parent,
            parent_key: parent_key.to_owned(),
            comment: None,
        }
    }
}

/// What kind of constraint a [`Constraint`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

/// A constraint other than the primary key and `NOT NULL`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Constraint {
    /// Its kind.
    pub kind: ConstraintKind,
    /// As `pg_get_constraintdef` prints it.
    pub definition: String,
    /// `DEFERRABLE`.
    pub deferrable: bool,
    /// `INITIALLY DEFERRED`.
    pub deferred: bool,
    /// Validated: `false` for one added `NOT VALID` and not validated since.
    pub validated: bool,
    /// Its comment.
    pub comment: Option<String>,
}

/// An index.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Index {
    /// As `pg_get_indexdef` prints it, with a partitioned table's `ON ONLY`
    /// read as `ON`, so it reads as the same index on a plain table
    /// (R-1174).
    pub definition: String,
    /// Its comment.
    pub comment: Option<String>,
}

/// A view.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct View {
    /// Its query, as `pg_get_viewdef` prints it.
    pub definition: String,
    /// Its options, such as `security_barrier=true`, sorted.
    pub options: Vec<String>,
    /// Its comment.
    pub comment: Option<String>,
}

/// A materialized view.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MaterializedView {
    /// Its query, as `pg_get_viewdef` prints it.
    pub definition: String,
    /// Its storage options, sorted.
    pub options: Vec<String>,
    /// Its indexes, by name.
    pub indexes: BTreeMap<String, Index>,
    /// Its comment.
    pub comment: Option<String>,
}

/// What kind of routine a [`Routine`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum RoutineKind {
    /// A function.
    Function,
    /// A procedure.
    Procedure,
}

/// A function or procedure.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Routine {
    /// Its kind.
    pub kind: RoutineKind,
    /// As `pg_get_functiondef` prints it.
    pub definition: String,
    /// Its comment.
    pub comment: Option<String>,
    /// Whether it's `SECURITY DEFINER`, from `pg_proc.prosecdef`.
    pub security_definer: bool,
    /// Its own settings, `SET name = value`, from `pg_proc.proconfig`,
    /// each as `name=value`, such as `search_path=pg_catalog, pg_temp`.
    pub config: Vec<String>,
}

/// A trigger.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Trigger {
    /// As `pg_get_triggerdef` prints it.
    pub definition: String,
    /// `tgenabled`: `O` (on), `D` (disabled), `R` (replica) or `A` (always).
    pub enabled: char,
    /// Its comment.
    pub comment: Option<String>,
}

/// A row-level security policy.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Policy {
    /// `PERMISSIVE`, or else `RESTRICTIVE`.
    pub permissive: bool,
    /// The command: `ALL`, `SELECT`, `INSERT`, `UPDATE` or `DELETE`.
    pub command: String,
    /// The roles, sorted; `public` for all.
    pub roles: Vec<String>,
    /// `USING`, as `pg_get_expr` prints it.
    pub using: Option<String>,
    /// `WITH CHECK`, as `pg_get_expr` prints it.
    pub with_check: Option<String>,
    /// Its comment.
    pub comment: Option<String>,
}

/// One privilege an object's ACL holds, read with Postgres's default ACL
/// filled in, so a `REVOKE` from `PUBLIC` or from the owner reads (R-0528).
/// Each name is its own field, as Postgres stores it, so objects whose names
/// hold `.` or `"` never read the same (R-0546).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct Grant {
    /// What kind of object: `table`, `view`, `materialized view`,
    /// `sequence`, `column`, `function`, `procedure`, `schema` or `type`.
    pub kind: String,
    /// The object's schema, or the schema itself for a `schema` grant.
    pub schema: String,
    /// The object's name: the table's for a `column` grant, none for a
    /// `schema` grant.
    pub name: Option<String>,
    /// A `column` grant's column.
    pub column: Option<String>,
    /// A routine's identity arguments, as
    /// `pg_get_function_identity_arguments` prints them.
    pub arguments: Option<String>,
    /// Who holds it.
    pub grantee: Grantee,
    /// The privilege, such as `SELECT`.
    pub privilege: String,
    /// `WITH GRANT OPTION`.
    pub grantable: bool,
}

impl Grant {
    /// The object as `GRANT ... ON` names it, each part quoted, such as
    /// `"a"."b.c"`, `"s"."f"(integer)` or `"s"` for a schema; for a
    /// `column` grant, its table.
    pub fn object_sql(&self) -> String {
        let mut s = quote(&self.schema);
        if let Some(name) = &self.name {
            s.push('.');
            s.push_str(&quote(name));
        }
        if let Some(arguments) = &self.arguments {
            s.push_str(&format!("({arguments})"));
        }
        s
    }
}

fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Who holds a [`Grant`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Grantee {
    /// `PUBLIC`.
    Public,
    /// The object's owner, by no name, since the owner differs between
    /// scratch and a live database.
    Owner,
    /// Any other role, by name.
    Role(String),
}
