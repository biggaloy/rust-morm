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
//! among its tables. Comments follow, and a schema is dropped last, once
//! everything in it has been dropped or moved out. Ops of one rank are ordered by their table's
//! name, then their own, so the same diff always plans the same way.

use std::collections::BTreeMap;

use crate::ops::{CommentTarget, LockLevel, Op, OpKind, TxMode, qualified};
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

/// An op's place in the order: lower first.
fn rank(op: &Op) -> u8 {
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
        OpKind::SetDefault { to: None, .. } => 3,
        OpKind::SetNotNull { to: false, .. } | OpKind::InvalidateNotNull { .. } => 4,
        OpKind::DropColumn { .. } => 5,
        OpKind::DropTable { .. } => 6,
        OpKind::DropExtension { .. } => 7,
        OpKind::CreateSchema { .. } => 9,
        OpKind::CreateExtension { .. } | OpKind::SetExtensionSchema { .. } => 10,
        OpKind::CreateTable { .. } => 11,
        OpKind::AddColumn { .. } => 12,
        OpKind::SetType { .. } => 13,
        OpKind::SetDefault { .. } => 14,
        OpKind::SetNotNull { .. } | OpKind::ValidateNotNull { .. } => 15,
        OpKind::AddIdentity { .. }
        | OpKind::SetIdentity { .. }
        | OpKind::ReplaceDefaultWithIdentity(_) => 16,
        OpKind::AddConstraint { constraint, .. }
        | OpKind::ValidateConstraint { constraint, .. }
            if constraint.kind == ConstraintKind::ForeignKey =>
        {
            18
        }
        OpKind::AddPrimaryKey { .. }
        | OpKind::ChangePrimaryKey { .. }
        | OpKind::AddConstraint { .. }
        | OpKind::ValidateConstraint { .. }
        | OpKind::CreateIndex { .. }
        | OpKind::SetTableOptions { .. }
        | OpKind::SetRowSecurity { .. } => 17,
        OpKind::SetComment { .. } => 19,
        // Last, once everything in it has gone or moved out, an extension
        // moved to another schema among them.
        OpKind::DropSchema { .. } => 20,
        // A kind a later step adds plans after everything here.
        #[allow(unreachable_patterns, reason = "OpKind is non_exhaustive")]
        _ => 21,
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
        OpKind::SetComment { target, .. } => match target {
            CommentTarget::Schema(s) => s.clone(),
            CommentTarget::Table(_) => String::new(),
            CommentTarget::Column(_, c)
            | CommentTarget::Constraint(_, c)
            | CommentTarget::Index(_, c) => c.clone(),
        },
        _ => String::new(),
    }
}

/// Orders `ops` and groups them into steps (R-0558). Consecutive `tx` ops
/// share a step until one declares that its step ends after it (R-0987);
/// a `no-tx` or `batch` op is a step of its own.
pub fn plan(mut ops: Vec<Op>) -> Plan {
    // A stable sort: two ops on the same object of the same rank, such as
    // a default dropped and one set, keep the diff's order.
    ops.sort_by(|a, b| (rank(a), a.table(), object(a)).cmp(&(rank(b), b.table(), object(b))));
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

/// The tables a step's ops lock, at the strongest mode each takes, leaving
/// out a table the step itself creates, sorted by name.
fn locks(ops: &[Op]) -> Vec<(QualifiedName, LockLevel)> {
    let created: Vec<&QualifiedName> = ops
        .iter()
        .filter_map(|op| match op.kind() {
            OpKind::CreateTable { name, .. } => Some(name),
            _ => None,
        })
        .collect();
    let mut out: BTreeMap<QualifiedName, LockLevel> = BTreeMap::new();
    for op in ops {
        for (table, level) in op.locks().tables {
            if created.contains(&&table) {
                continue;
            }
            let e = out.entry(table).or_insert(level);
            *e = (*e).max(level);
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
}
