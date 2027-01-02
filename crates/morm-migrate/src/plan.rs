//! The planner (R-0558): orders the diff's ops so each comes after what it
//! needs, groups them into steps, each with its own transaction boundary,
//! and takes each step's table locks first, in one order, so two runs never
//! wait on each other's locks in a cycle.
//!
//! The order is a topological sort of what the ops need of each other:
//! every drop comes before every create, so a name or a column is free
//! before something takes it; within the drops, foreign keys go first, then
//! what is on a table, then its columns, the table and extensions; within
//! the creates, schemas and extensions first, then tables, their columns,
//! what is on them, and foreign keys last, after every table, key and
//! column they reference exists, so a cycle of foreign keys needs no order
//! among its tables. Comments follow; an extension is dropped after every
//! column, default, constraint and index that used it has changed, and a
//! schema last, once everything in it has been dropped or moved out.
//!
//! A table's columns are ordered by what generated columns read (S30-2): a
//! generated column is added after the plain columns and the type changes
//! it may read, and dropped before the columns it reads; a column the old
//! expression of a rebuilt generated column reads is dropped after that
//! rebuild. An identity's options set with a type change go on after it
//! when the type widens and before it when it narrows. Ops of one rank are
//! ordered by their table's name, then their own, so the same diff always
//! plans the same way.

use std::collections::{BTreeMap, BTreeSet};

use crate::diff::mentions;
use crate::ops::{CommentTarget, LockLevel, Op, OpKind, TxMode, integer_rank, qualified};
use crate::schema::{ConstraintKind, QualifiedName};

/// The ops of a migration, in steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The steps, in order.
    pub steps: Vec<Step>,
}

/// One step: ops that run in one transaction, or one op that runs outside
/// any, with the locks it takes first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// How it runs.
    pub mode: TxMode,
    /// Its ops, in order.
    pub ops: Vec<Op>,
    /// The existing tables its ops lock, each at the strongest mode any of
    /// them takes there, sorted by name: what [`Step::statements`] locks
    /// first.
    pub locks: Vec<(QualifiedName, LockLevel)>,
}

impl Step {
    /// The step's SQL: in a `tx` step, a `LOCK TABLE` for each of
    /// [`Step::locks`] in their order, then each op's statements. The
    /// caller runs them in one transaction.
    pub fn statements(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.mode == TxMode::Tx {
            for (table, level) in &self.locks {
                out.push(format!(
                    "LOCK TABLE {} IN {} MODE",
                    qualified(table),
                    level.sql()
                ));
            }
        }
        for op in &self.ops {
            out.extend(op.sql());
        }
        out
    }
}

/// What [`rank`] reads across the ops: the columns dropped late, and the
/// columns whose integer type narrows.
#[derive(Default)]
struct Order {
    late: BTreeSet<(QualifiedName, String)>,
    narrowing: BTreeSet<(QualifiedName, String)>,
}

impl Order {
    fn of(ops: &[Op]) -> Order {
        let mut order = Order::default();
        for op in ops {
            match op.kind() {
                OpKind::SetExpression { table, from, .. } => {
                    if let Some(g) = &from.generated {
                        order.reads(ops, table, &g.expression);
                    }
                }
                OpKind::SetType {
                    table,
                    column,
                    from,
                    to,
                    generated,
                    ..
                } => {
                    for (_, before, _) in generated {
                        if let Some(g) = &before.generated {
                            order.reads(ops, table, &g.expression);
                        }
                    }
                    if let (Some(a), Some(b)) =
                        (integer_rank(&from.type_name), integer_rank(&to.type_name))
                        && a > b
                    {
                        order.narrowing.insert((table.clone(), column.clone()));
                    }
                }
                _ => {}
            }
        }
        order
    }

    /// Marks each plain column dropped from `table` that `expression` reads.
    fn reads(&mut self, ops: &[Op], table: &QualifiedName, expression: &str) {
        for op in ops {
            if let OpKind::DropColumn {
                table: t,
                name,
                column,
                ..
            } = op.kind()
                && t == table
                && column.generated.is_none()
                && mentions(expression, name)
            {
                self.late.insert((t.clone(), name.clone()));
            }
        }
    }
}

/// An op's place in the order: lower first. A rename goes first, a
/// table's, then the names it carries over, then its columns', since the
/// diff's other ops name what it renamed by its new name; its inverse,
/// putting the old name back, goes last in the down, a column's, then the
/// carried names', which name the table as the up left it, then its
/// table's, since the down's other ops name them as the up left them.
fn rank(op: &Op, order: &Order) -> u8 {
    match op.kind() {
        OpKind::RenameTable {
            restores: false, ..
        } => 0,
        OpKind::RenameObject {
            restores: false, ..
        } => 1,
        OpKind::RenameColumn {
            restores: false, ..
        } => 2,
        OpKind::RenameColumn { restores: true, .. } => 30,
        OpKind::RenameObject { restores: true, .. } => 31,
        OpKind::RenameTable { restores: true, .. } => 32,
        _ => 3 + rank_of(op, order),
    }
}

fn rank_of(op: &Op, order: &Order) -> u8 {
    let key = |t: &QualifiedName, c: &String| (t.clone(), c.clone());
    match op.kind() {
        OpKind::DropConstraint { constraint, .. }
        | OpKind::InvalidateConstraint { constraint, .. }
            if constraint.kind == ConstraintKind::ForeignKey =>
        {
            0
        }
        OpKind::DropConstraint { .. }
        | OpKind::InvalidateConstraint { .. }
        | OpKind::DropPrimaryKey { .. }
        | OpKind::DropIndex { .. } => 1,
        OpKind::DropIdentity { .. } | OpKind::ReplaceIdentityWithDefault(_) => 2,
        // Before the table or column they are on goes (S32-3).
        OpKind::Attached {
            restores: false, ..
        } => 1,
        OpKind::SetDefault { to: None, .. } => 3,
        OpKind::SetNotNull { to: false, .. } | OpKind::InvalidateNotNull { .. } => 4,
        OpKind::DropExpression { .. } => 5,
        // A plain column that a rebuilt expression reads goes after the
        // rebuild; a generated one before the plain ones.
        OpKind::DropColumn { table, name, .. } if order.late.contains(&key(table, name)) => 17,
        OpKind::DropColumn { column, .. } if column.generated.is_some() => 6,
        OpKind::DropColumn { .. } => 7,
        OpKind::DropTable { .. } => 8,
        OpKind::CreateSchema { .. } => 9,
        OpKind::CreateExtension { .. } | OpKind::SetExtensionSchema { .. } => 10,
        OpKind::CreateTable { .. } => 11,
        OpKind::AddColumn { column, .. } if column.generated.is_none() => 12,
        OpKind::SetIdentity { table, column, .. }
            if order.narrowing.contains(&key(table, column)) =>
        {
            13
        }
        OpKind::SetType { .. } => 14,
        OpKind::AddColumn { .. } | OpKind::SetExpression { .. } => 15,
        // A sequence a column owns follows its column's type (S32-2).
        OpKind::SetSequence { .. } => 16,
        OpKind::SetDefault { .. } => 18,
        OpKind::SetNotNull { .. } | OpKind::ValidateNotNull { .. } => 19,
        OpKind::AddIdentity { .. }
        | OpKind::SetIdentity { .. }
        | OpKind::ReplaceDefaultWithIdentity(_) => 20,
        OpKind::AddConstraint { constraint, .. }
        | OpKind::ValidateConstraint { constraint, .. }
            if constraint.kind == ConstraintKind::ForeignKey =>
        {
            22
        }
        OpKind::AddPrimaryKey { .. }
        | OpKind::ChangePrimaryKey { .. }
        | OpKind::AddConstraint { .. }
        | OpKind::ValidateConstraint { .. }
        | OpKind::CreateIndex { .. }
        | OpKind::SetTableOptions { .. }
        | OpKind::SetRowSecurity { .. } => 21,
        // A dropped table's or column's triggers, policies, rules, statistics
        // and grants go back once it and its keys are made again (S32-3).
        OpKind::Attached { restores: true, .. } => 23,
        OpKind::SetComment { .. } => 24,
        // After every column, default, constraint and index that used it
        // has changed (S30-3).
        OpKind::DropExtension { .. } => 25,
        // Last, once everything in it has gone or moved out, an extension
        // moved to another schema among them.
        OpKind::DropSchema { .. } => 26,
        // A kind a later step adds plans after everything here.
        #[allow(unreachable_patterns, reason = "OpKind is non_exhaustive")]
        _ => 27,
    }
}

/// The name an op's object has, for the tie-break.
fn object(op: &Op) -> String {
    match op.kind() {
        OpKind::CreateSchema { name, .. }
        | OpKind::DropSchema { name, .. }
        | OpKind::CreateExtension { name, .. }
        | OpKind::DropExtension { name, .. }
        | OpKind::SetExtensionSchema { name, .. }
        | OpKind::AddColumn { name, .. }
        | OpKind::DropColumn { name, .. }
        | OpKind::DropExpression { name, .. }
        | OpKind::SetExpression { name, .. }
        | OpKind::AddConstraint { name, .. }
        | OpKind::DropConstraint { name, .. }
        | OpKind::ValidateConstraint { name, .. }
        | OpKind::InvalidateConstraint { name, .. }
        | OpKind::CreateIndex { name, .. }
        | OpKind::DropIndex { name, .. } => name.clone(),
        OpKind::SetType { column, .. }
        | OpKind::SetNotNull { column, .. }
        | OpKind::ValidateNotNull { column, .. }
        | OpKind::InvalidateNotNull { column, .. }
        | OpKind::SetDefault { column, .. }
        | OpKind::AddIdentity { column, .. }
        | OpKind::DropIdentity { column, .. }
        | OpKind::SetIdentity { column, .. } => column.clone(),
        OpKind::ReplaceDefaultWithIdentity(s) | OpKind::ReplaceIdentityWithDefault(s) => {
            s.column.clone()
        }
        OpKind::AddPrimaryKey { key, .. } | OpKind::DropPrimaryKey { key, .. } => key.name.clone(),
        OpKind::ChangePrimaryKey { to, .. } => to.name.clone(),
        OpKind::RenameTable { from, .. } => from.name.clone(),
        OpKind::RenameObject { from, .. } | OpKind::RenameColumn { from, .. } => from.clone(),
        OpKind::SetComment { target, .. } => match target {
            CommentTarget::Schema(s) => s.clone(),
            CommentTarget::Table(_) => String::new(),
            CommentTarget::Column(_, c)
            | CommentTarget::Constraint(_, c)
            | CommentTarget::Index(_, c) => c.clone(),
        },
        OpKind::Attached { of, .. } => of.name().to_owned(),
        _ => String::new(),
    }
}

/// Orders `ops` and groups them into steps (R-0558). Consecutive `tx` ops
/// share a step until one declares that its step ends after it (R-0987);
/// a `no-tx` or `batch` op is a step of its own.
pub fn plan(mut ops: Vec<Op>) -> Plan {
    // A stable sort: two ops on the same object of the same rank, such as
    // a default dropped and one set, keep the diff's order.
    let order = Order::of(&ops);
    ops.sort_by(|a, b| {
        (rank(a, &order), a.table(), object(a)).cmp(&(rank(b, &order), b.table(), object(b)))
    });
    let mut steps: Vec<Step> = Vec::new();
    let mut open = false;
    for op in ops {
        let mode = op.mode();
        let ends = op.ends_step();
        match steps.last_mut() {
            Some(step) if open && mode == TxMode::Tx && step.mode == TxMode::Tx => {
                step.ops.push(op)
            }
            _ => steps.push(Step {
                mode,
                ops: vec![op],
                locks: Vec::new(),
            }),
        }
        open = mode == TxMode::Tx && !ends;
    }
    for step in &mut steps {
        step.locks = locks(&step.ops);
    }
    Plan { steps }
}

/// The modes `level` conflicts with, as Postgres's table of lock modes
/// gives them, one bit for each, weakest first.
fn conflicts(level: LockLevel) -> u8 {
    use LockLevel::*;
    let bit = |l: LockLevel| 1u8 << (l as u8);
    let all = |ls: &[LockLevel]| ls.iter().fold(0, |m, l| m | bit(*l));
    match level {
        AccessShare => all(&[AccessExclusive]),
        RowShare => all(&[Exclusive, AccessExclusive]),
        RowExclusive => all(&[Share, ShareRowExclusive, Exclusive, AccessExclusive]),
        ShareUpdateExclusive => all(&[
            ShareUpdateExclusive,
            Share,
            ShareRowExclusive,
            Exclusive,
            AccessExclusive,
        ]),
        Share => all(&[
            RowExclusive,
            ShareUpdateExclusive,
            ShareRowExclusive,
            Exclusive,
            AccessExclusive,
        ]),
        ShareRowExclusive => all(&[
            RowExclusive,
            ShareUpdateExclusive,
            Share,
            ShareRowExclusive,
            Exclusive,
            AccessExclusive,
        ]),
        Exclusive => all(&[
            RowShare,
            RowExclusive,
            ShareUpdateExclusive,
            Share,
            ShareRowExclusive,
            Exclusive,
            AccessExclusive,
        ]),
        AccessExclusive => 0xff,
    }
}

const LEVELS: [LockLevel; 8] = [
    LockLevel::AccessShare,
    LockLevel::RowShare,
    LockLevel::RowExclusive,
    LockLevel::ShareUpdateExclusive,
    LockLevel::Share,
    LockLevel::ShareRowExclusive,
    LockLevel::Exclusive,
    LockLevel::AccessExclusive,
];

/// The weakest mode that conflicts with everything `a` or `b` conflicts
/// with, so taking it first leaves no later lock of the step to wait on
/// (S30-11): `SHARE` and `SHARE UPDATE EXCLUSIVE` give `SHARE ROW
/// EXCLUSIVE`, not `SHARE`, which another session's `SHARE` doesn't wait
/// on.
pub(crate) fn merge(a: LockLevel, b: LockLevel) -> LockLevel {
    let need = conflicts(a) | conflicts(b);
    LEVELS
        .into_iter()
        .find(|l| *l >= a.max(b) && conflicts(*l) & need == need)
        .unwrap_or(LockLevel::AccessExclusive)
}

/// The tables a step's ops lock, at the weakest mode that covers every
/// mode its ops take there, leaving out a table the step itself creates,
/// sorted by name.
fn locks(ops: &[Op]) -> Vec<(QualifiedName, LockLevel)> {
    // A table the step creates, or that a rename in it gives its name, has
    // no lock to take before the step runs: no other session sees it yet,
    // and under its new name it isn't there before the rename.
    let created: Vec<QualifiedName> = ops
        .iter()
        .filter_map(|op| match op.kind() {
            OpKind::CreateTable { name, .. } => Some(name.clone()),
            OpKind::RenameTable { from, to, .. } => {
                Some(QualifiedName::new(from.schema.clone(), to.clone()))
            }
            _ => None,
        })
        .collect();
    let mut out: BTreeMap<QualifiedName, LockLevel> = BTreeMap::new();
    for op in ops {
        for (table, level) in op.locks().tables {
            if created.contains(&table) {
                continue;
            }
            let e = out.entry(table).or_insert(level);
            *e = merge(*e, level);
        }
    }
    out.into_iter().collect()
}

impl Plan {
    /// The plan that undoes this one: each op's inverse, planned again, so
    /// the down is ordered by the same rules as the up.
    pub fn inverse(&self) -> Plan {
        plan(
            self.steps
                .iter()
                .flat_map(|s| s.ops.iter().map(Op::inverse))
                .collect(),
        )
    }

    /// Every op, in order.
    pub fn ops(&self) -> impl Iterator<Item = &Op> {
        self.steps.iter().flat_map(|s| s.ops.iter())
    }

    /// Each table this plan renames, by its name after, with its name
    /// before: its other ops name it as the rename leaves it, and a
    /// database it hasn't run on has it under the old one.
    pub fn renamed_tables(&self) -> BTreeMap<QualifiedName, QualifiedName> {
        self.ops()
            .filter_map(|op| match op.kind() {
                OpKind::RenameTable {
                    from,
                    to,
                    restores: false,
                } => Some((QualifiedName::new(&from.schema, to), from.clone())),
                _ => None,
            })
            .collect()
    }
}
