//! Typed operations (R-0551): what the diff ([`crate::diff`](fn@crate::diff)) yields, never
//! SQL strings. Each [`Op`] declares its forward SQL (R-0552), its inverse,
//! another `Op`, so a down exists by construction (R-0553), the locks it
//! takes and whether it rewrites or scans a table (R-0554), how its step
//! runs (R-0555), what it does to data (R-0556), and a catalog check that
//! says it's already in place, so running it again is safe (R-0557). The
//! planner ([`crate::plan`](mod@crate::plan)) orders and groups them.
//!
//! Every op carries the definitions on both of its sides, read through the
//! catalog reader, so its inverse is built from what it holds and needs no
//! database. Every name in the SQL is quoted and schema-qualified, and every
//! definition the reader printed was printed with an empty `search_path`,
//! so it reads the same whatever the session's `search_path` is.

use std::borrow::Cow;
use std::fmt::Write as _;

use morm_core::json::{self, Value};
use tokio_postgres::GenericClient;

use crate::decision::{self, Declared};
use crate::error::{Error, Result};
use crate::lint::OpFinding;
use crate::proof::{ProofCheck, RowRule};
use crate::schema::{
    Column, Constraint, ConstraintKind, Identity, Index, Key, QualifiedName, Sequence,
    SequenceOptions, Table,
};

/// One typed operation: its kind, which holds both of its sides, and
/// whether its step ends after it (R-0987).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Op {
    kind: OpKind,
    mode: TxMode,
    ends_step: bool,
    findings: Vec<OpFinding>,
    decisions: Vec<Declared>,
    rows: Vec<RowRule>,
    checks: Vec<ProofCheck>,
}

/// What an op does. Each kind's inverse is another kind, built from the
/// same fields (R-0553).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpKind {
    /// `CREATE SCHEMA`.
    CreateSchema {
        /// The schema.
        name: String,
        /// Its comment.
        comment: Option<String>,
    },
    /// `DROP SCHEMA`, never with `CASCADE`.
    DropSchema {
        /// The schema.
        name: String,
        /// Its comment, which the inverse puts back.
        comment: Option<String>,
    },
    /// `CREATE EXTENSION`.
    CreateExtension {
        /// The extension.
        name: String,
        /// The schema its objects go in.
        schema: String,
    },
    /// `DROP EXTENSION`, never with `CASCADE`.
    DropExtension {
        /// The extension.
        name: String,
        /// The schema its objects are in.
        schema: String,
    },
    /// `ALTER EXTENSION ... SET SCHEMA`.
    SetExtensionSchema {
        /// The extension.
        name: String,
        /// The schema it's in.
        from: String,
        /// The schema it moves to.
        to: String,
    },
    /// `CREATE TABLE` with its columns, key, unique, CHECK and exclusion
    /// constraints, indexes, options, row security and comments. Its
    /// foreign keys are ops of their own, added after every table exists,
    /// so a cycle of them needs no order (R-0558).
    CreateTable {
        /// The table.
        name: QualifiedName,
        /// Its definition, with no foreign keys.
        table: Table,
        /// The sequences its columns own, `serial`'s, made before it and
        /// owned by their columns after (S32-2).
        sequences: Vec<OwnedSequence>,
        /// What `CREATE TABLE` says of it that its definition doesn't:
        /// nothing for a model's table, and for a dropped table's down what
        /// the table had (S32-21).
        form: TableForm,
    },
    /// `DROP TABLE`, never with `CASCADE`. Its foreign keys, and those that
    /// reference it, are dropped first, by ops of their own.
    DropTable {
        /// The table.
        name: QualifiedName,
        /// Its definition, with no foreign keys, which the inverse builds.
        table: Table,
        /// The sequences its columns own, which the drop takes with it and
        /// the inverse makes again.
        sequences: Vec<OwnedSequence>,
        /// What the inverse's `CREATE TABLE` says beyond its definition.
        form: TableForm,
    },
    /// `ADD COLUMN`.
    AddColumn {
        /// The table.
        table: QualifiedName,
        /// The column.
        name: String,
        /// Its definition.
        column: Column,
        /// The sequence it owns, `serial`'s, made before it and owned by it
        /// after (S32-2).
        sequences: Vec<OwnedSequence>,
    },
    /// `DROP COLUMN`.
    DropColumn {
        /// The table.
        table: QualifiedName,
        /// The column.
        name: String,
        /// Its definition, which the inverse adds back.
        column: Column,
        /// The sequence it owns, which the drop takes with it and the
        /// inverse makes again.
        sequences: Vec<OwnedSequence>,
    },
    /// `ALTER COLUMN ... DROP EXPRESSION`: a generated column becomes a
    /// plain one and keeps its values. Postgres 18 has no `DROP EXPRESSION`
    /// for a virtual column, so one is copied into a plain column that
    /// takes its name, carrying what [`OpKind::SetExpression`] carries.
    DropExpression {
        /// The table.
        table: QualifiedName,
        /// The column.
        name: String,
        /// Its definition, generated, which the inverse adds back.
        column: Column,
    },
    /// A column that becomes generated, or whose generation changes. When
    /// only its expression changes, Postgres 17 and 18 run `SET
    /// EXPRESSION`, which keeps the column and what depends on it. Postgres
    /// 15 and 16 have none, and a plain column becoming generated, or a
    /// change between `STORED` and virtual, has none on any version, so
    /// there the column is dropped and added back, in one `DO` block that
    /// carries its privileges, statistics target, options, storage,
    /// compression and the extended statistics that name it, and gives it
    /// the comment `to` holds. What it doesn't carry is a security label on
    /// the column. The diff rebuilds the indexes and constraints that name
    /// it, and a view, policy or trigger on it makes the drop fail, with
    /// nothing changed.
    SetExpression {
        /// The table.
        table: QualifiedName,
        /// The column.
        name: String,
        /// Its definition before, generated or not.
        from: Column,
        /// Its definition after, generated.
        to: Column,
    },
    /// `ALTER COLUMN ... TYPE ... COLLATE ... USING`.
    SetType {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
        /// Its type and collation before.
        from: ColumnType,
        /// Its type and collation after.
        to: ColumnType,
        /// The generated columns, generated on both sides, whose
        /// expression on either side reads this column: `(name, before,
        /// after)`. Postgres refuses a type change on a column a generated
        /// column reads, so the op drops each first and adds it back after
        /// with its definition after, carrying what
        /// [`OpKind::SetExpression`] carries.
        generated: Vec<(String, Column, Column)>,
        /// The other tables a foreign key on this column links it to, which
        /// the diff leaves in place: Postgres rebuilds such a key when the
        /// type changes, under `ACCESS EXCLUSIVE` on both tables.
        linked: Vec<QualifiedName>,
    },
    /// `SET NOT NULL` or `DROP NOT NULL`.
    SetNotNull {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
        /// Whether it's `NOT NULL` before.
        from: bool,
        /// Whether it's `NOT NULL` after.
        to: bool,
    },
    /// `SET NOT NULL` on a column whose Postgres 18 `NOT NULL ... NOT
    /// VALID` isn't validated, which validates it (R-0528).
    ValidateNotNull {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
    },
    /// A validated `NOT NULL` dropped and added back `NOT VALID`, on
    /// Postgres 18: [`OpKind::ValidateNotNull`]'s inverse. It's named
    /// `<table>_<column>_not_null`, the name Postgres gives one; the IR
    /// holds a column's nullability, not its name.
    InvalidateNotNull {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
    },
    /// `SET DEFAULT` or `DROP DEFAULT`.
    SetDefault {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
        /// The default before, as `pg_get_expr` printed it.
        from: Option<String>,
        /// The default after.
        to: Option<String>,
    },
    /// `ADD GENERATED ... AS IDENTITY` on a column with no default, with its
    /// sequence set past the column's highest value, or its lowest for a
    /// negative increment (R-1132), and, given the next value a dropped
    /// identity on the column left ([`Op::given_value`]), at least as far
    /// as that value, with its sequence's privileges and comment.
    AddIdentity {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
        /// The identity.
        identity: Identity,
        /// `true` as [`OpKind::DropIdentity`]'s inverse, which refuses,
        /// changing nothing, when no value is given; `false` from the diff,
        /// which runs as from an empty value when none is given; given
        /// [`StoredValue::EMPTY`], either runs as from nothing. Either way
        /// it reads the dropped identity's next value, privileges and
        /// comment from the setting [`StoredValue::setting`] names, which
        /// the command running it gives ([`StoredValue::give`]).
        stored: bool,
        /// A stored value given in hand ([`Op::with_stored_value`]), which
        /// the op gives that setting itself before it reads it.
        next: Option<String>,
    },
    /// `DROP IDENTITY`, refused by its preflight while anything other than
    /// its column depends on the identity's sequence (R-1200). It first
    /// takes the sequence's lock and reads its next value, privileges and
    /// comment into the setting [`StoredValue::setting`] names, for
    /// [`Op::stored_value`] to read in the same transaction (R-1132).
    DropIdentity {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
        /// The identity, which the inverse adds back.
        identity: Identity,
        /// The stored value, when it's given in hand through
        /// [`Op::with_stored_value`], which the inverse then gives itself;
        /// `None` from the diff.
        next: Option<String>,
    },
    /// `SET GENERATED` and the identity's sequence options.
    SetIdentity {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
        /// The identity before.
        from: Identity,
        /// The identity after.
        to: Identity,
    },
    /// Identity added to a column that has a default, such as `serial`'s,
    /// in one op that carries the old sequences' position, name, privileges
    /// and comment (R-1199), with its preflight (R-1200).
    ReplaceDefaultWithIdentity(IdentitySwap),
    /// Identity taken off a column and its old default, and the sequence
    /// the column owned, put back: [`OpKind::ReplaceDefaultWithIdentity`]'s
    /// inverse, and the forward op of a model that goes back to `serial`
    /// (R-1199, R-1200).
    ReplaceIdentityWithDefault(IdentitySwap),
    /// `ADD PRIMARY KEY`.
    AddPrimaryKey {
        /// The table.
        table: QualifiedName,
        /// The key.
        key: Key,
    },
    /// `DROP CONSTRAINT` of the primary key.
    DropPrimaryKey {
        /// The table.
        table: QualifiedName,
        /// The key, which the inverse adds back.
        key: Key,
    },
    /// One difference between a table's key and the key its model declares,
    /// in one op: a rename when the columns are the same, as for a key a
    /// partition holds from its parent under another name (R-1175, R-1183),
    /// or else a drop and an add.
    ChangePrimaryKey {
        /// The table.
        table: QualifiedName,
        /// The key before.
        from: Key,
        /// The key after.
        to: Key,
    },
    /// `ADD CONSTRAINT` of a unique, CHECK, foreign key or exclusion
    /// constraint.
    AddConstraint {
        /// The table.
        table: QualifiedName,
        /// The constraint's name.
        name: String,
        /// Its definition.
        constraint: Constraint,
    },
    /// `DROP CONSTRAINT`.
    DropConstraint {
        /// The table.
        table: QualifiedName,
        /// The constraint's name.
        name: String,
        /// Its definition, which the inverse adds back.
        constraint: Constraint,
    },
    /// `VALIDATE CONSTRAINT` of one added `NOT VALID`.
    ValidateConstraint {
        /// The table.
        table: QualifiedName,
        /// The constraint's name.
        name: String,
        /// Its definition, validated.
        constraint: Constraint,
    },
    /// A validated constraint dropped and added back `NOT VALID`:
    /// [`OpKind::ValidateConstraint`]'s inverse.
    InvalidateConstraint {
        /// The table.
        table: QualifiedName,
        /// The constraint's name.
        name: String,
        /// Its definition, validated.
        constraint: Constraint,
    },
    /// `CREATE INDEX`.
    CreateIndex {
        /// The table.
        table: QualifiedName,
        /// The index's name.
        name: String,
        /// Its definition.
        index: Index,
    },
    /// `DROP INDEX`.
    DropIndex {
        /// The table.
        table: QualifiedName,
        /// The index's name.
        name: String,
        /// Its definition, which the inverse builds.
        index: Index,
    },
    /// `ALTER TABLE ... SET (..)` and `RESET (..)`.
    SetTableOptions {
        /// The table.
        table: QualifiedName,
        /// Its options before, such as `fillfactor=90`.
        from: Vec<String>,
        /// Its options after.
        to: Vec<String>,
    },
    /// `ENABLE` or `DISABLE ROW LEVEL SECURITY`, and `FORCE` or `NO FORCE`.
    SetRowSecurity {
        /// The table.
        table: QualifiedName,
        /// `(enabled, forced)` before.
        from: (bool, bool),
        /// `(enabled, forced)` after.
        to: (bool, bool),
    },
    /// `ALTER TABLE ... RENAME TO`: a table renamed, as a rename decision
    /// answers it, or a model's `was` (R-0587).
    RenameTable {
        /// The table, by its name before.
        from: QualifiedName,
        /// Its name after, in the same schema.
        to: String,
        /// `true` on the inverse, which puts the old name back: the down
        /// runs it after everything else, since its other ops name the
        /// table as the up left it.
        restores: bool,
    },
    /// A name a table's rename carries over: one of the table's key,
    /// constraint, index or sequence names that follows morm's naming from
    /// the table's old name, renamed to the same name from its new one
    /// (R-0587, step 32's question 4).
    RenameObject {
        /// The table, by its name after the rename.
        table: QualifiedName,
        /// What's renamed.
        what: Renamed,
        /// Its name before, in the table's schema.
        from: String,
        /// Its name after.
        to: String,
        /// `true` on the inverse, as for [`OpKind::RenameTable`]: the down
        /// runs it before the table gets its old name back.
        restores: bool,
    },
    /// `ALTER TABLE ... RENAME COLUMN`: a column renamed, as a rename
    /// decision answers it, or a field's `was` (R-0587).
    RenameColumn {
        /// The table, by the name it has when this runs.
        table: QualifiedName,
        /// The column's name before.
        from: String,
        /// Its name after.
        to: String,
        /// `true` on the inverse, as for [`OpKind::RenameTable`].
        restores: bool,
    },
    /// `COMMENT ON`.
    SetComment {
        /// What it's on.
        target: CommentTarget,
        /// The comment before.
        from: Option<String>,
        /// The comment after.
        to: Option<String>,
    },
    /// `ALTER SEQUENCE ... AS ... INCREMENT BY ... MAXVALUE ...`: the
    /// options of a sequence a column owns, `serial`'s, when the column
    /// stays and the models' sequence differs, such as `serial` becoming
    /// `bigserial`, whose sequence is `bigint` with `bigint`'s maximum,
    /// which a type change of the column alone leaves `integer` (step 32's
    /// review 1, S32-2). It locks the sequence, not its table.
    SetSequence {
        /// The table whose column owns it.
        table: QualifiedName,
        /// The column.
        column: String,
        /// The sequence.
        sequence: QualifiedName,
        /// Its options before.
        from: SequenceOptions,
        /// Its options after.
        to: SequenceOptions,
    },
    /// What a table, a column, an index or a constraint holds that its drop
    /// takes with it and that its definition doesn't hold: triggers,
    /// policies, rules, extended statistics, grants, publication
    /// memberships, an identity sequence's name and the rest, each read
    /// from the catalog with the SQL that makes it again (step 32's
    /// reviews, S32-3 and S32-21). Forward, before the
    /// drop, it drops what has a drop of its own; its inverse, after the
    /// table or column is made again, makes each again, so a dropped
    /// table's down puts them back.
    Attached {
        /// The table.
        table: QualifiedName,
        /// What of it is dropped or changed.
        of: AttachedTo,
        /// What it holds.
        items: Vec<AttachedItem>,
        /// `true` on the inverse, which makes them again.
        restores: bool,
    },
}

/// What a table has that its definition in the IR doesn't hold and that
/// `CREATE TABLE` gives it, for a dropped table's down (S32-21). The
/// default is a model's table: columns in name order, logged, with the
/// default access method and tablespace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableForm {
    /// Its columns, in order; one it doesn't name comes after, by name.
    pub columns: Vec<String>,
    /// `UNLOGGED`.
    pub unlogged: bool,
    /// Its access method, when it isn't `heap`.
    pub access_method: Option<String>,
    /// Its tablespace, when it isn't the database's.
    pub tablespace: Option<String>,
    /// Its `TOAST` table's options, such as `autovacuum_enabled=false`.
    pub toast: Vec<String>,
}

/// A sequence a column owns, `OWNED BY`, as `serial` makes one: made with
/// its table or column, before it, since the column's default names it, and
/// owned by the column after (S32-2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedSequence {
    /// The sequence.
    pub name: QualifiedName,
    /// The column that owns it.
    pub column: String,
    /// Its options.
    pub options: SequenceOptions,
    /// Its comment.
    pub comment: Option<String>,
}

impl OwnedSequence {
    /// The sequences in `schema` that `table`'s columns own, or `column`
    /// alone's.
    pub(crate) fn of(
        schema: &crate::schema::Schema,
        table: &QualifiedName,
        column: Option<&str>,
    ) -> Vec<OwnedSequence> {
        schema
            .sequences
            .iter()
            .filter_map(|(n, s)| {
                let (t, c) = s.owned_by.as_ref()?;
                (t == table && column.is_none_or(|x| x == c)).then(|| OwnedSequence {
                    name: n.clone(),
                    column: c.clone(),
                    options: s.options.clone(),
                    comment: s.comment.clone(),
                })
            })
            .collect()
    }

    fn create(&self) -> String {
        format!(
            "CREATE SEQUENCE {} AS {} {}",
            qualified(&self.name),
            self.options.type_name,
            sequence_options(&self.options)
        )
    }

    fn own(&self, table: &QualifiedName) -> Vec<String> {
        let mut out = vec![format!(
            "ALTER SEQUENCE {} OWNED BY {}.{}",
            qualified(&self.name),
            qualified(table),
            quote(&self.column)
        )];
        if let Some(c) = &self.comment {
            out.push(format!(
                "COMMENT ON SEQUENCE {} IS {}",
                qualified(&self.name),
                literal(c)
            ));
        }
        out
    }
}

/// What an [`OpKind::Attached`]'s items are on, in its table.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttachedTo {
    /// The whole table, dropped.
    Table,
    /// A dropped column.
    Column(String),
    /// A dropped index, or the index of a dropped constraint or key.
    Index(String),
    /// A column whose identity is dropped: its sequence.
    Identity(String),
    /// A column whose `NOT NULL` is dropped, which has a name on Postgres
    /// 18.
    NotNull(String),
    /// A column whose type changes, which sets its storage and compression
    /// back to the type's.
    Type(String),
}

impl AttachedTo {
    /// The column's or index's name, for the planner's order.
    pub(crate) fn name(&self) -> &str {
        match self {
            AttachedTo::Table => "",
            AttachedTo::Column(n)
            | AttachedTo::Index(n)
            | AttachedTo::Identity(n)
            | AttachedTo::NotNull(n)
            | AttachedTo::Type(n) => n,
        }
    }
}

/// One thing an [`OpKind::Attached`] holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachedItem {
    /// What it is, such as `trigger`, `policy`, `rule`, `statistics`,
    /// `grant` or `publication`.
    pub kind: String,
    /// Its name, for a person and the catalog check.
    pub name: String,
    /// The statements that make it again, as the catalog printed them.
    pub create: Vec<String>,
    /// The statement that drops it before the table or column goes, if it
    /// has one of its own; a grant goes with what it's on.
    pub drop: Option<String>,
}

/// A column's type and collation, as the reader reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnType {
    /// The type, as `format_type` writes it.
    pub type_name: String,
    /// The collation, when it isn't the type's.
    pub collation: Option<String>,
}

/// What R-1199's op and its inverse hold: the column, its default, the
/// sequence it owns, as the schema with the default holds it, and the
/// identity, as the schema with the identity holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentitySwap {
    /// The table.
    pub table: QualifiedName,
    /// The column.
    pub column: String,
    /// The default, as `pg_get_expr` printed it, such as
    /// `nextval('public.t_id_seq'::regclass)` or `0`.
    pub default: String,
    /// The sequence the column owns, `OWNED BY`, as `serial` makes one,
    /// with its definition, which the inverse rebuilds; `None` when it owns
    /// none.
    pub owned: Option<(QualifiedName, Sequence)>,
    /// The identity.
    pub identity: Identity,
    /// `true` on [`OpKind::ReplaceDefaultWithIdentity`] as the inverse of
    /// [`OpKind::ReplaceIdentityWithDefault`], as the down of a model that
    /// goes back to `serial` is: it only puts back the identity the up took
    /// off, so it carries no partitioned check (S30-26), as `add_identity`'s
    /// `stored` form carries none. `false` from the diff, and on the other
    /// inverse.
    pub restores: bool,
}

/// What an [`OpKind::RenameObject`] renames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Renamed {
    /// A constraint of the table, its key among them, by `ALTER TABLE ...
    /// RENAME CONSTRAINT`, which renames the index behind it too.
    Constraint,
    /// An index no constraint is behind, by `ALTER INDEX ... RENAME TO`.
    Index,
    /// A sequence one of the table's columns owns, `serial` or identity,
    /// by `ALTER SEQUENCE ... RENAME TO`.
    Sequence,
}

/// What a [`OpKind::SetComment`] is on.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommentTarget {
    /// A schema.
    Schema(String),
    /// A table.
    Table(QualifiedName),
    /// A column of a table.
    Column(QualifiedName, String),
    /// A constraint, the primary key among them, on a table.
    Constraint(QualifiedName, String),
    /// An index, by its table and its name.
    Index(QualifiedName, String),
}

/// How an op's step runs (R-0555).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum TxMode {
    /// `tx`: in a transaction with the other ops of its step.
    Tx,
    /// `no-tx`: on its own, outside any transaction.
    NoTx,
    /// `batch`: a data step, in batches of its own.
    Batch,
}

impl TxMode {
    /// As a `-- morm:step` marker names it: `tx`, `no-tx` or `batch`.
    pub fn as_str(self) -> &'static str {
        match self {
            TxMode::Tx => "tx",
            TxMode::NoTx => "no-tx",
            TxMode::Batch => "batch",
        }
    }
}

/// What an op does to the data it touches (R-0556).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum DataEffect {
    /// Changes no row's values.
    None,
    /// Moves data aside, kept for a down (step 38's retire).
    Retires,
    /// Drops data: the inverse brings back the structure, not the values.
    Lossy,
    /// Changes data so that no op can bring it back.
    Irreversible,
}

impl DataEffect {
    /// `none`, `retires`, `lossy` or `irreversible`.
    pub fn as_str(self) -> &'static str {
        match self {
            DataEffect::None => "none",
            DataEffect::Retires => "retires",
            DataEffect::Lossy => "lossy",
            DataEffect::Irreversible => "irreversible",
        }
    }
}

/// A table lock mode, weakest first, as Postgres orders them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockLevel {
    /// `ACCESS SHARE`.
    AccessShare,
    /// `ROW SHARE`.
    RowShare,
    /// `ROW EXCLUSIVE`.
    RowExclusive,
    /// `SHARE UPDATE EXCLUSIVE`.
    ShareUpdateExclusive,
    /// `SHARE`.
    Share,
    /// `SHARE ROW EXCLUSIVE`.
    ShareRowExclusive,
    /// `EXCLUSIVE`.
    Exclusive,
    /// `ACCESS EXCLUSIVE`.
    AccessExclusive,
}

impl LockLevel {
    /// As `LOCK TABLE ... IN ... MODE` names it.
    pub fn sql(self) -> &'static str {
        match self {
            LockLevel::AccessShare => "ACCESS SHARE",
            LockLevel::RowShare => "ROW SHARE",
            LockLevel::RowExclusive => "ROW EXCLUSIVE",
            LockLevel::ShareUpdateExclusive => "SHARE UPDATE EXCLUSIVE",
            LockLevel::Share => "SHARE",
            LockLevel::ShareRowExclusive => "SHARE ROW EXCLUSIVE",
            LockLevel::Exclusive => "EXCLUSIVE",
            LockLevel::AccessExclusive => "ACCESS EXCLUSIVE",
        }
    }

    /// As `pg_locks.mode` names it, such as `AccessExclusiveLock`.
    pub fn pg_locks_mode(self) -> &'static str {
        match self {
            LockLevel::AccessShare => "AccessShareLock",
            LockLevel::RowShare => "RowShareLock",
            LockLevel::RowExclusive => "RowExclusiveLock",
            LockLevel::ShareUpdateExclusive => "ShareUpdateExclusiveLock",
            LockLevel::Share => "ShareLock",
            LockLevel::ShareRowExclusive => "ShareRowExclusiveLock",
            LockLevel::Exclusive => "ExclusiveLock",
            LockLevel::AccessExclusive => "AccessExclusiveLock",
        }
    }
}

/// The locks an op takes and what it does to a table's storage (R-0554),
/// for `lint`, `--plan` and the planner's lock order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locks {
    /// Each existing table it locks, with the strongest mode it takes
    /// there. A table it creates isn't here, since no other session can
    /// see it until the step commits.
    pub tables: Vec<(QualifiedName, LockLevel)>,
    /// Whether it may rewrite a table: copy every row to new storage.
    pub rewrite: bool,
    /// Whether it may read every row of a table, to check or build
    /// something, under its lock.
    pub scan: bool,
}

/// A catalog check that's true when an op is already in place, so the step
/// that would run it again skips it (R-0557).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Precondition {
    sql: String,
}

impl Precondition {
    /// One `SELECT` whose first column, in its one row, is `true` when the
    /// op is in place. It reads under an empty `search_path`, as the
    /// definitions the op holds were printed, and puts the session's back.
    pub fn sql(&self) -> &str {
        &self.sql
    }

    /// Runs the check on `client`.
    pub async fn holds(&self, client: &impl GenericClient) -> Result<bool> {
        let row = client.query_one(self.sql.as_str(), &[]).await?;
        Ok(row.get(0))
    }
}

/// A check an op adds, which `migrate` and `rollback` run on the live
/// database before the first step, and `makemigrations` on scratch
/// (R-1200). It refuses, with exit code `2` and nothing changed, when its
/// query returns a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preflight {
    sql: String,
    subject: String,
    advice: Cow<'static, str>,
    reason: Reason,
}

/// What a [`Preflight`]'s rows name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reason {
    /// A sequence the op drops, then something else that depends on it.
    Sequence,
    /// The server's version, on Postgres 15 and 16, then a partition of the
    /// partitioned table, or `NULL` when it has none.
    Partitioned,
}

impl Reason {
    /// Its name in [`Preflight::to_op_data`]'s form.
    fn as_str(self) -> &'static str {
        match self {
            Reason::Sequence => "sequence",
            Reason::Partitioned => "partitioned",
        }
    }
}

/// Refuses what `meta.json` holds for an op.
fn op_data_error(message: impl Into<Cow<'static, str>>) -> Error {
    Error::OpData {
        message: message.into(),
    }
}

impl Preflight {
    /// The check in the stable text form step 32 stores in `meta.json`'s
    /// `op_data` (R-0989): one JSON object, `{"check": ..., "sql": ...,
    /// "subject": ..., "advice": ...}`, whose `check` is `sequence` or
    /// `partitioned`, saying how [`Preflight::check`] names what its rows
    /// found. The message isn't stored: `check` builds it from the rows it
    /// finds when it runs.
    pub fn to_op_data(&self) -> String {
        let mut out = String::from("{\"check\": ");
        json::write_str(&mut out, self.reason.as_str());
        for (key, value) in [
            ("sql", self.sql.as_str()),
            ("subject", self.subject.as_str()),
            ("advice", &self.advice),
        ] {
            let _ = write!(out, ", \"{key}\": ");
            json::write_str(&mut out, value);
        }
        out.push('}');
        out
    }

    /// The check [`Preflight::to_op_data`] gave `text` for, so `migrate`
    /// and `rollback` run it with no models (R-0608, R-1098). Text in any
    /// other form is refused with [`Error::OpData`], and nothing runs.
    pub fn from_op_data(text: &str) -> Result<Preflight> {
        let value =
            json::parse(text).map_err(|e| op_data_error(format!("a preflight check: {e}")))?;
        let Value::Object(fields) = &value else {
            return Err(op_data_error("a preflight check isn't a JSON object"));
        };
        let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        if keys != ["check", "sql", "subject", "advice"] {
            return Err(op_data_error(format!(
                "a preflight check holds the keys {keys:?}, not check, sql, subject and advice"
            )));
        }
        let field = |key: &'static str| -> Result<String> {
            value
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| op_data_error(format!("a preflight check's {key} isn't text")))
        };
        let reason = match field("check")?.as_str() {
            "sequence" => Reason::Sequence,
            "partitioned" => Reason::Partitioned,
            other => {
                return Err(op_data_error(format!(
                    "a preflight check's kind {other:?} isn't sequence or partitioned"
                )));
            }
        };
        Ok(Preflight {
            sql: field("sql")?,
            subject: field("subject")?,
            advice: Cow::Owned(field("advice")?),
            reason,
        })
    }

    /// One `SELECT` returning a row for each thing that makes the op
    /// unsafe: a sequence and what else depends on it, or the server's
    /// version and a partition, each as text.
    pub fn sql(&self) -> &str {
        &self.sql
    }

    /// Runs the check on `client`: `Ok` when nothing stands in the way,
    /// or else [`Error::Refused`], with exit code `2`, naming the column,
    /// and each sequence and its dependents, or the version and the
    /// partitions, and what to do.
    pub async fn check(&self, client: &impl GenericClient) -> Result<()> {
        let rows = client.query(self.sql.as_str(), &[]).await?;
        if rows.is_empty() {
            return Ok(());
        }
        let found = match self.reason {
            Reason::Sequence => {
                let mut by: Vec<(String, Vec<String>)> = Vec::new();
                for row in &rows {
                    let (sequence, dependent): (String, String) = (row.get(0), row.get(1));
                    match by.iter_mut().find(|(s, _)| *s == sequence) {
                        Some((_, d)) => d.push(dependent),
                        None => by.push((sequence, vec![dependent])),
                    }
                }
                by.into_iter()
                    .map(|(s, d)| {
                        format!(
                            "sequence {s} has other objects depending on it: {}",
                            d.join(", ")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            }
            Reason::Partitioned => {
                let version: String = rows[0].get(0);
                let partitions: Vec<String> = rows
                    .iter()
                    .filter_map(|r| r.get::<_, Option<String>>(1))
                    .collect();
                format!(
                    "the table is partitioned, and Postgres {version} doesn't give its \
                     partitions the identity added on it, so a row inserted straight into a \
                     partition would get no key; its partitions: {}",
                    if partitions.is_empty() {
                        "none yet".to_owned()
                    } else {
                        partitions.join(", ")
                    }
                )
            }
        };
        Err(Error::Refused {
            message: format!("{}: {found}. {}", self.subject, self.advice).into(),
        })
    }
}

/// A value an op's inverse needs from the database the op ran on, read in
/// the op's own transaction: for `drop_identity`, its identity's
/// sequence's next value, privileges and comment, which the op reads under
/// the sequence's lock just before it drops the identity and leaves in a
/// setting local to the transaction, as one JSON object's text
/// (`{"next": ..., "grants": [...], "note": ...}`), which Rust keeps as it
/// is and only Postgres reads. The command that runs the op reads it there
/// ([`StoredValue::read`]) before the step commits and records it in its
/// ledger: `migrate` for an up, `rollback` for a down. Either gives the
/// latest value its ledger holds for the setting, from any migration
/// ([`StoredValue::give`]), in the transaction of the step whose
/// `add_identity` reads it ([`Op::given_value`]), so no key is given twice
/// either way (R-1132).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredValue {
    setting: String,
}

impl StoredValue {
    /// The empty value: what a command records for a setting whose table or
    /// column an op drops or creates ([`Op::ended_values`]), and gives as
    /// that setting's latest value. `add_identity`, either form, given it
    /// starts as on a column no identity was dropped from: past the
    /// column's highest, with the default privileges and no comment
    /// (S30-28).
    pub const EMPTY: &'static str = "{}";

    /// The value kept in `setting`, a name [`StoredValue::setting`] gave, as
    /// step 32 stores it in `op_data` (R-0989), for `migrate` and
    /// `rollback`, which hold no ops. A name that isn't `morm.next_` and 16
    /// lowercase hex digits is refused with [`Error::OpData`], so an edited
    /// `meta.json` can't name another setting.
    pub fn new(setting: &str) -> Result<StoredValue> {
        let ok = setting.strip_prefix("morm.next_").is_some_and(|hash| {
            hash.len() == 16 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        });
        if !ok {
            return Err(op_data_error(format!(
                "{setting:?} isn't a stored value's setting: morm.next_ and 16 lowercase hex \
                 digits"
            )));
        }
        Ok(StoredValue {
            setting: setting.to_owned(),
        })
    }

    /// The name of the setting the op leaves the value in and its inverse
    /// reads it from, `morm.next_` and a hash of the table and column, so
    /// two ops of one step never share one.
    pub fn setting(&self) -> &str {
        &self.setting
    }

    /// One `SELECT` whose one row holds the value as text, or `NULL` when
    /// the op didn't run in this transaction.
    pub fn sql(&self) -> String {
        format!(
            "SELECT NULLIF(pg_catalog.current_setting({}, true), '')",
            literal(&self.setting)
        )
    }

    /// Reads it on `client`, inside the transaction the op ran in: `None`
    /// when it didn't run there.
    pub async fn read(&self, client: &impl GenericClient) -> Result<Option<String>> {
        let row = client.query_one(self.sql().as_str(), &[]).await?;
        Ok(row.get::<_, Option<String>>(0))
    }

    /// The `SELECT` that gives `value` to the inverse, for the rest of the
    /// transaction it runs in.
    pub fn give_sql(&self, value: &str) -> String {
        give_sql(&self.setting, value)
    }

    /// Gives `value` to the inverse on `client`, inside the transaction
    /// the inverse runs in, before it runs.
    pub async fn give(&self, client: &impl GenericClient, value: &str) -> Result<()> {
        client.query_one(self.give_sql(value).as_str(), &[]).await?;
        Ok(())
    }
}

/// The `SELECT` that gives `value` to `setting` for the rest of the
/// transaction.
fn give_sql(setting: &str, value: &str) -> String {
    format!(
        "SELECT pg_catalog.set_config({}, {}, true)",
        literal(setting),
        literal(value)
    )
}

/// The setting `table`'s `column`'s stored value is kept in: a custom
/// setting's name must be plain letters, digits and `_`, so the table and
/// column go in as a 64-bit FNV-1a hash of their names, which is the same
/// on every run.
fn stored_setting(table: &QualifiedName, column: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [table.schema.as_str(), table.name.as_str(), column] {
        for byte in part.bytes().chain([0]) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("morm.next_{hash:016x}")
}

impl Op {
    /// The value its inverse needs from the database the op runs on:
    /// `Some` for `drop_identity`, its identity's sequence's next value,
    /// privileges and comment, which the op leaves for [`StoredValue::read`] in its transaction;
    /// `None` for every other kind. Step 32 stores what it gives in
    /// `op_data`, so `migrate` and `rollback` need no models: `migrate`
    /// reads it for an up's op, and `rollback` for a down's, as when the
    /// down of the diff's `add_identity` drops the identity (R-1132).
    pub fn stored_value(&self) -> Option<StoredValue> {
        match &self.kind {
            OpKind::DropIdentity { table, column, .. } => Some(StoredValue {
                setting: stored_setting(table, column),
            }),
            _ => None,
        }
    }

    /// The value the op reads when it's given one, from the same setting
    /// `drop_identity` on its column leaves it in: `Some` for
    /// `add_identity`, which starts the identity from it, with its
    /// privileges and comment, when it's further along than the value after
    /// the column's highest (R-1132); `None` for every other kind. The
    /// command running the op gives it ([`StoredValue::give`]) in the op's
    /// transaction: the latest value its ledger holds for the setting, from
    /// any migration, recorded by `migrate` or `rollback`, so no key a
    /// dropped identity gave is given again, along a chain of identity
    /// changes on one column under `rollback --to` too. The diff's `add_identity` runs
    /// as before when nothing is given; `drop_identity`'s inverse refuses.
    pub fn given_value(&self) -> Option<StoredValue> {
        match &self.kind {
            OpKind::AddIdentity { table, column, .. } => Some(StoredValue {
                setting: stored_setting(table, column),
            }),
            _ => None,
        }
    }

    /// The settings whose record ends when the op runs, in either
    /// direction: each column's for `create_table` and `drop_table`, the
    /// column's for `add_column` and `drop_column`, and for `set_expression`
    /// making a plain column generated, which drops it and adds it back on
    /// every version; none for every other kind. A setting names a column by its schema, table and column name,
    /// not by its object, so a table or column dropped or made under that
    /// name is a new one whose identity starts fresh. The command running
    /// the op records [`StoredValue::EMPTY`] for each of these settings its
    /// ledger holds a value for, in the step's transaction, in op order, as
    /// it records [`Op::stored_value`], so a later `add_identity` on that
    /// name is given the empty value and carries no old sequence's
    /// position, privileges or comment (S30-28).
    pub fn ended_values(&self) -> Vec<StoredValue> {
        let of = |table: &QualifiedName, column: &str| StoredValue {
            setting: stored_setting(table, column),
        };
        match &self.kind {
            OpKind::CreateTable { name, table, .. } | OpKind::DropTable { name, table, .. } => {
                table.columns.keys().map(|c| of(name, c)).collect()
            }
            OpKind::AddColumn { table, name, .. } | OpKind::DropColumn { table, name, .. } => {
                vec![of(table, name)]
            }
            OpKind::SetExpression {
                table, name, from, ..
            } if from.generated.is_none() => vec![of(table, name)],
            _ => Vec::new(),
        }
    }

    /// This op, holding `value`, a stored value in hand, as
    /// [`StoredValue::read`] gives it, so the op that reads it gives it to
    /// itself and needs nothing given: `drop_identity`'s inverse, and
    /// `add_identity` itself, then start the identity from it, with its
    /// privileges and comment, as from the value [`Op::stored_value`] read.
    /// Any other kind is given back unchanged.
    pub fn with_stored_value(mut self, value: impl Into<String>) -> Op {
        if let OpKind::DropIdentity { next, .. } | OpKind::AddIdentity { next, .. } = &mut self.kind
        {
            *next = Some(value.into());
        }
        self
    }

    /// An op of `kind`, in its kind's mode, whose step doesn't end after it.
    pub fn new(kind: OpKind) -> Op {
        Op {
            kind,
            mode: TxMode::Tx,
            ends_step: false,
            findings: Vec::new(),
            decisions: Vec::new(),
            rows: Vec::new(),
            checks: Vec::new(),
        }
    }

    /// This op, declaring that its step ends after it, so the planner puts
    /// whatever follows in a new transaction (R-0987), as `ALTER TYPE ...
    /// ADD VALUE` needs, since nothing can use a new value until the
    /// transaction that added it commits.
    pub fn ending_step(mut self) -> Op {
        self.ends_step = true;
        self
    }

    /// Sets its mode, so the planner's tests can plan a `no-tx` or `batch`
    /// op before a kind of either exists.
    #[cfg(test)]
    pub(crate) fn set_mode(&mut self, mode: TxMode) {
        self.mode = mode;
    }

    /// What it does.
    pub fn kind(&self) -> &OpKind {
        &self.kind
    }

    /// Whether its step ends after it (R-0987).
    pub fn ends_step(&self) -> bool {
        self.ends_step
    }

    /// Its kind's name, such as `add_column`.
    pub fn name(&self) -> &'static str {
        self.kind.name()
    }

    /// How its step runs (R-0555). Every kind here runs in a transaction;
    /// the safe forms of step 39 add `no-tx` and `batch` steps.
    pub fn mode(&self) -> TxMode {
        self.mode
    }

    /// Its forward SQL, its statements in order (R-0552).
    pub fn sql(&self) -> Vec<String> {
        self.kind.sql()
    }

    /// Its inverse, built from what it holds (R-0553), with the same step
    /// boundary.
    pub fn inverse(&self) -> Op {
        Op {
            kind: self.kind.inverse(),
            mode: self.mode,
            ends_step: self.ends_step,
            findings: Vec::new(),
            // A decision declared on the down goes with the inverse, which
            // is the op the down runs; one on the up alone stays here.
            decisions: self
                .decisions
                .iter()
                .filter(|d| d.direction != decision::Direction::Up)
                .cloned()
                .collect(),
            rows: Vec::new(),
            checks: Vec::new(),
        }
    }

    /// This op, declaring `decision` of its own (R-0587), through the same
    /// flow as morm's own decisions: `makemigrations` reads its object on
    /// scratch just before the op's step runs, in the direction it's
    /// declared for, builds its ID (R-1095) and asks it, and `meta.json`
    /// records the answer. One declared for [`Direction::Down`](decision::Direction::Down) or
    /// [`Direction::Both`](decision::Direction::Both) goes with the op's inverse too.
    pub fn with_decision(mut self, decision: Declared) -> Op {
        self.decisions.push(decision);
        self
    }

    /// The decisions it declared of its own.
    pub fn decisions(&self) -> &[Declared] {
        &self.decisions
    }

    /// This op, saying which values must or must not appear in the
    /// synthetic rows of a column it touches (R-0593).
    pub fn with_rows(mut self, rule: RowRule) -> Op {
        self.rows.push(rule);
        self
    }

    /// The row rules it declared.
    pub fn rows(&self) -> &[RowRule] {
        &self.rows
    }

    /// This op, adding a check of its own that the proof runs after the
    /// up, on the database the rows are in (R-0593).
    pub fn with_check(mut self, check: ProofCheck) -> Op {
        self.checks.push(check);
        self
    }

    /// The proof checks it declared.
    pub fn checks(&self) -> &[ProofCheck] {
        &self.checks
    }

    /// This op, declaring `finding` of its own (R-0988), which `lint`
    /// reports on its table and `--url` filters by that table's size like
    /// any other statement finding, so a later op kind adds a rule with no
    /// change to `lint`. Its inverse declares none of these; the op that
    /// builds a down adds its own.
    pub fn with_finding(mut self, finding: OpFinding) -> Op {
        self.findings.push(finding);
        self
    }

    /// The findings it declared of its own (R-0988).
    pub fn findings(&self) -> &[OpFinding] {
        &self.findings
    }

    /// The locks it takes, and whether it may rewrite or scan (R-0554).
    pub fn locks(&self) -> Locks {
        self.kind.locks()
    }

    /// What it does to data (R-0556).
    pub fn data_effect(&self) -> DataEffect {
        self.kind.data_effect()
    }

    /// The check that it's already in place (R-0557).
    pub fn precondition(&self) -> Precondition {
        Precondition {
            sql: precondition_sql(&self.kind.done()),
        }
    }

    /// The checks it adds, run on the live database before the first step
    /// (R-1200).
    pub fn preflight(&self) -> Vec<Preflight> {
        self.kind.preflight()
    }

    /// The table it's on, or `None` for a schema or an extension: the
    /// planner's lock order and tie-break.
    pub fn table(&self) -> Option<&QualifiedName> {
        self.kind.table()
    }
}

/// Every kind's name, as [`Op::name`] gives it, so a test can check it
/// exercised them all.
pub const KINDS: &[&str] = &[
    "create_schema",
    "drop_schema",
    "create_extension",
    "drop_extension",
    "set_extension_schema",
    "create_table",
    "drop_table",
    "add_column",
    "drop_column",
    "drop_expression",
    "set_expression",
    "set_type",
    "set_not_null",
    "validate_not_null",
    "invalidate_not_null",
    "set_default",
    "add_identity",
    "drop_identity",
    "set_identity",
    "replace_default_with_identity",
    "replace_identity_with_default",
    "add_primary_key",
    "drop_primary_key",
    "change_primary_key",
    "add_constraint",
    "drop_constraint",
    "validate_constraint",
    "invalidate_constraint",
    "create_index",
    "drop_index",
    "set_table_options",
    "set_row_security",
    "rename_table",
    "rename_constraint",
    "rename_index",
    "rename_sequence",
    "rename_column",
    "set_comment",
];

/// Postgres's own name for an object it names after `name1` and `name2`
/// with `label`, as its `makeObjectName` does, and `#[model]` with it:
/// `{name1}_{name2}_{label}`, with the longer of the two names cut, a byte
/// at a time and never inside a character, until the whole fits in 63
/// bytes.
pub(crate) fn pg_object_name(name1: &str, name2: Option<&str>, label: &str) -> String {
    use morm_core::names::MAX_NAME_BYTES;
    let mut overhead = label.len() + 1;
    let (mut n1, mut n2) = (name1.len(), name2.map_or(0, str::len));
    if name2.is_some() {
        overhead += 1;
    }
    let avail = MAX_NAME_BYTES.saturating_sub(overhead);
    while n1 + n2 > avail {
        if n1 > n2 {
            n1 -= 1;
        } else {
            n2 -= 1;
        }
    }
    let clip = |s: &str, mut n: usize| {
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s[..n].to_owned()
    };
    let mut out = clip(name1, n1);
    if let Some(n) = name2 {
        out.push('_');
        out.push_str(&clip(n, n2));
    }
    out.push('_');
    out.push_str(label);
    out
}

/// A name quoted as generated SQL always quotes it.
pub(crate) fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// A schema-qualified name, each part quoted.
pub(crate) fn qualified(name: &QualifiedName) -> String {
    format!("{}.{}", quote(&name.schema), quote(&name.name))
}

/// A string literal, under `standard_conforming_strings = on`, which an
/// `E''` literal doesn't depend on: a backslash is doubled.
pub(crate) fn literal(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('\'', "''");
    if text.contains('\\') {
        format!("E'{escaped}'")
    } else {
        format!("'{escaped}'")
    }
}

fn literal_opt(text: Option<&str>) -> String {
    text.map_or_else(|| "NULL".to_owned(), literal)
}

/// The `regclass` of a table, as a literal.
fn regclass(name: &QualifiedName) -> String {
    format!("{}::regclass", literal(&qualified(name)))
}

/// Wraps `check`, a boolean expression, so it reads under an empty
/// `search_path` and puts the session's back (R-0557).
fn precondition_sql(check: &str) -> String {
    format!(
        "WITH morm_old AS MATERIALIZED (SELECT current_setting('search_path') AS v, \
         set_config('search_path', '', true) AS s), \
         morm_done AS MATERIALIZED (SELECT ({check}) AS done FROM morm_old) \
         SELECT morm_done.done, set_config('search_path', morm_old.v, true) \
         FROM morm_done, morm_old"
    )
}

/// The sequence options as `CREATE SEQUENCE` and an identity take them.
fn sequence_options(o: &SequenceOptions) -> String {
    format!(
        "INCREMENT BY {} MINVALUE {} MAXVALUE {} START WITH {} CACHE {} {}",
        o.increment,
        o.min,
        o.max,
        o.start,
        o.cache,
        if o.cycle { "CYCLE" } else { "NO CYCLE" }
    )
}

fn identity_sql(identity: &Identity) -> String {
    format!(
        "GENERATED {} AS IDENTITY ({})",
        if identity.always {
            "ALWAYS"
        } else {
            "BY DEFAULT"
        },
        sequence_options(&identity.options)
    )
}

/// A column as `CREATE TABLE` and `ADD COLUMN` write it.
fn column_sql(name: &str, c: &Column) -> String {
    let mut s = format!("{} {}", quote(name), c.type_name);
    if let Some(collation) = &c.collation {
        let _ = write!(s, " COLLATE {collation}");
    }
    if let Some(g) = &c.generated {
        let _ = write!(
            s,
            " GENERATED ALWAYS AS ({}) {}",
            g.expression,
            if g.stored { "STORED" } else { "VIRTUAL" }
        );
    }
    if let Some(identity) = &c.identity {
        let _ = write!(s, " {}", identity_sql(identity));
    }
    if c.not_null {
        s.push_str(" NOT NULL");
    }
    if let Some(d) = &c.default {
        let _ = write!(s, " DEFAULT ({d})");
    }
    s
}

/// The statements that put a table's comments, indexes and row security on
/// it after `CREATE TABLE`.
fn table_extras(name: &QualifiedName, t: &Table, out: &mut Vec<String>) {
    for index in t.indexes.values() {
        out.push(index.definition.clone());
    }
    if t.row_security {
        out.push(format!(
            "ALTER TABLE {} ENABLE ROW LEVEL SECURITY",
            qualified(name)
        ));
    }
    if t.force_row_security {
        out.push(format!(
            "ALTER TABLE {} FORCE ROW LEVEL SECURITY",
            qualified(name)
        ));
    }
    let mut comment = |target: CommentTarget, text: &Option<String>| {
        if let Some(text) = text {
            out.push(comment_sql(&target, Some(text)));
        }
    };
    comment(CommentTarget::Table(name.clone()), &t.comment);
    for (c, column) in &t.columns {
        comment(
            CommentTarget::Column(name.clone(), c.clone()),
            &column.comment,
        );
    }
    if let Some(key) = &t.primary_key {
        comment(
            CommentTarget::Constraint(name.clone(), key.name.clone()),
            &key.comment,
        );
    }
    for (c, constraint) in &t.constraints {
        comment(
            CommentTarget::Constraint(name.clone(), c.clone()),
            &constraint.comment,
        );
    }
    for (i, index) in &t.indexes {
        comment(
            CommentTarget::Index(name.clone(), i.clone()),
            &index.comment,
        );
    }
}

fn comment_sql(target: &CommentTarget, text: Option<&str>) -> String {
    let on = match target {
        CommentTarget::Schema(s) => format!("SCHEMA {}", quote(s)),
        CommentTarget::Table(t) => format!("TABLE {}", qualified(t)),
        CommentTarget::Column(t, c) => format!("COLUMN {}.{}", qualified(t), quote(c)),
        CommentTarget::Constraint(t, c) => format!("CONSTRAINT {} ON {}", quote(c), qualified(t)),
        CommentTarget::Index(t, i) => format!("INDEX {}.{}", quote(&t.schema), quote(i)),
    };
    format!("COMMENT ON {on} IS {}", literal_opt(text))
}

/// The SQL `obj_description` reading `target`'s comment.
fn comment_expr(target: &CommentTarget) -> String {
    match target {
        CommentTarget::Schema(s) => format!(
            "(SELECT obj_description(n.oid, 'pg_namespace') FROM pg_namespace n \
             WHERE n.nspname = {})",
            literal(s)
        ),
        CommentTarget::Table(t) => {
            format!(
                "obj_description(to_regclass({}), 'pg_class')",
                literal(&qualified(t))
            )
        }
        CommentTarget::Column(t, c) => format!(
            "(SELECT col_description(a.attrelid, a.attnum) FROM pg_attribute a \
             WHERE a.attrelid = to_regclass({}) AND a.attname = {} AND NOT a.attisdropped)",
            literal(&qualified(t)),
            literal(c)
        ),
        CommentTarget::Constraint(t, c) => format!(
            "(SELECT obj_description(k.oid, 'pg_constraint') FROM pg_constraint k \
             WHERE k.conrelid = to_regclass({}) AND k.conname = {})",
            literal(&qualified(t)),
            literal(c)
        ),
        CommentTarget::Index(t, i) => format!(
            "obj_description(to_regclass({}), 'pg_class')",
            literal(&format!("{}.{}", quote(&t.schema), quote(i)))
        ),
    }
}

/// The SQL reading a column's `pg_attribute` row, as `a`, in a `FROM`.
fn attribute(table: &QualifiedName, column: &str) -> String {
    format!(
        "pg_attribute a WHERE a.attrelid = to_regclass({}) AND a.attname = {} \
         AND NOT a.attisdropped",
        literal(&qualified(table)),
        literal(column)
    )
}

/// Whether the column `a` has a Postgres 18 `NOT NULL ... NOT VALID` not
/// validated since.
fn invalid_not_null() -> String {
    "EXISTS (SELECT 1 FROM pg_constraint n WHERE n.conrelid = a.attrelid AND n.contype = 'n' \
     AND n.conkey = ARRAY[a.attnum] AND NOT n.convalidated)"
        .to_owned()
}

/// The SQL reading a constraint's `pg_constraint` row, as `k`, in a `FROM`.
fn constraint_row(table: &QualifiedName, name: &str) -> String {
    format!(
        "pg_constraint k WHERE k.conrelid = to_regclass({}) AND k.conname = {}",
        literal(&qualified(table)),
        literal(name)
    )
}

/// An integer type's place, narrowest first.
pub(crate) fn integer_rank(t: &str) -> Option<u8> {
    match t {
        "smallint" => Some(1),
        "integer" => Some(2),
        "bigint" => Some(3),
        _ => None,
    }
}

/// `numeric(p,s)` as `(p, s)`, and unbounded `numeric` as `None`.
fn numeric(t: &str) -> Option<Option<(u32, u32)>> {
    if t == "numeric" {
        return Some(None);
    }
    let (p, s) = t
        .strip_prefix("numeric(")?
        .strip_suffix(')')?
        .split_once(',')?;
    Some(Some((p.parse().ok()?, s.parse().ok()?)))
}

/// A `timestamp`'s precision and time zone kind: `timestamp(3) with time
/// zone` as `(3, true)`; an unbounded one has precision 6.
fn timestamp(t: &str) -> Option<(u32, bool)> {
    let (head, zone) = if let Some(h) = t.strip_suffix(" with time zone") {
        (h, true)
    } else {
        (t.strip_suffix(" without time zone")?, false)
    };
    if head == "timestamp" {
        return Some((6, zone));
    }
    let n = head
        .strip_prefix("timestamp(")?
        .strip_suffix(')')?
        .parse()
        .ok()?;
    Some((n, zone))
}

/// Whether a change of `numeric` or `timestamp` precision keeps every
/// value, as Postgres only relabels it: a `numeric` gaining precision at
/// the same scale or losing its bound, a `timestamp` gaining precision.
fn widens_in_place(f: &str, t: &str) -> bool {
    match (numeric(f), numeric(t)) {
        (Some(Some((p, s))), Some(Some((q, u)))) => return s == u && p <= q,
        (Some(_), Some(None)) => return true,
        _ => {}
    }
    match (timestamp(f), timestamp(t)) {
        (Some((a, z)), Some((b, y))) => z == y && a <= b,
        _ => false,
    }
}

/// Whether a type change is known to keep every value: a wider integer,
/// `real` to `double precision`, a longer or unbounded `varchar`, `text`,
/// a `numeric` gaining precision at the same scale or losing its bound,
/// and a `timestamp` gaining precision. Anything else counts as `lossy`,
/// which may over-declare a change that keeps values, never under-declare.
fn widens(from: &ColumnType, to: &ColumnType) -> bool {
    if let (Some(a), Some(b)) = (integer_rank(&from.type_name), integer_rank(&to.type_name)) {
        return a <= b;
    }
    if from.type_name == "real" && to.type_name == "double precision" {
        return true;
    }
    if widens_in_place(&from.type_name, &to.type_name) {
        return true;
    }
    let length = |t: &str| {
        t.strip_prefix("character varying(")
            .and_then(|r| r.strip_suffix(')'))
            .and_then(|n| n.parse::<u32>().ok())
    };
    let f = from.type_name.as_str();
    let t = to.type_name.as_str();
    let textual = |t: &str| t == "text" || t == "character varying" || length(t).is_some();
    match (length(f), length(t)) {
        (Some(a), Some(b)) => a <= b,
        (_, None) if t == "text" || t == "character varying" => textual(f),
        _ => false,
    }
}

/// Whether a type change needs no rewrite: Postgres only relabels a
/// `varchar` that gets longer or loses its bound, or becomes `text`, and a
/// `numeric` or `timestamp` that [`widens_in_place`], with the same
/// collation.
fn relabels(from: &ColumnType, to: &ColumnType) -> bool {
    from.collation == to.collation
        && integer_rank(&from.type_name).is_none()
        && from.type_name != "real"
        && widens(from, to)
}

/// Whether a constant default can be added with no rewrite: anything but
/// an expression Postgres might find volatile. The text is only a hint, so
/// anything that calls a function counts as possibly volatile.
fn constant_default(text: &str) -> bool {
    !text.contains('(')
}

impl OpKind {
    fn name(&self) -> &'static str {
        match self {
            OpKind::CreateSchema { .. } => "create_schema",
            OpKind::DropSchema { .. } => "drop_schema",
            OpKind::CreateExtension { .. } => "create_extension",
            OpKind::DropExtension { .. } => "drop_extension",
            OpKind::SetExtensionSchema { .. } => "set_extension_schema",
            OpKind::CreateTable { .. } => "create_table",
            OpKind::DropTable { .. } => "drop_table",
            OpKind::AddColumn { .. } => "add_column",
            OpKind::DropColumn { .. } => "drop_column",
            OpKind::DropExpression { .. } => "drop_expression",
            OpKind::SetExpression { .. } => "set_expression",
            OpKind::SetType { .. } => "set_type",
            OpKind::SetNotNull { .. } => "set_not_null",
            OpKind::ValidateNotNull { .. } => "validate_not_null",
            OpKind::InvalidateNotNull { .. } => "invalidate_not_null",
            OpKind::SetDefault { .. } => "set_default",
            OpKind::AddIdentity { .. } => "add_identity",
            OpKind::DropIdentity { .. } => "drop_identity",
            OpKind::SetIdentity { .. } => "set_identity",
            OpKind::ReplaceDefaultWithIdentity(_) => "replace_default_with_identity",
            OpKind::ReplaceIdentityWithDefault(_) => "replace_identity_with_default",
            OpKind::AddPrimaryKey { .. } => "add_primary_key",
            OpKind::DropPrimaryKey { .. } => "drop_primary_key",
            OpKind::ChangePrimaryKey { .. } => "change_primary_key",
            OpKind::AddConstraint { .. } => "add_constraint",
            OpKind::DropConstraint { .. } => "drop_constraint",
            OpKind::ValidateConstraint { .. } => "validate_constraint",
            OpKind::InvalidateConstraint { .. } => "invalidate_constraint",
            OpKind::CreateIndex { .. } => "create_index",
            OpKind::DropIndex { .. } => "drop_index",
            OpKind::SetTableOptions { .. } => "set_table_options",
            OpKind::SetRowSecurity { .. } => "set_row_security",
            OpKind::RenameTable { .. } => "rename_table",
            OpKind::RenameObject { what, .. } => match what {
                Renamed::Constraint => "rename_constraint",
                Renamed::Index => "rename_index",
                Renamed::Sequence => "rename_sequence",
            },
            OpKind::RenameColumn { .. } => "rename_column",
            OpKind::SetComment { .. } => "set_comment",
            OpKind::SetSequence { .. } => "set_sequence",
            OpKind::Attached {
                restores: false, ..
            } => "drop_attached",
            OpKind::Attached { restores: true, .. } => "restore_attached",
        }
    }

    pub(crate) fn table(&self) -> Option<&QualifiedName> {
        match self {
            OpKind::CreateSchema { .. }
            | OpKind::DropSchema { .. }
            | OpKind::CreateExtension { .. }
            | OpKind::DropExtension { .. }
            | OpKind::SetExtensionSchema { .. } => None,
            OpKind::CreateTable { name, .. } | OpKind::DropTable { name, .. } => Some(name),
            OpKind::AddColumn { table, .. }
            | OpKind::DropColumn { table, .. }
            | OpKind::DropExpression { table, .. }
            | OpKind::SetExpression { table, .. }
            | OpKind::SetType { table, .. }
            | OpKind::SetNotNull { table, .. }
            | OpKind::ValidateNotNull { table, .. }
            | OpKind::InvalidateNotNull { table, .. }
            | OpKind::SetDefault { table, .. }
            | OpKind::AddIdentity { table, .. }
            | OpKind::DropIdentity { table, .. }
            | OpKind::SetIdentity { table, .. }
            | OpKind::AddPrimaryKey { table, .. }
            | OpKind::DropPrimaryKey { table, .. }
            | OpKind::ChangePrimaryKey { table, .. }
            | OpKind::AddConstraint { table, .. }
            | OpKind::DropConstraint { table, .. }
            | OpKind::ValidateConstraint { table, .. }
            | OpKind::InvalidateConstraint { table, .. }
            | OpKind::CreateIndex { table, .. }
            | OpKind::DropIndex { table, .. }
            | OpKind::SetTableOptions { table, .. }
            | OpKind::SetRowSecurity { table, .. }
            | OpKind::RenameObject { table, .. }
            | OpKind::RenameColumn { table, .. }
            | OpKind::SetSequence { table, .. }
            | OpKind::Attached { table, .. } => Some(table),
            OpKind::RenameTable { from, .. } => Some(from),
            OpKind::ReplaceDefaultWithIdentity(s) | OpKind::ReplaceIdentityWithDefault(s) => {
                Some(&s.table)
            }
            OpKind::SetComment { target, .. } => match target {
                CommentTarget::Schema(_) => None,
                CommentTarget::Table(t)
                | CommentTarget::Column(t, _)
                | CommentTarget::Constraint(t, _)
                | CommentTarget::Index(t, _) => Some(t),
            },
        }
    }

    fn sql(&self) -> Vec<String> {
        let alter = |t: &QualifiedName| format!("ALTER TABLE {}", qualified(t));
        match self {
            OpKind::CreateSchema { name, comment } => {
                let mut out = vec![format!("CREATE SCHEMA {}", quote(name))];
                if comment.is_some() {
                    out.push(comment_sql(
                        &CommentTarget::Schema(name.clone()),
                        comment.as_deref(),
                    ));
                }
                out
            }
            OpKind::DropSchema { name, .. } => vec![format!("DROP SCHEMA {}", quote(name))],
            OpKind::CreateExtension { name, schema } => vec![format!(
                "CREATE EXTENSION {} SCHEMA {}",
                quote(name),
                quote(schema)
            )],
            OpKind::DropExtension { name, .. } => {
                vec![format!("DROP EXTENSION {}", quote(name))]
            }
            OpKind::SetExtensionSchema { name, to, .. } => vec![format!(
                "ALTER EXTENSION {} SET SCHEMA {}",
                quote(name),
                quote(to)
            )],
            OpKind::CreateTable {
                name,
                table,
                sequences,
                form,
            } => {
                let mut items: Vec<String> = form
                    .columns
                    .iter()
                    .filter_map(|c| table.columns.get_key_value(c))
                    .chain(
                        table
                            .columns
                            .iter()
                            .filter(|(c, _)| !form.columns.contains(c)),
                    )
                    .map(|(c, column)| column_sql(c, column))
                    .collect();
                if let Some(key) = &table.primary_key {
                    items.push(format!(
                        "CONSTRAINT {} {}",
                        quote(&key.name),
                        key.definition
                    ));
                }
                for (c, constraint) in &table.constraints {
                    items.push(format!("CONSTRAINT {} {}", quote(c), constraint.definition));
                }
                let mut options = table.options.clone();
                options.extend(form.toast.iter().map(|o| format!("toast.{o}")));
                let mut with = String::new();
                if let Some(am) = &form.access_method {
                    with.push_str(&format!(" USING {}", quote(am)));
                }
                if !options.is_empty() {
                    with.push_str(&format!(" WITH ({})", options.join(", ")));
                }
                if let Some(t) = &form.tablespace {
                    with.push_str(&format!(" TABLESPACE {}", quote(t)));
                }
                let mut out: Vec<String> = sequences.iter().map(OwnedSequence::create).collect();
                out.push(format!(
                    "CREATE {}TABLE {} ({}){with}",
                    if form.unlogged { "UNLOGGED " } else { "" },
                    qualified(name),
                    items.join(", ")
                ));
                table_extras(name, table, &mut out);
                for s in sequences {
                    out.extend(s.own(name));
                }
                out
            }
            OpKind::DropTable { name, .. } => vec![format!("DROP TABLE {}", qualified(name))],
            OpKind::AddColumn {
                table,
                name,
                column,
                sequences,
            } => {
                let mut out: Vec<String> = sequences.iter().map(OwnedSequence::create).collect();
                out.push(format!(
                    "{} ADD COLUMN {}",
                    alter(table),
                    column_sql(name, column)
                ));
                for s in sequences {
                    out.extend(s.own(table));
                }
                if column.comment.is_some() {
                    out.push(comment_sql(
                        &CommentTarget::Column(table.clone(), name.clone()),
                        column.comment.as_deref(),
                    ));
                }
                out
            }
            OpKind::DropColumn { table, name, .. } => {
                vec![format!("{} DROP COLUMN {}", alter(table), quote(name))]
            }
            OpKind::DropExpression {
                table,
                name,
                column,
            } => drop_expression_sql(table, name, column),
            OpKind::SetExpression {
                table,
                name,
                from,
                to,
            } => set_expression_sql(table, name, from, to),
            OpKind::SetType {
                table,
                column,
                to,
                generated,
                ..
            } => {
                let collate = to
                    .collation
                    .as_ref()
                    .map(|c| format!(" COLLATE {c}"))
                    .unwrap_or_default();
                let change = format!(
                    "{} ALTER COLUMN {c} TYPE {t}{collate} USING {c}::{t}",
                    alter(table),
                    c = quote(column),
                    t = to.type_name
                );
                if generated.is_empty() {
                    return vec![change];
                }
                let columns: Vec<(&str, Replace<'_>)> = generated
                    .iter()
                    .map(|(n, _, after)| (n.as_str(), Replace::Add(after)))
                    .collect();
                let mut out = vec![rebuild_sql(table, &columns, &change)];
                for (n, _, after) in generated {
                    out.extend(column_comment(table, n, after));
                }
                out
            }
            OpKind::SetNotNull {
                table, column, to, ..
            } => vec![format!(
                "{} ALTER COLUMN {} {} NOT NULL",
                alter(table),
                quote(column),
                if *to { "SET" } else { "DROP" }
            )],
            OpKind::ValidateNotNull { table, column } => vec![format!(
                "{} ALTER COLUMN {} SET NOT NULL",
                alter(table),
                quote(column)
            )],
            OpKind::InvalidateNotNull { table, column } => vec![
                format!(
                    "{} ALTER COLUMN {} DROP NOT NULL",
                    alter(table),
                    quote(column)
                ),
                format!(
                    "{} ADD CONSTRAINT {} NOT NULL {} NOT VALID",
                    alter(table),
                    quote(&pg_object_name(&table.name, Some(column), "not_null")),
                    quote(column)
                ),
            ],
            OpKind::SetDefault {
                table, column, to, ..
            } => vec![match to {
                Some(d) => format!(
                    "{} ALTER COLUMN {} SET DEFAULT ({d})",
                    alter(table),
                    quote(column)
                ),
                None => format!(
                    "{} ALTER COLUMN {} DROP DEFAULT",
                    alter(table),
                    quote(column)
                ),
            }],
            OpKind::AddIdentity {
                table,
                column,
                identity,
                stored,
                next,
            } => add_identity_sql(table, column, identity, *stored, next.as_deref()),
            OpKind::DropIdentity { table, column, .. } => drop_identity_sql(table, column),
            OpKind::SetIdentity {
                table, column, to, ..
            } => {
                let o = &to.options;
                vec![format!(
                    "{} ALTER COLUMN {} SET GENERATED {} SET INCREMENT BY {} SET MINVALUE {} \
                     SET MAXVALUE {} SET START WITH {} SET CACHE {} SET {}",
                    alter(table),
                    quote(column),
                    if to.always { "ALWAYS" } else { "BY DEFAULT" },
                    o.increment,
                    o.min,
                    o.max,
                    o.start,
                    o.cache,
                    if o.cycle { "CYCLE" } else { "NO CYCLE" }
                )]
            }
            OpKind::ReplaceDefaultWithIdentity(s) => replace_default_sql(s),
            OpKind::ReplaceIdentityWithDefault(s) => restore_default_sql(s),
            OpKind::AddPrimaryKey { table, key } => {
                let mut out = vec![format!(
                    "{} ADD CONSTRAINT {} {}",
                    alter(table),
                    quote(&key.name),
                    key.definition
                )];
                if key.comment.is_some() {
                    out.push(comment_sql(
                        &CommentTarget::Constraint(table.clone(), key.name.clone()),
                        key.comment.as_deref(),
                    ));
                }
                out
            }
            OpKind::DropPrimaryKey { table, key } => vec![format!(
                "{} DROP CONSTRAINT {}",
                alter(table),
                quote(&key.name)
            )],
            OpKind::ChangePrimaryKey { table, from, to } => {
                let mut out = Vec::new();
                if from.columns == to.columns
                    && from.deferrable == to.deferrable
                    && from.deferred == to.deferred
                {
                    if from.name != to.name {
                        out.push(format!(
                            "{} RENAME CONSTRAINT {} TO {}",
                            alter(table),
                            quote(&from.name),
                            quote(&to.name)
                        ));
                    }
                } else {
                    out.push(format!(
                        "{} DROP CONSTRAINT {}",
                        alter(table),
                        quote(&from.name)
                    ));
                    out.push(format!(
                        "{} ADD CONSTRAINT {} {}",
                        alter(table),
                        quote(&to.name),
                        to.definition
                    ));
                }
                if from.comment != to.comment {
                    out.push(comment_sql(
                        &CommentTarget::Constraint(table.clone(), to.name.clone()),
                        to.comment.as_deref(),
                    ));
                }
                out
            }
            OpKind::AddConstraint {
                table,
                name,
                constraint,
            } => {
                let mut out = vec![format!(
                    "{} ADD CONSTRAINT {} {}",
                    alter(table),
                    quote(name),
                    constraint.definition
                )];
                if constraint.comment.is_some() {
                    out.push(comment_sql(
                        &CommentTarget::Constraint(table.clone(), name.clone()),
                        constraint.comment.as_deref(),
                    ));
                }
                out
            }
            OpKind::DropConstraint { table, name, .. } => {
                vec![format!("{} DROP CONSTRAINT {}", alter(table), quote(name))]
            }
            OpKind::ValidateConstraint { table, name, .. } => vec![format!(
                "{} VALIDATE CONSTRAINT {}",
                alter(table),
                quote(name)
            )],
            OpKind::InvalidateConstraint {
                table,
                name,
                constraint,
            } => {
                let mut out = vec![
                    format!("{} DROP CONSTRAINT {}", alter(table), quote(name)),
                    format!(
                        "{} ADD CONSTRAINT {} {} NOT VALID",
                        alter(table),
                        quote(name),
                        constraint.definition
                    ),
                ];
                if constraint.comment.is_some() {
                    out.push(comment_sql(
                        &CommentTarget::Constraint(table.clone(), name.clone()),
                        constraint.comment.as_deref(),
                    ));
                }
                out
            }
            OpKind::CreateIndex { table, name, index } => {
                let mut out = vec![index.definition.clone()];
                if index.comment.is_some() {
                    out.push(comment_sql(
                        &CommentTarget::Index(table.clone(), name.clone()),
                        index.comment.as_deref(),
                    ));
                }
                out
            }
            OpKind::DropIndex { table, name, .. } => vec![format!(
                "DROP INDEX {}.{}",
                quote(&table.schema),
                quote(name)
            )],
            OpKind::SetTableOptions { table, from, to } => {
                let key = |o: &String| o.split('=').next().unwrap_or(o).to_owned();
                let kept: Vec<String> = to.iter().map(key).collect();
                let reset: Vec<String> =
                    from.iter().map(key).filter(|k| !kept.contains(k)).collect();
                let mut out = Vec::new();
                if !reset.is_empty() {
                    out.push(format!("{} RESET ({})", alter(table), reset.join(", ")));
                }
                if !to.is_empty() {
                    out.push(format!("{} SET ({})", alter(table), to.join(", ")));
                }
                out
            }
            OpKind::SetRowSecurity { table, from, to } => {
                let mut out = Vec::new();
                if from.0 != to.0 {
                    out.push(format!(
                        "{} {} ROW LEVEL SECURITY",
                        alter(table),
                        if to.0 { "ENABLE" } else { "DISABLE" }
                    ));
                }
                if from.1 != to.1 {
                    out.push(format!(
                        "{} {} ROW LEVEL SECURITY",
                        alter(table),
                        if to.1 { "FORCE" } else { "NO FORCE" }
                    ));
                }
                out
            }
            OpKind::RenameTable { from, to, .. } => {
                vec![format!(
                    "ALTER TABLE {} RENAME TO {}",
                    qualified(from),
                    quote(to)
                )]
            }
            OpKind::RenameObject {
                table,
                what,
                from,
                to,
                ..
            } => vec![match what {
                Renamed::Constraint => format!(
                    "ALTER TABLE {} RENAME CONSTRAINT {} TO {}",
                    qualified(table),
                    quote(from),
                    quote(to)
                ),
                Renamed::Index | Renamed::Sequence => format!(
                    "ALTER {} {} RENAME TO {}",
                    if *what == Renamed::Index {
                        "INDEX"
                    } else {
                        "SEQUENCE"
                    },
                    qualified(&QualifiedName::new(table.schema.clone(), from.clone())),
                    quote(to)
                ),
            }],
            OpKind::RenameColumn {
                table, from, to, ..
            } => vec![format!(
                "ALTER TABLE {} RENAME COLUMN {} TO {}",
                qualified(table),
                quote(from),
                quote(to)
            )],
            OpKind::SetComment { target, to, .. } => vec![comment_sql(target, to.as_deref())],
            OpKind::SetSequence { sequence, to, .. } => vec![format!(
                "ALTER SEQUENCE {} AS {} {}",
                qualified(sequence),
                to.type_name,
                sequence_options(to)
            )],
            OpKind::Attached {
                items, restores, ..
            } => {
                if *restores {
                    items.iter().flat_map(|i| i.create.clone()).collect()
                } else {
                    items.iter().filter_map(|i| i.drop.clone()).collect()
                }
            }
        }
    }

    fn inverse(&self) -> OpKind {
        match self.clone() {
            OpKind::CreateSchema { name, comment } => OpKind::DropSchema { name, comment },
            OpKind::DropSchema { name, comment } => OpKind::CreateSchema { name, comment },
            OpKind::CreateExtension { name, schema } => OpKind::DropExtension { name, schema },
            OpKind::DropExtension { name, schema } => OpKind::CreateExtension { name, schema },
            OpKind::SetExtensionSchema { name, from, to } => OpKind::SetExtensionSchema {
                name,
                from: to,
                to: from,
            },
            OpKind::CreateTable {
                name,
                table,
                sequences,
                form,
            } => OpKind::DropTable {
                name,
                table,
                sequences,
                form,
            },
            OpKind::DropTable {
                name,
                table,
                sequences,
                form,
            } => OpKind::CreateTable {
                name,
                table,
                sequences,
                form,
            },
            OpKind::AddColumn {
                table,
                name,
                column,
                sequences,
            } => OpKind::DropColumn {
                table,
                name,
                column,
                sequences,
            },
            OpKind::DropColumn {
                table,
                name,
                column,
                sequences,
            } => OpKind::AddColumn {
                table,
                name,
                column,
                sequences,
            },
            OpKind::DropExpression {
                table,
                name,
                column,
            } => OpKind::SetExpression {
                table,
                name,
                from: Column {
                    generated: None,
                    ..column.clone()
                },
                to: column,
            },
            OpKind::SetExpression {
                table,
                name,
                from,
                to,
            } => {
                if from.generated.is_none() {
                    OpKind::DropExpression {
                        table,
                        name,
                        column: to,
                    }
                } else {
                    OpKind::SetExpression {
                        table,
                        name,
                        from: to,
                        to: from,
                    }
                }
            }
            OpKind::SetType {
                table,
                column,
                from,
                to,
                generated,
                linked,
            } => OpKind::SetType {
                table,
                column,
                from: to,
                to: from,
                generated: generated.into_iter().map(|(n, b, a)| (n, a, b)).collect(),
                linked,
            },
            OpKind::SetNotNull {
                table,
                column,
                from,
                to,
            } => OpKind::SetNotNull {
                table,
                column,
                from: to,
                to: from,
            },
            OpKind::ValidateNotNull { table, column } => {
                OpKind::InvalidateNotNull { table, column }
            }
            OpKind::InvalidateNotNull { table, column } => {
                OpKind::ValidateNotNull { table, column }
            }
            OpKind::SetDefault {
                table,
                column,
                from,
                to,
            } => OpKind::SetDefault {
                table,
                column,
                from: to,
                to: from,
            },
            OpKind::AddIdentity {
                table,
                column,
                identity,
                ..
            } => OpKind::DropIdentity {
                table,
                column,
                identity,
                next: None,
            },
            OpKind::DropIdentity {
                table,
                column,
                identity,
                next,
            } => OpKind::AddIdentity {
                table,
                column,
                identity,
                stored: true,
                next,
            },
            OpKind::SetIdentity {
                table,
                column,
                from,
                to,
            } => OpKind::SetIdentity {
                table,
                column,
                from: to,
                to: from,
            },
            OpKind::ReplaceDefaultWithIdentity(s) => {
                OpKind::ReplaceIdentityWithDefault(IdentitySwap {
                    restores: false,
                    ..s
                })
            }
            OpKind::ReplaceIdentityWithDefault(s) => {
                OpKind::ReplaceDefaultWithIdentity(IdentitySwap {
                    restores: true,
                    ..s
                })
            }
            OpKind::AddPrimaryKey { table, key } => OpKind::DropPrimaryKey { table, key },
            OpKind::DropPrimaryKey { table, key } => OpKind::AddPrimaryKey { table, key },
            OpKind::ChangePrimaryKey { table, from, to } => OpKind::ChangePrimaryKey {
                table,
                from: to,
                to: from,
            },
            OpKind::AddConstraint {
                table,
                name,
                constraint,
            } => OpKind::DropConstraint {
                table,
                name,
                constraint,
            },
            OpKind::DropConstraint {
                table,
                name,
                constraint,
            } => OpKind::AddConstraint {
                table,
                name,
                constraint,
            },
            OpKind::ValidateConstraint {
                table,
                name,
                constraint,
            } => OpKind::InvalidateConstraint {
                table,
                name,
                constraint,
            },
            OpKind::InvalidateConstraint {
                table,
                name,
                constraint,
            } => OpKind::ValidateConstraint {
                table,
                name,
                constraint,
            },
            OpKind::CreateIndex { table, name, index } => OpKind::DropIndex { table, name, index },
            OpKind::DropIndex { table, name, index } => OpKind::CreateIndex { table, name, index },
            OpKind::SetTableOptions { table, from, to } => OpKind::SetTableOptions {
                table,
                from: to,
                to: from,
            },
            OpKind::SetRowSecurity { table, from, to } => OpKind::SetRowSecurity {
                table,
                from: to,
                to: from,
            },
            OpKind::RenameTable { from, to, restores } => OpKind::RenameTable {
                from: QualifiedName::new(from.schema.clone(), to),
                to: from.name,
                restores: !restores,
            },
            OpKind::RenameObject {
                table,
                what,
                from,
                to,
                restores,
            } => OpKind::RenameObject {
                table,
                what,
                from: to,
                to: from,
                restores: !restores,
            },
            OpKind::RenameColumn {
                table,
                from,
                to,
                restores,
            } => OpKind::RenameColumn {
                table,
                from: to,
                to: from,
                restores: !restores,
            },
            OpKind::SetComment { target, from, to } => OpKind::SetComment {
                target,
                from: to,
                to: from,
            },
            OpKind::SetSequence {
                table,
                column,
                sequence,
                from,
                to,
            } => OpKind::SetSequence {
                table,
                column,
                sequence,
                from: to,
                to: from,
            },
            OpKind::Attached {
                table,
                of,
                items,
                restores,
            } => OpKind::Attached {
                table,
                of,
                items,
                restores: !restores,
            },
        }
    }

    fn locks(&self) -> Locks {
        use LockLevel::*;
        let on = |t: &QualifiedName, level| vec![(t.clone(), level)];
        let plain = |tables| Locks {
            tables,
            rewrite: false,
            scan: false,
        };
        match self {
            OpKind::CreateSchema { .. }
            | OpKind::DropSchema { .. }
            | OpKind::CreateExtension { .. }
            | OpKind::DropExtension { .. }
            | OpKind::SetExtensionSchema { .. }
            | OpKind::CreateTable { .. } => plain(Vec::new()),
            OpKind::DropTable { name, .. } => plain(on(name, AccessExclusive)),
            OpKind::AddColumn { table, column, .. } => {
                // A rewrite reads every row to write it again.
                let rewrite = column.identity.is_some()
                    || column.generated.as_ref().is_some_and(|g| g.stored)
                    || column
                        .default
                        .as_deref()
                        .is_some_and(|d| !constant_default(d));
                Locks {
                    tables: on(table, AccessExclusive),
                    rewrite,
                    scan: rewrite,
                }
            }
            OpKind::DropColumn { table, .. } => plain(on(table, AccessExclusive)),
            // A virtual column is copied into a plain one: every row read
            // and written, with no new storage.
            OpKind::DropExpression { table, column, .. } => Locks {
                tables: on(table, AccessExclusive),
                rewrite: false,
                scan: column.generated.as_ref().is_some_and(|g| !g.stored),
            },
            // A stored column is computed again for every row.
            OpKind::SetExpression { table, to, .. } => {
                let stored = to.generated.as_ref().is_some_and(|g| g.stored);
                Locks {
                    tables: on(table, AccessExclusive),
                    rewrite: stored,
                    scan: stored,
                }
            }
            OpKind::SetType {
                table,
                from,
                to,
                generated,
                linked,
                ..
            } => {
                let mut tables = on(table, AccessExclusive);
                for other in linked {
                    if other != table && !tables.iter().any(|(t, _)| t == other) {
                        tables.push((other.clone(), AccessExclusive));
                    }
                }
                Locks {
                    tables,
                    rewrite: !relabels(from, to)
                        || generated
                            .iter()
                            .any(|(_, _, a)| a.generated.as_ref().is_some_and(|g| g.stored)),
                    scan: true,
                }
            }
            OpKind::SetNotNull { table, to, .. } => Locks {
                tables: on(table, AccessExclusive),
                rewrite: false,
                scan: *to,
            },
            OpKind::ValidateNotNull { table, .. } => Locks {
                tables: on(table, AccessExclusive),
                rewrite: false,
                scan: true,
            },
            OpKind::InvalidateNotNull { table, .. } => plain(on(table, AccessExclusive)),
            OpKind::SetDefault { table, .. } => plain(on(table, AccessExclusive)),
            OpKind::AddIdentity { table, .. }
            | OpKind::ReplaceDefaultWithIdentity(IdentitySwap { table, .. })
            | OpKind::ReplaceIdentityWithDefault(IdentitySwap { table, .. }) => Locks {
                tables: on(table, AccessExclusive),
                rewrite: false,
                scan: true,
            },
            OpKind::DropIdentity { table, .. } | OpKind::SetIdentity { table, .. } => {
                plain(on(table, AccessExclusive))
            }
            OpKind::AddPrimaryKey { table, .. } => Locks {
                tables: on(table, AccessExclusive),
                rewrite: false,
                scan: true,
            },
            OpKind::DropPrimaryKey { table, .. } => plain(on(table, AccessExclusive)),
            // Only the comment: COMMENT ON CONSTRAINT, which reads its table.
            OpKind::ChangePrimaryKey { table, from, to }
                if from.name == to.name
                    && from.columns == to.columns
                    && from.deferrable == to.deferrable
                    && from.deferred == to.deferred =>
            {
                plain(on(table, AccessShare))
            }
            OpKind::ChangePrimaryKey { table, from, to } => Locks {
                tables: on(table, AccessExclusive),
                rewrite: false,
                scan: from.columns != to.columns
                    || from.deferrable != to.deferrable
                    || from.deferred != to.deferred,
            },
            OpKind::AddConstraint {
                table, constraint, ..
            } => match references(constraint) {
                Some(target) => Locks {
                    tables: both(table, &target, ShareRowExclusive, ShareRowExclusive),
                    rewrite: false,
                    scan: constraint.validated,
                },
                None => Locks {
                    tables: on(table, AccessExclusive),
                    rewrite: false,
                    scan: constraint.validated,
                },
            },
            OpKind::DropConstraint {
                table, constraint, ..
            } => match references(constraint) {
                // Dropping a foreign key drops its triggers on both tables.
                Some(target) => plain(both(table, &target, AccessExclusive, AccessExclusive)),
                None => plain(on(table, AccessExclusive)),
            },
            OpKind::ValidateConstraint {
                table, constraint, ..
            } => Locks {
                tables: match references(constraint) {
                    Some(target) => both(table, &target, ShareUpdateExclusive, RowShare),
                    None => on(table, ShareUpdateExclusive),
                },
                rewrite: false,
                scan: true,
            },
            OpKind::InvalidateConstraint {
                table, constraint, ..
            } => plain(match references(constraint) {
                Some(target) => both(table, &target, AccessExclusive, AccessExclusive),
                None => on(table, AccessExclusive),
            }),
            OpKind::CreateIndex { table, .. } => Locks {
                tables: on(table, Share),
                rewrite: false,
                scan: true,
            },
            OpKind::DropIndex { table, .. } => plain(on(table, AccessExclusive)),
            OpKind::SetTableOptions { table, .. } => plain(on(table, ShareUpdateExclusive)),
            OpKind::SetRowSecurity { table, .. } => plain(on(table, AccessExclusive)),
            OpKind::RenameTable { from: table, .. } | OpKind::RenameColumn { table, .. } => {
                plain(on(table, AccessExclusive))
            }
            // Renaming an index or a sequence locks it, not its table.
            OpKind::RenameObject { table, what, .. } => match what {
                Renamed::Constraint => plain(on(table, AccessExclusive)),
                Renamed::Index | Renamed::Sequence => plain(Vec::new()),
            },
            OpKind::SetComment { target, .. } => match target {
                CommentTarget::Schema(_) => plain(Vec::new()),
                CommentTarget::Table(t) | CommentTarget::Column(t, _) => {
                    plain(on(t, ShareUpdateExclusive))
                }
                // A comment on a constraint reads its table to find it.
                CommentTarget::Constraint(t, _) => plain(on(t, AccessShare)),
                // A comment on an index locks the index, not its table.
                CommentTarget::Index(..) => plain(Vec::new()),
            },
            // `ALTER SEQUENCE` locks the sequence alone.
            OpKind::SetSequence { .. } => plain(Vec::new()),
            // `DROP TRIGGER`, `DROP POLICY` and `DROP RULE` take `ACCESS
            // EXCLUSIVE` on the table, as the drop that follows does, and so
            // does `CREATE POLICY` after the table is made again.
            // Nothing to drop first, so nothing runs and nothing is locked.
            OpKind::Attached {
                items,
                restores: false,
                ..
            } if items.iter().all(|i| i.drop.is_none()) => plain(Vec::new()),
            OpKind::Attached { table, .. } => plain(on(table, AccessExclusive)),
        }
    }

    fn data_effect(&self) -> DataEffect {
        match self {
            OpKind::DropTable { .. } => DataEffect::Lossy,
            OpKind::DropColumn { column, .. } if column.generated.is_none() => DataEffect::Lossy,
            // A plain column's values are replaced by computed ones.
            OpKind::SetExpression { from, .. } if from.generated.is_none() => DataEffect::Lossy,
            OpKind::SetType { from, to, .. } if !widens(from, to) => DataEffect::Lossy,
            // drop_identity is none: it keeps every value, and its inverse
            // starts the identity from the next value read on the database
            // it ran on, which migrate records for an up and rollback for a
            // down, so no key it gave is given again either way (R-1132).
            _ => DataEffect::None,
        }
    }

    /// A boolean SQL expression, read under an empty `search_path`, that's
    /// true when this op is in place.
    fn done(&self) -> String {
        let exists = |from: String| format!("EXISTS (SELECT 1 FROM {from})");
        let column_has = |table: &QualifiedName, column: &str, cond: &str| {
            exists(format!("{} AND {cond}", attribute(table, column)))
        };
        let default_is = |table: &QualifiedName, column: &str, d: &Option<String>| {
            format!(
                "(SELECT pg_get_expr(ad.adbin, ad.adrelid) FROM pg_attrdef ad \
                 JOIN pg_attribute a ON a.attrelid = ad.adrelid AND a.attnum = ad.adnum \
                 WHERE ad.adrelid = to_regclass({}) AND a.attname = {}) IS NOT DISTINCT FROM {}",
                literal(&qualified(table)),
                literal(column),
                literal_opt(d.as_deref())
            )
        };
        let identity_is = |table: &QualifiedName, column: &str, identity: Option<&Identity>| {
            let kind = match identity {
                None => "''",
                Some(i) if i.always => "'a'",
                Some(_) => "'d'",
            };
            column_has(table, column, &format!("a.attidentity = {kind}"))
        };
        let constraint_is = |table: &QualifiedName, name: &str, def: Option<&str>| match def {
            Some(def) => exists(format!(
                "{} AND pg_get_constraintdef(k.oid) = {}",
                constraint_row(table, name),
                literal(def)
            )),
            None => format!("NOT {}", exists(constraint_row(table, name))),
        };
        let table_exists =
            |t: &QualifiedName| format!("to_regclass({}) IS NOT NULL", literal(&qualified(t)));
        match self {
            OpKind::CreateSchema { name, .. } => {
                exists(format!("pg_namespace WHERE nspname = {}", literal(name)))
            }
            OpKind::DropSchema { name, .. } => format!(
                "NOT {}",
                exists(format!("pg_namespace WHERE nspname = {}", literal(name)))
            ),
            OpKind::CreateExtension { name, schema }
            | OpKind::SetExtensionSchema {
                name, to: schema, ..
            } => exists(format!(
                "pg_extension e JOIN pg_namespace n ON n.oid = e.extnamespace \
                 WHERE e.extname = {} AND n.nspname = {}",
                literal(name),
                literal(schema)
            )),
            OpKind::DropExtension { name, .. } => format!(
                "NOT {}",
                exists(format!("pg_extension WHERE extname = {}", literal(name)))
            ),
            OpKind::CreateTable { name, .. } => table_exists(name),
            OpKind::DropTable { name, .. } => format!("NOT ({})", table_exists(name)),
            OpKind::AddColumn { table, name, .. } => exists(attribute(table, name)),
            OpKind::DropColumn { table, name, .. } => {
                format!("NOT {}", exists(attribute(table, name)))
            }
            OpKind::DropExpression { table, name, .. } => {
                column_has(table, name, "a.attgenerated = ''")
            }
            OpKind::SetExpression {
                table, name, to, ..
            } => {
                let g = to
                    .generated
                    .as_ref()
                    .expect("set_expression's column is generated");
                column_has(
                    table,
                    name,
                    &format!(
                        "a.attgenerated = {} AND EXISTS (SELECT 1 FROM pg_attrdef ad \
                         WHERE ad.adrelid = a.attrelid AND ad.adnum = a.attnum \
                         AND pg_get_expr(ad.adbin, ad.adrelid) = {})",
                        if g.stored { "'s'" } else { "'v'" },
                        literal(&g.expression)
                    ),
                )
            }
            OpKind::SetType {
                table, column, to, ..
            } => column_has(
                table,
                column,
                &format!(
                    "format_type(a.atttypid, a.atttypmod) = {} AND a.attcollation = {}",
                    literal(&to.type_name),
                    match &to.collation {
                        Some(c) => format!("{}::regcollation", literal(c)),
                        None => "(SELECT t.typcollation FROM pg_type t WHERE t.oid = a.atttypid)"
                            .to_owned(),
                    }
                ),
            ),
            OpKind::SetNotNull {
                table, column, to, ..
            } => column_has(table, column, &format!("a.attnotnull = {to}")),
            // Postgres 18's NOT NULL rows: none before 18, so a validated
            // column reads as validated on every version.
            OpKind::ValidateNotNull { table, column } => column_has(
                table,
                column,
                &format!("a.attnotnull AND NOT {}", invalid_not_null()),
            ),
            OpKind::InvalidateNotNull { table, column } => {
                column_has(table, column, &invalid_not_null())
            }
            OpKind::SetDefault {
                table, column, to, ..
            } => default_is(table, column, to),
            OpKind::AddIdentity {
                table,
                column,
                identity,
                ..
            } => identity_is(table, column, Some(identity)),
            OpKind::SetIdentity {
                table, column, to, ..
            } => format!(
                "{} AND EXISTS (SELECT 1 FROM pg_sequence s JOIN pg_depend d ON d.objid = s.seqrelid \
                 AND d.classid = 'pg_class'::regclass AND d.deptype = 'i' \
                 JOIN pg_attribute a ON a.attrelid = d.refobjid AND a.attnum = d.refobjsubid \
                 WHERE a.attrelid = to_regclass({}) AND a.attname = {} AND s.seqincrement = {} \
                 AND s.seqmin = {} AND s.seqmax = {} AND s.seqstart = {} AND s.seqcache = {} \
                 AND s.seqcycle = {})",
                identity_is(table, column, Some(to)),
                literal(&qualified(table)),
                literal(column),
                to.options.increment,
                to.options.min,
                to.options.max,
                to.options.start,
                to.options.cache,
                to.options.cycle
            ),
            OpKind::DropIdentity { table, column, .. } => identity_is(table, column, None),
            OpKind::ReplaceDefaultWithIdentity(s) => {
                identity_is(&s.table, &s.column, Some(&s.identity))
            }
            OpKind::ReplaceIdentityWithDefault(s) => format!(
                "{} AND {}",
                identity_is(&s.table, &s.column, None),
                default_is(&s.table, &s.column, &Some(s.default.clone()))
            ),
            OpKind::AddPrimaryKey { table, key } => {
                constraint_is(table, &key.name, Some(&key.definition))
            }
            OpKind::DropPrimaryKey { table, key } => constraint_is(table, &key.name, None),
            OpKind::ChangePrimaryKey { table, to, .. } => format!(
                "{} AND {} IS NOT DISTINCT FROM {}",
                constraint_is(table, &to.name, Some(&to.definition)),
                comment_expr(&CommentTarget::Constraint(table.clone(), to.name.clone())),
                literal_opt(to.comment.as_deref())
            ),
            OpKind::AddConstraint {
                table,
                name,
                constraint,
            } => constraint_is(table, name, Some(&constraint.definition)),
            OpKind::DropConstraint { table, name, .. } => constraint_is(table, name, None),
            OpKind::ValidateConstraint { table, name, .. } => exists(format!(
                "{} AND k.convalidated",
                constraint_row(table, name)
            )),
            OpKind::InvalidateConstraint { table, name, .. } => exists(format!(
                "{} AND NOT k.convalidated",
                constraint_row(table, name)
            )),
            OpKind::CreateIndex { table, name, .. } => format!(
                "to_regclass({}) IS NOT NULL",
                literal(&format!("{}.{}", quote(&table.schema), quote(name)))
            ),
            OpKind::DropIndex { table, name, .. } => format!(
                "to_regclass({}) IS NULL",
                literal(&format!("{}.{}", quote(&table.schema), quote(name)))
            ),
            OpKind::SetTableOptions { table, to, .. } => {
                let mut sorted = to.clone();
                sorted.sort();
                format!(
                    "(SELECT coalesce(array(SELECT o FROM unnest(c.reloptions) o ORDER BY o), \
                     '{{}}') FROM pg_class c WHERE c.oid = to_regclass({})) = {}::text[]",
                    literal(&qualified(table)),
                    literal(&format!(
                        "{{{}}}",
                        sorted
                            .iter()
                            .map(|o| format!(
                                "\"{}\"",
                                o.replace('\\', "\\\\").replace('"', "\\\"")
                            ))
                            .collect::<Vec<_>>()
                            .join(",")
                    ))
                )
            }
            OpKind::SetRowSecurity { table, to, .. } => exists(format!(
                "pg_class c WHERE c.oid = to_regclass({}) AND c.relrowsecurity = {} \
                 AND c.relforcerowsecurity = {}",
                literal(&qualified(table)),
                to.0,
                to.1
            )),
            OpKind::RenameTable { from, to, .. } => format!(
                "to_regclass({}) IS NULL AND to_regclass({}) IS NOT NULL",
                literal(&qualified(from)),
                literal(&qualified(&QualifiedName::new(
                    from.schema.clone(),
                    to.clone()
                )))
            ),
            OpKind::RenameObject {
                table,
                what,
                from,
                to,
                ..
            } => match what {
                Renamed::Constraint => format!(
                    "NOT {} AND {}",
                    exists(constraint_row(table, from)),
                    exists(constraint_row(table, to))
                ),
                Renamed::Index | Renamed::Sequence => format!(
                    "to_regclass({}) IS NULL AND to_regclass({}) IS NOT NULL",
                    literal(&qualified(&QualifiedName::new(
                        table.schema.clone(),
                        from.clone()
                    ))),
                    literal(&qualified(&QualifiedName::new(
                        table.schema.clone(),
                        to.clone()
                    )))
                ),
            },
            OpKind::RenameColumn {
                table, from, to, ..
            } => format!(
                "NOT {} AND {}",
                exists(attribute(table, from)),
                exists(attribute(table, to))
            ),
            OpKind::SetComment { target, to, .. } => format!(
                "{} IS NOT DISTINCT FROM {}",
                comment_expr(target),
                literal_opt(to.as_deref())
            ),
            OpKind::SetSequence { sequence, to, .. } => format!(
                "EXISTS (SELECT 1 FROM pg_sequence s WHERE s.seqrelid = to_regclass({}) \
                 AND format_type(s.seqtypid, NULL) = {} AND s.seqincrement = {} \
                 AND s.seqmin = {} AND s.seqmax = {} AND s.seqstart = {} AND s.seqcache = {} \
                 AND s.seqcycle = {})",
                literal(&qualified(sequence)),
                literal(&to.type_name),
                to.increment,
                to.min,
                to.max,
                to.start,
                to.cache,
                to.cycle
            ),
            OpKind::Attached {
                table,
                items,
                restores,
                ..
            } => {
                // What has a name of its own in the catalog: there after a
                // restore, gone after the drop. Grants and publications are
                // read as done with the rest.
                let rel = literal(&qualified(table));
                let named: Vec<String> = items
                    .iter()
                    .filter_map(|i| {
                        let n = literal(&i.name);
                        match i.kind.as_str() {
                            "trigger" => Some(format!(
                                "EXISTS (SELECT 1 FROM pg_trigger WHERE tgrelid = to_regclass({rel}) \
                                 AND tgname = {n})"
                            )),
                            "policy" => Some(format!(
                                "EXISTS (SELECT 1 FROM pg_policy WHERE polrelid = to_regclass({rel}) \
                                 AND polname = {n})"
                            )),
                            "rule" => Some(format!(
                                "EXISTS (SELECT 1 FROM pg_rewrite WHERE ev_class = to_regclass({rel}) \
                                 AND rulename = {n})"
                            )),
                            "statistics" => Some(format!("EXISTS \
                                 (SELECT 1 FROM pg_statistic_ext x JOIN pg_namespace s ON s.oid = \
                                 x.stxnamespace WHERE format('%I.%I', s.nspname, x.stxname) = {n})")),
                            _ => None,
                        }
                    })
                    .collect();
                match (restores, named.is_empty()) {
                    (true, true) => table_exists(table),
                    (true, false) => format!("{} AND {}", table_exists(table), named.join(" AND ")),
                    (false, true) => "true".to_owned(),
                    (false, false) => format!(
                        "NOT {} OR NOT ({})",
                        table_exists(table),
                        named.join(" OR ")
                    ),
                }
            }
        }
    }

    fn preflight(&self) -> Vec<Preflight> {
        match self {
            // As the down of a forward replace_identity_with_default it only
            // puts back the identity the up took off, so on Postgres 15 and
            // 16 it leaves a partitioned table's partitions as they were
            // before the up (S30-26, by S30-20's rule).
            OpKind::ReplaceDefaultWithIdentity(s) if s.restores => {
                vec![owned_sequence_check(s)]
            }
            OpKind::ReplaceDefaultWithIdentity(s) => vec![
                partitioned_check(&s.table, &s.column),
                owned_sequence_check(s),
            ],
            OpKind::ReplaceIdentityWithDefault(s) => {
                vec![identity_sequence_check(&s.table, &s.column)]
            }
            OpKind::DropIdentity { table, column, .. } => {
                vec![identity_sequence_check(table, column)]
            }
            // As drop_identity's inverse it only puts back the identity the
            // up took off, so on Postgres 15 and 16 it leaves a partitioned
            // table's partitions as they were before the up (S30-20).
            OpKind::AddIdentity {
                table,
                column,
                stored: false,
                ..
            } => vec![partitioned_check(table, column)],
            OpKind::DropColumn { table, name, .. } => vec![dropped_sequences_check(
                table,
                Some(name),
                format!(
                    "column {}.{} can't be dropped",
                    qualified(table),
                    quote(name)
                ),
                "Give each dependent a sequence or default of its own in an earlier migration, \
                 or keep the column.",
            )],
            OpKind::DropTable { name, .. } => vec![dropped_sequences_check(
                name,
                None,
                format!("table {} can't be dropped", qualified(name)),
                "Give each dependent a sequence or default of its own in an earlier migration, \
                 or keep the table.",
            )],
            _ => Vec::new(),
        }
    }
}

/// The table a foreign key references, read from its definition, as
/// `pg_get_constraintdef` prints it under an empty `search_path`:
/// `FOREIGN KEY (a) REFERENCES s.t(id) ...`.
pub(crate) fn references(constraint: &Constraint) -> Option<QualifiedName> {
    if constraint.kind != ConstraintKind::ForeignKey {
        return None;
    }
    let rest = constraint.definition.split_once(" REFERENCES ")?.1;
    let (schema, rest) = identifier(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (name, _) = identifier(rest)?;
    Some(QualifiedName::new(schema, name))
}

/// One identifier at the start of `text`, as Postgres prints it: quoted,
/// with `""` for a `"`, or bare; and what follows it.
pub(crate) fn identifier(text: &str) -> Option<(String, &str)> {
    if let Some(rest) = text.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.char_indices();
        while let Some((i, c)) = chars.next() {
            if c == '"' {
                if rest[i + 1..].starts_with('"') {
                    out.push('"');
                    chars.next();
                } else {
                    return Some((out, &rest[i + 1..]));
                }
            } else {
                out.push(c);
            }
        }
        None
    } else {
        let end = text
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
            .unwrap_or(text.len());
        (end > 0).then(|| (text[..end].to_owned(), &text[end..]))
    }
}

fn both(
    table: &QualifiedName,
    target: &QualifiedName,
    on_table: LockLevel,
    on_target: LockLevel,
) -> Vec<(QualifiedName, LockLevel)> {
    if table == target {
        vec![(table.clone(), on_table.max(on_target))]
    } else {
        vec![(table.clone(), on_table), (target.clone(), on_target)]
    }
}

/// The SQL that finds the sequence `table`'s `column` owns, `deptype = 'a'`
/// or `'i'`, as `oid`, `qname` and `inc` in a `SELECT ... INTO`.
fn column_sequence(deptype: char) -> String {
    format!(
        "SELECT c.oid, format('%I.%I', n.nspname, c.relname), s.seqincrement \
           FROM pg_depend d JOIN pg_class c ON c.oid = d.objid AND c.relkind = 'S' \
           JOIN pg_namespace n ON n.oid = c.relnamespace \
           JOIN pg_sequence s ON s.seqrelid = c.oid \
          WHERE d.classid = 'pg_class'::regclass AND d.refclassid = 'pg_class'::regclass \
            AND d.refobjid = tbl AND d.refobjsubid = num AND d.deptype = '{deptype}'"
    )
}

/// The statements, in a `DO` block's body, that give `target_seq` the
/// privileges `acl` holds and the comment `note`, both read before.
const COPY_GRANTS: &str = "\
  IF acl IS NOT NULL THEN
    EXECUTE format('REVOKE ALL ON SEQUENCE %s FROM PUBLIC', target_seq);
    EXECUTE format('REVOKE ALL ON SEQUENCE %s FROM %I', target_seq,
      (SELECT r.rolname FROM pg_class c JOIN pg_roles r ON r.oid = c.relowner WHERE c.oid = target_oid));
    FOR g IN SELECT a.privilege_type, a.is_grantable,
                    CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE quote_ident(r.rolname) END AS who
               FROM aclexplode(acl) a LEFT JOIN pg_roles r ON r.oid = a.grantee
    LOOP
      EXECUTE format('GRANT %s ON SEQUENCE %s TO %s%s', g.privilege_type, target_seq, g.who,
        CASE WHEN g.is_grantable THEN ' WITH GRANT OPTION' ELSE '' END);
    END LOOP;
  END IF;
  IF note IS NOT NULL THEN
    EXECUTE format('COMMENT ON SEQUENCE %s IS %L', target_seq, note);
  END IF;
";

/// The declarations every `DO` block of R-1199's op and its inverse uses.
fn do_header(table: &QualifiedName, column: &str) -> String {
    format!(
        "DO $morm$
DECLARE
  tbl constant regclass := {};
  col constant name := {};
  num smallint;
  seq record;
  g record;
  target numeric;
  nxt numeric;
  hi numeric;
  owned oid;
  owned_seq text;
  ident oid;
  ident_seq text;
  ident_inc bigint;
  acl aclitem[];
  note text;
  kept jsonb;
  owner name;
  target_seq text;
  target_oid oid;
BEGIN
  SELECT a.attnum INTO STRICT num FROM pg_attribute a
   WHERE a.attrelid = tbl AND a.attname = col AND NOT a.attisdropped;
",
        regclass(table),
        literal(column)
    )
}

/// Which way a sequence with increment `inc` runs, for comparing values in
/// it (R-1132, R-1199): the aggregate that gives a column's furthest value
/// along it, the function that picks the further of two values, the
/// operator that holds when its left side is further along, and its bound.
struct Direction {
    furthest: &'static str,
    further: &'static str,
    ahead: &'static str,
    bound: &'static str,
    step: i8,
}

fn direction(inc: i64) -> Direction {
    if inc < 0 {
        Direction {
            furthest: "min",
            further: "least",
            ahead: "<",
            bound: "seqmin",
            step: -1,
        }
    } else {
        Direction {
            furthest: "max",
            further: "greatest",
            ahead: ">",
            bound: "seqmax",
            step: 1,
        }
    }
}

/// R-1132: identity on a column with no default, its sequence set past the
/// column's highest value, or its lowest for a negative increment, in the
/// same transaction, under the lock `ADD GENERATED` takes; on an empty
/// table it stays at its start. It first reads the next value, privileges
/// and comment a `drop_identity` on the column read, from its setting,
/// when the command running it gave them ([`Op::given_value`]): as
/// `drop_identity`'s inverse (`stored`), refusing, with nothing changed,
/// when no value was given; from the diff, `rollback`'s record, given by
/// `migrate`, or nothing. Given [`StoredValue::EMPTY`], recorded when the
/// table or column was dropped or made since, either form runs as from
/// nothing (S30-28). It starts the identity from that value when it's
/// further along, and gives the identity's new sequence those privileges
/// and that comment; a value given in hand (`next`) is given to that
/// setting first.
fn add_identity_sql(
    table: &QualifiedName,
    column: &str,
    identity: &Identity,
    stored: bool,
    next: Option<&str>,
) -> Vec<String> {
    let d = direction(identity.options.increment);
    let setting = stored_setting(table, column);
    let mut out = Vec::new();
    if let Some(v) = next {
        out.push(give_sql(&setting, v));
    }
    let mut body = do_header(table, column);
    let _ = write!(
        body,
        "  -- The next value, privileges and comment a drop_identity on this column
  -- read, which the command running this op gives from its ledger.
  kept := nullif(current_setting({}, true), '')::jsonb;
  nxt := (kept->>'next')::numeric;
",
        literal(&setting)
    );
    if stored {
        let _ = write!(
            body,
            "  IF kept IS NULL THEN
    RAISE EXCEPTION 'the next value drop_identity read for %.% isn''t given in the setting %', tbl, col, {set}
      USING HINT = 'run this down through morm-admin mgr rollback, which gives it from the ledger';
  END IF;
",
            set = literal(&setting)
        );
    }
    let _ = write!(
        body,
        "  EXECUTE format('ALTER TABLE %s ALTER COLUMN %I ADD {}', tbl, col);
  {} INTO STRICT ident, ident_seq, ident_inc;
  EXECUTE format('SELECT {furthest}(%I)::numeric FROM %s', col, tbl) INTO hi;
  -- The stored next value, when it's further along than the value after
  -- the column's furthest. Past the sequence's bound, the sequence is left
  -- used up, as the dropped one was.
  IF nxt IS NOT NULL AND (hi IS NULL OR nxt {ahead} hi + ident_inc) THEN
    SELECT s.{bound} INTO STRICT target FROM pg_sequence s WHERE s.seqrelid = ident;
    IF nxt {ahead} target THEN
      PERFORM setval(ident, target::bigint, true);
    ELSE
      PERFORM setval(ident, nxt::bigint, false);
    END IF;
  ELSIF hi IS NOT NULL THEN
    PERFORM setval(ident, hi::bigint, true);
  END IF;
",
        identity_sql(identity).replace('\'', "''"),
        column_sequence('i'),
        furthest = d.furthest,
        ahead = d.ahead,
        bound = d.bound,
    );
    body.push_str(RESTORE_GRANTS);
    body.push_str("END\n$morm$");
    out.push(body);
    out
}

/// The statements, in `drop_identity`'s inverse's `DO` block, that give
/// the identity's new sequence the privileges and comment `kept` holds, as
/// [`COPY_GRANTS`] does for R-1199's op: with `grants` an array, the
/// owner's default ones are revoked and each one held is granted again; a
/// grant to a role that no longer exists refuses the down, naming the role,
/// so its transaction changes nothing until the role is created again.
const RESTORE_GRANTS: &str = "\
  -- The dropped sequence's privileges and comment, on the new one.
  IF jsonb_typeof(kept->'grants') = 'array' THEN
    EXECUTE format('REVOKE ALL ON SEQUENCE %s FROM PUBLIC', ident_seq);
    EXECUTE format('REVOKE ALL ON SEQUENCE %s FROM %I', ident_seq,
      (SELECT r.rolname FROM pg_class c JOIN pg_roles r ON r.oid = c.relowner WHERE c.oid = ident));
    FOR g IN SELECT x->>'privilege' AS privilege, coalesce((x->>'grantable')::boolean, false) AS grantable,
                    x->>'grantee' AS grantee
               FROM jsonb_array_elements(kept->'grants') x
    LOOP
      IF g.privilege IS NULL OR g.privilege NOT IN ('SELECT', 'UPDATE', 'USAGE') THEN
        RAISE EXCEPTION 'the stored privilege % on %.%''s sequence isn''t a sequence privilege', g.privilege, tbl, col;
      END IF;
      IF g.grantee IS NOT NULL AND to_regrole(quote_ident(g.grantee)) IS NULL THEN
        RAISE EXCEPTION 'role % held % on the identity sequence of %.% and no longer exists',
          g.grantee, g.privilege, tbl, col
          USING HINT = 'create the role again, then run this down again';
      END IF;
      EXECUTE format('GRANT %s ON SEQUENCE %s TO %s%s', g.privilege, ident_seq,
        coalesce(quote_ident(g.grantee), 'PUBLIC'),
        CASE WHEN g.grantable THEN ' WITH GRANT OPTION' ELSE '' END);
    END LOOP;
  END IF;
  IF kept->>'note' IS NOT NULL THEN
    EXECUTE format('COMMENT ON SEQUENCE %s IS %L', ident_seq, kept->>'note');
  END IF;
";

/// R-1132: `DROP IDENTITY`, after taking its sequence's lock with a
/// same-value `ALTER SEQUENCE`, so no `nextval` runs in between, and
/// reading its next value, privileges (`grants`: `null` for the default
/// ones, else each grant, `grantee` `null` for `PUBLIC`) and comment into
/// the setting its inverse reads, as one JSON object's text, local to the
/// transaction, where [`StoredValue::read`] finds it.
fn drop_identity_sql(table: &QualifiedName, column: &str) -> Vec<String> {
    let mut body = do_header(table, column);
    let _ = write!(
        body,
        "  {} INTO STRICT ident, ident_seq, ident_inc;
  EXECUTE format('ALTER SEQUENCE %s INCREMENT BY %s', ident_seq, ident_inc);
  EXECUTE format('SELECT CASE WHEN is_called THEN last_value::numeric + %s ELSE last_value::numeric END FROM %s',
    ident_inc, ident_seq) INTO nxt;
  SELECT c.relacl, obj_description(c.oid, 'pg_class') INTO acl, note
    FROM pg_class c WHERE c.oid = ident;
  PERFORM set_config({}, jsonb_build_object(
    'next', nxt,
    'grants', CASE WHEN acl IS NULL THEN NULL ELSE coalesce(
      (SELECT jsonb_agg(jsonb_build_object('privilege', a.privilege_type, 'grantable', a.is_grantable,
                'grantee', r.rolname) ORDER BY r.rolname NULLS FIRST, a.privilege_type)
         FROM aclexplode(acl) a LEFT JOIN pg_roles r ON r.oid = a.grantee
        WHERE a.grantee = 0 OR r.oid IS NOT NULL),
      '[]'::jsonb) END,
    'note', note)::text, true);
  EXECUTE format('ALTER TABLE %s ALTER COLUMN %I DROP IDENTITY', tbl, col);
END
$morm$",
        column_sequence('i'),
        literal(&stored_setting(table, column))
    );
    vec![body]
}

/// R-1199's op: identity added to a column with a default, in one
/// transaction, under the table's `ACCESS EXCLUSIVE` lock, taken first.
fn replace_default_sql(s: &IdentitySwap) -> Vec<String> {
    let mut body = do_header(&s.table, &s.column);
    let kind = if s.identity.always {
        "ALWAYS"
    } else {
        "BY DEFAULT"
    };
    // Compared in the identity's increment's direction.
    let Direction {
        furthest, further, ..
    } = direction(s.identity.options.increment);
    let _ = write!(
        body,
        "  -- Each sequence the default calls: its lock, by a same-value ALTER
  -- SEQUENCE, since LOCK TABLE refuses a sequence, then its next value.
  FOR seq IN
    SELECT DISTINCT c.oid, format('%I.%I', n.nspname, c.relname) AS qname, sq.seqincrement AS inc
      FROM pg_attrdef ad
      JOIN pg_depend d ON d.classid = 'pg_attrdef'::regclass AND d.objid = ad.oid
       AND d.refclassid = 'pg_class'::regclass
      JOIN pg_class c ON c.oid = d.refobjid AND c.relkind = 'S'
      JOIN pg_namespace n ON n.oid = c.relnamespace
      JOIN pg_sequence sq ON sq.seqrelid = c.oid
     WHERE ad.adrelid = tbl AND ad.adnum = num
     ORDER BY 2
  LOOP
    EXECUTE format('ALTER SEQUENCE %s INCREMENT BY %s', seq.qname, seq.inc);
    EXECUTE format('SELECT CASE WHEN is_called THEN last_value::numeric + %s ELSE last_value::numeric END FROM %s',
      seq.inc, seq.qname) INTO nxt;
    target := {further}(target, nxt);
  END LOOP;
  -- The sequence the column owns, as serial makes one, with its
  -- privileges and comment.
  SELECT c.oid, format('%I.%I', n.nspname, c.relname), c.relacl, obj_description(c.oid, 'pg_class')
    INTO owned, owned_seq, acl, note
    FROM pg_depend d JOIN pg_class c ON c.oid = d.objid AND c.relkind = 'S'
    JOIN pg_namespace n ON n.oid = c.relnamespace
   WHERE d.classid = 'pg_class'::regclass AND d.refclassid = 'pg_class'::regclass
     AND d.refobjid = tbl AND d.refobjsubid = num AND d.deptype = 'a';
  EXECUTE format('ALTER TABLE %s ALTER COLUMN %I DROP DEFAULT', tbl, col);
  IF owned IS NOT NULL THEN
    EXECUTE format('DROP SEQUENCE %s', owned_seq);
  END IF;
  EXECUTE format('ALTER TABLE %s ALTER COLUMN %I ADD GENERATED {kind} AS IDENTITY (%s{})', tbl, col,
    CASE WHEN owned IS NOT NULL THEN 'SEQUENCE NAME ' || owned_seq || ' ' ELSE '' END);
  -- The identity's own sequence, found through pg_depend.
  {} INTO STRICT ident, ident_seq, ident_inc;
  EXECUTE format('SELECT {furthest}(%I)::numeric FROM %s', col, tbl) INTO hi;
  IF hi IS NOT NULL THEN
    target := {further}(target, hi + ident_inc);
  END IF;
  IF target IS NOT NULL THEN
    PERFORM setval(ident, target::bigint, false);
  END IF;
  IF owned IS NOT NULL THEN
    target_seq := ident_seq;
    target_oid := ident;
{COPY_GRANTS}  END IF;
END
$morm$",
        sequence_options(&s.identity.options),
        column_sequence('i')
    );
    vec![
        format!(
            "LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            qualified(&s.table)
        ),
        body,
    ]
}

/// R-1199's inverse: the identity dropped, the sequence the column owned
/// rebuilt from the schema's definition, under its name, with the
/// identity's sequence's position, owner, privileges and comment, and the
/// default put back; a sequence the default calls that the column doesn't
/// own is moved forward only when it's behind.
fn restore_default_sql(s: &IdentitySwap) -> Vec<String> {
    let mut body = do_header(&s.table, &s.column);
    let create = match &s.owned {
        Some((name, sequence)) => format!(
            "CREATE SEQUENCE {} AS {} {}",
            qualified(name),
            sequence.options.type_name,
            sequence_options(&sequence.options)
        ),
        None => String::new(),
    };
    let owned_name = s
        .owned
        .as_ref()
        .map(|(n, _)| qualified(n))
        .unwrap_or_default();
    let owned_inc = s.owned.as_ref().map_or(1, |(_, q)| q.options.increment);
    // Compared in the direction of the sequence it sets: the rebuilt one's,
    // or else the identity's.
    let Direction {
        furthest,
        further,
        step,
        ..
    } = direction(match &s.owned {
        Some(_) => owned_inc,
        None => s.identity.options.increment,
    });
    let _ = write!(
        body,
        "  {} INTO STRICT ident, ident_seq, ident_inc;
  EXECUTE format('ALTER SEQUENCE %s INCREMENT BY %s', ident_seq, ident_inc);
  EXECUTE format('SELECT CASE WHEN is_called THEN last_value::numeric + %s ELSE last_value::numeric END FROM %s',
    ident_inc, ident_seq) INTO target;
  SELECT c.relacl, obj_description(c.oid, 'pg_class'), r.rolname INTO acl, note, owner
    FROM pg_class c JOIN pg_roles r ON r.oid = c.relowner WHERE c.oid = ident;
  EXECUTE format('ALTER TABLE %s ALTER COLUMN %I DROP IDENTITY', tbl, col);
  EXECUTE format('SELECT {furthest}(%I)::numeric FROM %s', col, tbl) INTO hi;
",
        column_sequence('i')
    );
    if s.owned.is_some() {
        let _ = write!(
            body,
            "  IF hi IS NOT NULL THEN
    target := {further}(target, hi + {owned_inc});
  END IF;
  EXECUTE {};
  target_seq := {};
  target_oid := to_regclass(target_seq);
  EXECUTE format('ALTER SEQUENCE %s OWNER TO %I', target_seq, owner);
  EXECUTE format('ALTER SEQUENCE %s OWNED BY %s.%I', target_seq, tbl, col);
{COPY_GRANTS}  PERFORM setval(target_oid, target::bigint, false);
",
            literal(&create),
            literal(&owned_name)
        );
    } else {
        let _ = write!(
            body,
            "  IF hi IS NOT NULL THEN
    target := {further}(target, hi + {step});
  END IF;
"
        );
    }
    let _ = write!(
        body,
        "  EXECUTE format('ALTER TABLE %s ALTER COLUMN %I SET DEFAULT %s', tbl, col, {});
  -- A sequence the default calls that the column doesn't own moves forward
  -- only when it's behind, in its own increment's direction.
  FOR seq IN
    SELECT DISTINCT c.oid, format('%I.%I', n.nspname, c.relname) AS qname, sq.seqincrement AS inc
      FROM pg_attrdef ad
      JOIN pg_depend d ON d.classid = 'pg_attrdef'::regclass AND d.objid = ad.oid
       AND d.refclassid = 'pg_class'::regclass
      JOIN pg_class c ON c.oid = d.refobjid AND c.relkind = 'S'
      JOIN pg_namespace n ON n.oid = c.relnamespace
      JOIN pg_sequence sq ON sq.seqrelid = c.oid
     WHERE ad.adrelid = tbl AND ad.adnum = num AND c.oid IS DISTINCT FROM target_oid
     ORDER BY 2
  LOOP
    EXECUTE format('ALTER SEQUENCE %s INCREMENT BY %s', seq.qname, seq.inc);
    EXECUTE format('SELECT CASE WHEN is_called THEN last_value::numeric + %s ELSE last_value::numeric END FROM %s',
      seq.inc, seq.qname) INTO nxt;
    IF (seq.inc > 0 AND nxt < target) OR (seq.inc < 0 AND nxt > target) THEN
      PERFORM setval(seq.oid, target::bigint, false);
    END IF;
  END LOOP;
END
$morm$",
        literal(&s.default)
    );
    vec![
        format!(
            "LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            qualified(&s.table)
        ),
        body,
    ]
}

/// R-1200: R-1199's op refused while anything depends on the sequence the
/// column owns other than that column's default on its table and on the
/// table's partitions.
fn owned_sequence_check(s: &IdentitySwap) -> Preflight {
    let table = literal(&qualified(&s.table));
    let column = literal(&s.column);
    Preflight {
        sql: format!(
            "WITH col AS (SELECT a.attrelid AS rel, a.attnum AS num FROM pg_attribute a \
               WHERE a.attrelid = to_regclass({table}) AND a.attname = {column} \
               AND NOT a.attisdropped), \
             seq AS (SELECT d.objid AS oid FROM pg_depend d, col \
               WHERE d.classid = 'pg_class'::regclass AND d.refclassid = 'pg_class'::regclass \
               AND d.refobjid = col.rel AND d.refobjsubid = col.num AND d.deptype = 'a'), \
             tree AS (SELECT col.rel AS rel FROM col UNION \
               SELECT p.relid FROM col, pg_partition_tree(col.rel) p) \
             SELECT seq.oid::regclass::text, \
               pg_describe_object(d.classid, d.objid, d.objsubid) \
             FROM seq JOIN pg_depend d ON d.refclassid = 'pg_class'::regclass \
               AND d.refobjid = seq.oid \
             WHERE NOT (d.classid = 'pg_attrdef'::regclass AND EXISTS ( \
               SELECT 1 FROM pg_attrdef ad JOIN pg_attribute a ON a.attrelid = ad.adrelid \
               AND a.attnum = ad.adnum WHERE ad.oid = d.objid AND a.attname = {column} \
               AND ad.adrelid IN (SELECT rel FROM tree))) \
             ORDER BY 2"
        ),
        subject: format!(
            "identity can't replace the default of column {}.{}",
            qualified(&s.table),
            quote(&s.column)
        ),
        advice: Cow::Borrowed(
            "Keep the default, or give each dependent a sequence or default of its own \
                 in an earlier migration.",
        ),
        reason: Reason::Sequence,
    }
}

/// R-1200: an op that drops identity refused while anything other than its
/// column depends on the identity's sequence.
fn identity_sequence_check(table: &QualifiedName, column: &str) -> Preflight {
    let t = literal(&qualified(table));
    let c = literal(column);
    Preflight {
        sql: format!(
            "WITH col AS (SELECT a.attrelid AS rel, a.attnum AS num FROM pg_attribute a \
               WHERE a.attrelid = to_regclass({t}) AND a.attname = {c} AND NOT a.attisdropped), \
             seq AS (SELECT d.objid AS oid FROM pg_depend d, col \
               WHERE d.classid = 'pg_class'::regclass AND d.refclassid = 'pg_class'::regclass \
               AND d.refobjid = col.rel AND d.refobjsubid = col.num AND d.deptype = 'i') \
             SELECT seq.oid::regclass::text, \
               pg_describe_object(d.classid, d.objid, d.objsubid) \
             FROM seq JOIN pg_depend d ON d.refclassid = 'pg_class'::regclass \
               AND d.refobjid = seq.oid ORDER BY 2"
        ),
        subject: format!(
            "identity can't be dropped from column {}.{}",
            qualified(table),
            quote(column)
        ),
        advice: Cow::Borrowed(
            "Give each dependent a sequence or default of its own in an earlier migration, \
                 or keep the identity.",
        ),
        reason: Reason::Sequence,
    }
}

/// How [`rebuild_sql`] replaces one column.
enum Replace<'a> {
    /// Dropped before the middle statement and added back after it, with
    /// this definition.
    Add(&'a Column),
    /// Copied into a plain column of this definition that takes its name,
    /// in place of the drop: a virtual column's `DROP EXPRESSION`.
    Copy(&'a Column),
}

/// A `DO` block that replaces each of `columns` around `middle`, a
/// statement run between the drops and the adds, carrying what a drop and
/// an add would lose: each column's privileges, statistics target,
/// options, storage and compression, and the extended statistics that name
/// any of them, with their statistics targets and comments. A security
/// label on a column isn't carried. Comments are the caller's.
fn rebuild_sql(table: &QualifiedName, columns: &[(&str, Replace<'_>)], middle: &str) -> String {
    let mut declare = String::new();
    let mut save = String::new();
    let mut replace = String::new();
    let mut add = String::new();
    let mut restore = String::new();
    let names = columns
        .iter()
        .map(|(n, _)| literal(n))
        .collect::<Vec<_>>()
        .join(", ");
    for (i, (name, how)) in columns.iter().enumerate() {
        let col = literal(name);
        let _ = write!(
            declare,
            "  acl_{i} aclitem[];\n  stat_{i} integer;\n  opts_{i} text[];\n  storage_{i} \"char\";\n  \
             comp_{i} \"char\";\n"
        );
        let _ = write!(
            save,
            "  SELECT a.attacl, a.attstattarget::integer, a.attoptions, a.attstorage, a.attcompression
    INTO acl_{i}, stat_{i}, opts_{i}, storage_{i}, comp_{i}
    FROM pg_attribute a WHERE a.attrelid = tbl AND a.attname = {col} AND NOT a.attisdropped;
"
        );
        match how {
            Replace::Add(after) => {
                let _ = writeln!(
                    replace,
                    "  EXECUTE format('ALTER TABLE %s DROP COLUMN %I', tbl, {col});"
                );
                let _ = writeln!(
                    add,
                    "  EXECUTE format('ALTER TABLE %s ADD COLUMN %s', tbl, {});",
                    literal(&column_sql(name, after))
                );
            }
            Replace::Copy(plain) => {
                let temporary = literal(&morm_core::names::fit_name(&format!("_morm_{name}")));
                let collate = plain
                    .collation
                    .as_ref()
                    .map(|c| format!(" COLLATE {c}"))
                    .unwrap_or_default();
                let _ = write!(
                    replace,
                    "  EXECUTE format('ALTER TABLE %s ADD COLUMN %I %s', tbl, {temporary}, {});
  EXECUTE format('UPDATE %s SET %I = %I', tbl, {temporary}, {col});
  EXECUTE format('ALTER TABLE %s DROP COLUMN %I', tbl, {col});
  EXECUTE format('ALTER TABLE %s RENAME COLUMN %I TO %I', tbl, {temporary}, {col});
",
                    literal(&format!("{}{collate}", plain.type_name))
                );
                if plain.not_null {
                    let _ = writeln!(
                        replace,
                        "  EXECUTE format('ALTER TABLE %s ALTER COLUMN %I SET NOT NULL', tbl, {col});"
                    );
                }
            }
        }
        let _ = write!(
            restore,
            "  IF stat_{i} IS NOT NULL AND stat_{i} >= 0 THEN
    EXECUTE format('ALTER TABLE %s ALTER COLUMN %I SET STATISTICS %s', tbl, {col}, stat_{i});
  END IF;
  IF opts_{i} IS NOT NULL THEN
    EXECUTE format('ALTER TABLE %s ALTER COLUMN %I SET (%s)', tbl, {col}, array_to_string(opts_{i}, ', '));
  END IF;
  SELECT a.attstorage INTO now_storage FROM pg_attribute a
   WHERE a.attrelid = tbl AND a.attname = {col} AND NOT a.attisdropped;
  IF now_storage IS DISTINCT FROM storage_{i} THEN
    EXECUTE format('ALTER TABLE %s ALTER COLUMN %I SET STORAGE %s', tbl, {col},
      CASE storage_{i} WHEN 'p' THEN 'PLAIN' WHEN 'e' THEN 'EXTERNAL' WHEN 'm' THEN 'MAIN' ELSE 'EXTENDED' END);
  END IF;
  IF comp_{i} IN ('p', 'l') THEN
    EXECUTE format('ALTER TABLE %s ALTER COLUMN %I SET COMPRESSION %s', tbl, {col},
      CASE comp_{i} WHEN 'p' THEN 'pglz' ELSE 'lz4' END);
  END IF;
  FOR g IN SELECT x.privilege_type, x.is_grantable,
                  CASE WHEN x.grantee = 0 THEN 'PUBLIC' ELSE quote_ident(r.rolname) END AS who
             FROM aclexplode(acl_{i}) x LEFT JOIN pg_roles r ON r.oid = x.grantee
  LOOP
    EXECUTE format('GRANT %s (%I) ON TABLE %s TO %s%s', g.privilege_type, {col}, tbl, g.who,
      CASE WHEN g.is_grantable THEN ' WITH GRANT OPTION' ELSE '' END);
  END LOOP;
"
        );
    }
    let middle = if middle.is_empty() {
        String::new()
    } else {
        format!("  EXECUTE {};\n", literal(middle))
    };
    format!(
        "DO $morm$
DECLARE
  tbl constant regclass := {};
  old_path constant text := current_setting('search_path');
  st record;
  g record;
  now_storage \"char\";
  stat_defs text[] := '{{}}';
  stat_names text[] := '{{}}';
  stat_targets integer[] := '{{}}';
  stat_notes text[] := '{{}}';
{declare}BEGIN
  -- The extended statistics that name a column, printed qualified.
  PERFORM set_config('search_path', '', true);
  FOR st IN
    SELECT DISTINCT s.oid, pg_get_statisticsobjdef(s.oid) AS def,
           format('%I.%I', n.nspname, s.stxname) AS qname, s.stxstattarget::integer AS target,
           obj_description(s.oid, 'pg_statistic_ext') AS note
      FROM pg_statistic_ext s JOIN pg_namespace n ON n.oid = s.stxnamespace
      JOIN pg_depend d ON d.classid = 'pg_statistic_ext'::regclass AND d.objid = s.oid
       AND d.refclassid = 'pg_class'::regclass AND d.refobjid = tbl
      JOIN pg_attribute a ON a.attrelid = tbl AND a.attnum = d.refobjsubid
     WHERE a.attname IN ({names})
     ORDER BY 3
  LOOP
    stat_defs := stat_defs || st.def;
    stat_names := stat_names || st.qname;
    stat_targets := stat_targets || st.target;
    stat_notes := stat_notes || st.note;
  END LOOP;
  PERFORM set_config('search_path', old_path, true);
{save}{replace}{middle}{add}{restore}  FOR i IN 1 .. coalesce(array_length(stat_defs, 1), 0) LOOP
    IF NOT EXISTS (SELECT 1 FROM pg_statistic_ext s JOIN pg_namespace n ON n.oid = s.stxnamespace
                    WHERE format('%I.%I', n.nspname, s.stxname) = stat_names[i]) THEN
      EXECUTE stat_defs[i];
      IF stat_targets[i] IS NOT NULL AND stat_targets[i] >= 0 THEN
        EXECUTE format('ALTER STATISTICS %s SET STATISTICS %s', stat_names[i], stat_targets[i]);
      END IF;
      IF stat_notes[i] IS NOT NULL THEN
        EXECUTE format('COMMENT ON STATISTICS %s IS %L', stat_names[i], stat_notes[i]);
      END IF;
    END IF;
  END LOOP;
END
$morm$",
        regclass(table)
    )
}

/// A column's comment, as a statement, when it has one.
fn column_comment(table: &QualifiedName, name: &str, column: &Column) -> Option<String> {
    column.comment.as_deref().map(|c| {
        comment_sql(
            &CommentTarget::Column(table.clone(), name.to_owned()),
            Some(c),
        )
    })
}

/// [`OpKind::DropExpression`]'s statements.
fn drop_expression_sql(table: &QualifiedName, name: &str, column: &Column) -> Vec<String> {
    if column.generated.as_ref().is_none_or(|g| g.stored) {
        return vec![format!(
            "ALTER TABLE {} ALTER COLUMN {} DROP EXPRESSION",
            qualified(table),
            quote(name)
        )];
    }
    let plain = Column {
        generated: None,
        ..column.clone()
    };
    let mut out = vec![rebuild_sql(table, &[(name, Replace::Copy(&plain))], "")];
    out.extend(column_comment(table, name, column));
    out
}

/// Whether two columns differ only in their generation expression and
/// comment, and are both generated the same way.
fn only_expression(from: &Column, to: &Column) -> bool {
    let bare = |c: &Column| Column {
        generated: None,
        comment: None,
        ..c.clone()
    };
    match (&from.generated, &to.generated) {
        (Some(a), Some(b)) => a.stored == b.stored && bare(from) == bare(to),
        _ => false,
    }
}

/// [`OpKind::SetExpression`]'s statements: `SET EXPRESSION` on Postgres 17
/// and later when only the expression changes, or else the column dropped
/// and added back with what it carries; then its comment.
fn set_expression_sql(
    table: &QualifiedName,
    name: &str,
    from: &Column,
    to: &Column,
) -> Vec<String> {
    let mut body = rebuild_sql(table, &[(name, Replace::Add(to))], "");
    if only_expression(from, to) {
        let g = to.generated.as_ref().expect("only_expression checked it");
        let set = format!(
            "ALTER TABLE {} ALTER COLUMN {} SET EXPRESSION AS ({})",
            qualified(table),
            quote(name),
            g.expression
        );
        // Postgres 17 and 18 change it in place, keeping what depends on it.
        body = body.replacen(
            "BEGIN\n",
            &format!(
                "BEGIN\n  IF current_setting('server_version_num')::integer >= 170000 THEN\n    \
                 EXECUTE {};\n    RETURN;\n  END IF;\n",
                literal(&set)
            ),
            1,
        );
    }
    let mut out = vec![body];
    out.push(comment_sql(
        &CommentTarget::Column(table.clone(), name.to_owned()),
        to.comment.as_deref(),
    ));
    out
}

/// Step 30's Q3 (R-1132, R-1199): on Postgres 15 and 16, identity added to
/// a partitioned table's column leaves its partitions with none, so the op
/// is refused there.
fn partitioned_check(table: &QualifiedName, column: &str) -> Preflight {
    let t = literal(&qualified(table));
    Preflight {
        sql: format!(
            "SELECT current_setting('server_version'), p.relid::regclass::text \
             FROM pg_class c LEFT JOIN LATERAL pg_partition_tree(c.oid) p ON p.relid <> c.oid \
             WHERE c.oid = to_regclass({t}) AND c.relkind = 'p' \
             AND current_setting('server_version_num')::integer < 170000 ORDER BY 2"
        ),
        subject: format!(
            "identity can't be added to column {}.{}",
            qualified(table),
            quote(column)
        ),
        advice: Cow::Borrowed(
            "Keep the column as it is until the server runs Postgres 17 or later, \
                 which gives every partition the identity.",
        ),
        reason: Reason::Partitioned,
    }
}

/// R-1200 for an op that drops a column, or a table, and with it each
/// sequence a column of it owns, `OWNED BY` (`serial`'s) or as its
/// identity: refused while anything depends on such a sequence other than
/// a default of that column (of any column, for a table) on the table and
/// on the tables that inherit from it, partitions among them, which go
/// with it.
fn dropped_sequences_check(
    table: &QualifiedName,
    column: Option<&str>,
    subject: String,
    advice: &'static str,
) -> Preflight {
    let t = literal(&qualified(table));
    let only = column
        .map(|c| format!(" AND a.attname = {}", literal(c)))
        .unwrap_or_default();
    Preflight {
        sql: format!(
            "WITH RECURSIVE tree(rel) AS (SELECT to_regclass({t})::oid UNION \
               SELECT i.inhrelid FROM pg_inherits i JOIN tree ON i.inhparent = tree.rel), \
             cols AS (SELECT a.attrelid AS rel, a.attnum AS num FROM pg_attribute a \
               WHERE a.attrelid = to_regclass({t}) AND a.attnum > 0 AND NOT a.attisdropped{only}), \
             seq AS (SELECT DISTINCT d.objid AS oid FROM pg_depend d \
               JOIN cols ON d.refobjid = cols.rel AND d.refobjsubid = cols.num \
               JOIN pg_class s ON s.oid = d.objid AND s.relkind = 'S' \
               WHERE d.classid = 'pg_class'::regclass AND d.refclassid = 'pg_class'::regclass \
               AND d.deptype IN ('a', 'i')) \
             SELECT seq.oid::regclass::text, pg_describe_object(d.classid, d.objid, d.objsubid) \
             FROM seq JOIN pg_depend d ON d.refclassid = 'pg_class'::regclass \
               AND d.refobjid = seq.oid \
             WHERE NOT (d.classid = 'pg_attrdef'::regclass AND EXISTS ( \
               SELECT 1 FROM pg_attrdef ad JOIN pg_attribute a ON a.attrelid = ad.adrelid \
               AND a.attnum = ad.adnum WHERE ad.oid = d.objid \
               AND ad.adrelid IN (SELECT rel FROM tree){only})) \
             ORDER BY 1, 2"
        ),
        subject,
        advice: Cow::Borrowed(advice),
        reason: Reason::Sequence,
    }
}
