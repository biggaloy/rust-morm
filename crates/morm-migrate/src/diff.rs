//! The diff: two schemas, read through the catalog reader, into typed
//! [`Op`]s (R-0547, R-0551) that move a database from the first to the
//! second, for the planner ([`crate::plan`](mod@crate::plan)) to order.
//!
//! It compares schemas, extensions and tables: each table's columns, by
//! name and never by position (R-0548), its key, constraints, indexes,
//! options, row security and comments. What a child or a partition holds
//! from its parent is on the parent alone in the IR (R-1174), so each such
//! object yields one op, on the parent (R-1175), and a partition's key
//! held from its parent is compared by [`Table::key_matches`] (R-1183).
//! Managed objects beyond tables (enums, domains, composite types,
//! sequences, views, routines, triggers, policies and grants) are compared
//! by the steps that manage them; a sequence the column owns that R-1199's
//! op drops or rebuilds is that op's, and one a column on both sides owns,
//! `serial`'s, gets `set_sequence` when its options differ (step 32's
//! review 1, S32-2).
//!
//! [`check_names`] runs on the models before any SQL does: two objects of
//! one schema can't share a relation name.

use std::collections::{BTreeMap, BTreeSet};

use morm_core::manifest::{Manifest, Model};
use morm_core::meta::ConstraintKind as MetaKind;

use crate::error::{Error, Result};
use crate::ops::{
    ColumnType, CommentTarget, IdentitySwap, Op, OpKind, OwnedSequence, identifier, integer_rank,
    references,
};
use crate::schema::{
    Column, Constraint, ConstraintKind, Identity, Key, QualifiedName, Schema, Sequence, Table,
};

/// The ops that move a database whose schema reads as `before` to one that
/// reads as `after`, in no particular order: [`crate::plan::plan`] orders
/// them. Nothing destructive is guessed (R-0527): a column or table that
/// isn't in `after` is dropped, and one that is is never taken for a
/// rename.
pub fn diff(before: &Schema, after: &Schema) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut push = |kind: OpKind| ops.push(Op::new(kind));

    for (name, ns) in &after.schemas {
        match before.schemas.get(name) {
            None => push(OpKind::CreateSchema {
                name: name.clone(),
                comment: ns.comment.clone(),
            }),
            Some(old) if old.comment != ns.comment => push(OpKind::SetComment {
                target: CommentTarget::Schema(name.clone()),
                from: old.comment.clone(),
                to: ns.comment.clone(),
            }),
            Some(_) => {}
        }
    }
    for (name, ns) in &before.schemas {
        if !after.schemas.contains_key(name) {
            push(OpKind::DropSchema {
                name: name.clone(),
                comment: ns.comment.clone(),
            });
        }
    }
    for (name, e) in &after.extensions {
        match before.extensions.get(name) {
            None => push(OpKind::CreateExtension {
                name: name.clone(),
                schema: e.schema.clone(),
            }),
            Some(old) if old.schema != e.schema => push(OpKind::SetExtensionSchema {
                name: name.clone(),
                from: old.schema.clone(),
                to: e.schema.clone(),
            }),
            Some(_) => {}
        }
    }
    for (name, e) in &before.extensions {
        if !after.extensions.contains_key(name) {
            push(OpKind::DropExtension {
                name: name.clone(),
                schema: e.schema.clone(),
            });
        }
    }

    // Each table's columns dropped and added back, for S30-18.
    let mut rebuilt: BTreeMap<QualifiedName, BTreeSet<String>> = BTreeMap::new();
    for (name, table) in &after.tables {
        match before.tables.get(name) {
            None => {
                let (plain, keys) = without_foreign_keys(table);
                push(OpKind::CreateTable {
                    name: name.clone(),
                    table: plain,
                    sequences: OwnedSequence::of(after, name, None),
                    form: Default::default(),
                });
                for (c, constraint) in keys {
                    push(OpKind::AddConstraint {
                        table: name.clone(),
                        name: c,
                        constraint,
                    });
                }
            }
            Some(old) => {
                let cols = table_ops(name, old, table, before, after, &mut push);
                if !cols.is_empty() {
                    rebuilt.insert(name.clone(), cols);
                }
            }
        }
    }
    referencing_rebuilt(&rebuilt, before, after, &mut push);
    // A sequence a column on both sides owns, `serial`'s, whose options
    // differ, such as `serial` becoming `bigserial` (S32-2): a column's type
    // change leaves its sequence's type and bounds as they were.
    for seq in after.sequences.values() {
        let Some((t, c)) = &seq.owned_by else {
            continue;
        };
        let kept = |s: &Schema| {
            s.tables
                .get(t)
                .and_then(|tb| tb.columns.get(c))
                .is_some_and(|col| col.identity.is_none())
        };
        if !kept(before) || !kept(after) || rebuilt.get(t).is_some_and(|r| r.contains(c)) {
            continue;
        }
        if let Some((name, old)) = owned_sequence(before, t, c)
            && old.options != seq.options
        {
            push(OpKind::SetSequence {
                table: t.clone(),
                column: c.clone(),
                sequence: name,
                from: old.options.clone(),
                to: seq.options.clone(),
            });
        }
    }
    for (name, table) in &before.tables {
        if !after.tables.contains_key(name) {
            let (plain, keys) = without_foreign_keys(table);
            for (c, constraint) in keys {
                push(OpKind::DropConstraint {
                    table: name.clone(),
                    name: c,
                    constraint,
                });
            }
            push(OpKind::DropTable {
                name: name.clone(),
                table: plain,
                sequences: OwnedSequence::of(before, name, None),
                form: Default::default(),
            });
        }
    }
    ops
}

/// S30-18: a foreign key on another table that references a column the
/// diff drops and adds back, a rebuilt generated column, through its unique
/// key or primary key, and that the diff leaves in place, is dropped before
/// the rebuild and added back after it, since Postgres refuses to drop a
/// key a foreign key depends on. Its ops declare both tables' locks, and
/// the planner drops foreign keys first and adds them last. A key on the
/// same table names the column and is rebuilt with it, and so is one its
/// own table's rebuild touches.
fn referencing_rebuilt(
    rebuilt: &BTreeMap<QualifiedName, BTreeSet<String>>,
    before: &Schema,
    after: &Schema,
    push: &mut impl FnMut(OpKind),
) {
    for (t, old) in &before.tables {
        let Some(new) = after.tables.get(t) else {
            continue;
        };
        let own = rebuilt.get(t);
        for (k, constraint) in &old.constraints {
            if new.constraints.get(k) != Some(constraint)
                || own.is_some_and(|cols| cols.iter().any(|c| mentions(&constraint.definition, c)))
            {
                continue;
            }
            let (Some(target), Some((_, referenced))) = (
                references(constraint),
                foreign_key_columns(&constraint.definition),
            ) else {
                continue;
            };
            let hits = target != *t
                && rebuilt
                    .get(&target)
                    .is_some_and(|cols| referenced.iter().any(|c| cols.contains(c)));
            if hits {
                push(OpKind::DropConstraint {
                    table: t.clone(),
                    name: k.clone(),
                    constraint: constraint.clone(),
                });
                push(OpKind::AddConstraint {
                    table: t.clone(),
                    name: k.clone(),
                    constraint: constraint.clone(),
                });
            }
        }
    }
}

/// A table with its foreign keys taken out, and those keys.
fn without_foreign_keys(table: &Table) -> (Table, Vec<(String, Constraint)>) {
    let mut plain = table.clone();
    let mut keys = Vec::new();
    plain.constraints.retain(|name, c| {
        if c.kind == ConstraintKind::ForeignKey {
            keys.push((name.clone(), c.clone()));
            false
        } else {
            true
        }
    });
    (plain, keys)
}

/// The sequence `table`'s `column` owns, `OWNED BY`, in `schema`.
fn owned_sequence(
    schema: &Schema,
    table: &QualifiedName,
    column: &str,
) -> Option<(QualifiedName, Sequence)> {
    schema
        .sequences
        .iter()
        .find(|(_, s)| {
            s.owned_by
                .as_ref()
                .is_some_and(|(t, c)| t == table && c == column)
        })
        .map(|(n, s)| (n.clone(), s.clone()))
}

/// Whether `text`, a definition Postgres printed, names `column`: as a
/// quoted identifier or a bare word, outside string literals.
pub(crate) fn mentions(text: &str, column: &str) -> bool {
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '\'' {
            // A string literal, with '' for a quote.
            let mut end = 1;
            let bytes = rest.as_bytes();
            while end < bytes.len() {
                if bytes[end] == b'\'' {
                    if bytes.get(end + 1) == Some(&b'\'') {
                        end += 2;
                        continue;
                    }
                    break;
                }
                end += 1;
            }
            rest = rest.get(end + 1..).unwrap_or("");
        } else if c == '"' || c.is_alphabetic() || c == '_' {
            match identifier(rest) {
                Some((word, after)) => {
                    if word == column {
                        return true;
                    }
                    rest = after;
                }
                None => return false,
            }
        } else {
            rest = &rest[c.len_utf8()..];
        }
    }
    false
}

/// The ops on a table both schemas hold, and the columns among them that
/// are dropped and added back.
fn table_ops(
    name: &QualifiedName,
    old: &Table,
    new: &Table,
    before: &Schema,
    after: &Schema,
    push: &mut impl FnMut(OpKind),
) -> BTreeSet<String> {
    // Columns whose type or collation changes.
    let retyped: BTreeSet<&String> = new
        .columns
        .iter()
        .filter(|(c, col)| {
            old.columns
                .get(*c)
                .is_some_and(|was| was.type_name != col.type_name || was.collation != col.collation)
        })
        .map(|(c, _)| c)
        .collect();
    // A generated column, generated on both sides, whose expression on
    // either side reads a retyped column: Postgres refuses that type change
    // while it's there, so the type change's op drops it and adds it back
    // (S30-2), and it gets no op of its own.
    let reads = |g: &Column, x: &str| {
        g.generated
            .as_ref()
            .is_some_and(|e| mentions(&e.expression, x))
    };
    let carried = |x: &str| -> Vec<(String, Column, Column)> {
        new.columns
            .iter()
            .filter_map(|(c, col)| {
                let was = old.columns.get(c)?;
                (was.generated.is_some()
                    && col.generated.is_some()
                    && (reads(was, x) || reads(col, x)))
                .then(|| (c.clone(), was.clone(), col.clone()))
            })
            .collect()
    };
    let carried_by_type: BTreeSet<String> = retyped
        .iter()
        .flat_map(|x| carried(x).into_iter().map(|(c, _, _)| c))
        .collect();
    // Columns dropped and added back, by a generation change or a type
    // change: every constraint and index that names them is rebuilt.
    let mut rebuilt: BTreeSet<String> = carried_by_type.clone();
    for (c, col) in &new.columns {
        let Some(was) = old.columns.get(c) else {
            push(OpKind::AddColumn {
                table: name.clone(),
                name: c.clone(),
                column: col.clone(),
                sequences: OwnedSequence::of(after, name, Some(c)),
            });
            continue;
        };
        if carried_by_type.contains(c) {
            continue;
        }
        let context = Context {
            before,
            after,
            generated: if retyped.contains(c) {
                carried(c)
            } else {
                Vec::new()
            },
            linked: if retyped.contains(c) {
                linked(name, c, before, after)
            } else {
                Vec::new()
            },
        };
        match (&was.generated, &col.generated) {
            (a, b) if a == b => column_ops(name, c, was, col, context, push),
            (Some(g), None) => {
                // It keeps its values (S30-1). A virtual one is copied into
                // a plain column, which drops what names it.
                if !g.stored {
                    rebuilt.insert(c.clone());
                }
                push(OpKind::DropExpression {
                    table: name.clone(),
                    name: c.clone(),
                    column: was.clone(),
                });
                let plain = Column {
                    generated: None,
                    ..was.clone()
                };
                column_ops(name, c, &plain, col, context, push);
            }
            _ => {
                rebuilt.insert(c.clone());
                push(OpKind::SetExpression {
                    table: name.clone(),
                    name: c.clone(),
                    from: was.clone(),
                    to: col.clone(),
                });
            }
        }
    }
    for (c, col) in &old.columns {
        if !new.columns.contains_key(c) {
            push(OpKind::DropColumn {
                table: name.clone(),
                name: c.clone(),
                column: col.clone(),
                sequences: OwnedSequence::of(before, name, Some(c)),
            });
        }
    }
    let touches = |definition: &str| rebuilt.iter().any(|c| mentions(definition, c));

    // The key. A partition's key held from its parent matches its model's
    // pk, or its model with none (R-1183): no op. Otherwise one difference,
    // between the key under the name it has and the declared one (R-1175).
    let declared = new.primary_key.as_ref();
    match (&old.primary_key, &old.held_key, declared) {
        (None, Some(held), Some(to)) if !old.key_matches(declared) => {
            let from = Key {
                comment: held.comment.clone(),
                name: held.name.clone(),
                columns: held.columns.clone(),
                // As Postgres prints it: the parent key's definition, on the
                // same columns, so the inverse's precondition reads it.
                definition: before
                    .tables
                    .get(&held.parent)
                    .and_then(|p| p.primary_key.as_ref())
                    .filter(|k| k.columns == held.columns)
                    .map(|k| k.definition.clone())
                    .unwrap_or_else(|| {
                        format!(
                            "PRIMARY KEY ({})",
                            held.columns
                                .iter()
                                .map(|c| crate::ops::quote(c))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    }),
                deferrable: false,
                deferred: false,
            };
            push(OpKind::ChangePrimaryKey {
                table: name.clone(),
                from,
                to: to.clone(),
            });
        }
        // A comment no model declares, on a held key whose partition's
        // model leaves pk out (S30-15).
        (None, Some(held), None) if held.comment.is_some() => push(OpKind::SetComment {
            target: CommentTarget::Constraint(name.clone(), held.name.clone()),
            from: held.comment.clone(),
            to: None,
        }),
        (None, Some(_), _) => {}
        (Some(from), _, Some(to)) => {
            let same = from.name == to.name
                && from.columns == to.columns
                && from.definition == to.definition
                && from.deferrable == to.deferrable
                && from.deferred == to.deferred
                && !touches(&from.definition);
            if !same {
                push(OpKind::DropPrimaryKey {
                    table: name.clone(),
                    key: from.clone(),
                });
                push(OpKind::AddPrimaryKey {
                    table: name.clone(),
                    key: to.clone(),
                });
            } else if from.comment != to.comment {
                push(OpKind::SetComment {
                    target: CommentTarget::Constraint(name.clone(), to.name.clone()),
                    from: from.comment.clone(),
                    to: to.comment.clone(),
                });
            }
        }
        (Some(from), _, None) => push(OpKind::DropPrimaryKey {
            table: name.clone(),
            key: from.clone(),
        }),
        (None, None, Some(to)) => push(OpKind::AddPrimaryKey {
            table: name.clone(),
            key: to.clone(),
        }),
        (None, None, None) => {}
    }

    for (c, con) in &new.constraints {
        match old.constraints.get(c) {
            None => push(OpKind::AddConstraint {
                table: name.clone(),
                name: c.clone(),
                constraint: con.clone(),
            }),
            Some(was) => constraint_ops(name, c, was, con, touches(&was.definition), push),
        }
    }
    for (c, con) in &old.constraints {
        if !new.constraints.contains_key(c) {
            push(OpKind::DropConstraint {
                table: name.clone(),
                name: c.clone(),
                constraint: con.clone(),
            });
        }
    }
    for (i, index) in &new.indexes {
        match old.indexes.get(i) {
            None => push(OpKind::CreateIndex {
                table: name.clone(),
                name: i.clone(),
                index: index.clone(),
            }),
            Some(was) if was.definition != index.definition || touches(&was.definition) => {
                push(OpKind::DropIndex {
                    table: name.clone(),
                    name: i.clone(),
                    index: was.clone(),
                });
                push(OpKind::CreateIndex {
                    table: name.clone(),
                    name: i.clone(),
                    index: index.clone(),
                });
            }
            Some(was) if was.comment != index.comment => push(OpKind::SetComment {
                target: CommentTarget::Index(name.clone(), i.clone()),
                from: was.comment.clone(),
                to: index.comment.clone(),
            }),
            Some(_) => {}
        }
    }
    for (i, index) in &old.indexes {
        if !new.indexes.contains_key(i) {
            push(OpKind::DropIndex {
                table: name.clone(),
                name: i.clone(),
                index: index.clone(),
            });
        }
    }
    if old.options != new.options {
        push(OpKind::SetTableOptions {
            table: name.clone(),
            from: old.options.clone(),
            to: new.options.clone(),
        });
    }
    let (from, to) = (
        (old.row_security, old.force_row_security),
        (new.row_security, new.force_row_security),
    );
    if from != to {
        push(OpKind::SetRowSecurity {
            table: name.clone(),
            from,
            to,
        });
    }
    if old.comment != new.comment {
        push(OpKind::SetComment {
            target: CommentTarget::Table(name.clone()),
            from: old.comment.clone(),
            to: new.comment.clone(),
        });
    }
    rebuilt
}

fn constraint_ops(
    table: &QualifiedName,
    name: &str,
    was: &Constraint,
    con: &Constraint,
    rebuilt: bool,
    push: &mut impl FnMut(OpKind),
) {
    // pg_get_constraintdef prints NOT VALID on one that isn't validated.
    let bare = |c: &Constraint| {
        c.definition
            .strip_suffix(" NOT VALID")
            .unwrap_or(&c.definition)
            .to_owned()
    };
    let same = bare(was) == bare(con)
        && was.kind == con.kind
        && was.deferrable == con.deferrable
        && was.deferred == con.deferred
        && !rebuilt;
    if !same {
        push(OpKind::DropConstraint {
            table: table.clone(),
            name: name.to_owned(),
            constraint: was.clone(),
        });
        push(OpKind::AddConstraint {
            table: table.clone(),
            name: name.to_owned(),
            constraint: con.clone(),
        });
        return;
    }
    let validated = |c: &Constraint| Constraint {
        definition: bare(c),
        validated: true,
        ..c.clone()
    };
    match (was.validated, con.validated) {
        (false, true) => push(OpKind::ValidateConstraint {
            table: table.clone(),
            name: name.to_owned(),
            constraint: validated(con),
        }),
        (true, false) => push(OpKind::InvalidateConstraint {
            table: table.clone(),
            name: name.to_owned(),
            constraint: validated(was),
        }),
        _ => {}
    }
    if was.comment != con.comment {
        push(OpKind::SetComment {
            target: CommentTarget::Constraint(table.clone(), name.to_owned()),
            from: was.comment.clone(),
            to: con.comment.clone(),
        });
    }
}

/// What [`column_ops`] needs beyond the column's two sides.
struct Context<'s> {
    before: &'s Schema,
    after: &'s Schema,
    /// For a type change, the generated columns it drops and adds back.
    generated: Vec<(String, Column, Column)>,
    /// For a type change, the other tables a foreign key on the column
    /// links it to.
    linked: Vec<QualifiedName>,
}

/// A foreign key's columns on its own table, and those it references,
/// from its definition: `FOREIGN KEY (a, b) REFERENCES s.t(x, y) ...`.
pub(crate) fn foreign_key_columns(definition: &str) -> Option<(Vec<String>, Vec<String>)> {
    let list = |text: &str| -> Option<(Vec<String>, String)> {
        let mut rest = text.strip_prefix('(')?;
        let mut out = Vec::new();
        loop {
            let (word, after) = identifier(rest.trim_start())?;
            out.push(word);
            let after = after.trim_start();
            if let Some(a) = after.strip_prefix(',') {
                rest = a;
            } else {
                return Some((out, after.strip_prefix(')')?.to_owned()));
            }
        }
    };
    let (own, rest) = list(definition.strip_prefix("FOREIGN KEY ")?)?;
    let rest = rest.split_once("REFERENCES ")?.1;
    let (_, rest) = identifier(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (_, rest) = identifier(rest)?;
    let (referenced, _) = list(rest)?;
    Some((own, referenced))
}

/// The other tables a foreign key holding `table`'s `column` links it to,
/// on its own table or on another that references it, among the keys the
/// diff leaves in place, which a type change on the column rebuilds
/// (S30-4). Sorted by name.
fn linked(
    table: &QualifiedName,
    column: &str,
    before: &Schema,
    after: &Schema,
) -> Vec<QualifiedName> {
    let mut out = BTreeSet::new();
    for (t, old) in &before.tables {
        let Some(new) = after.tables.get(t) else {
            continue;
        };
        for (k, constraint) in &old.constraints {
            if new.constraints.get(k) != Some(constraint) {
                continue;
            }
            let (Some(target), Some((own, referenced))) = (
                references(constraint),
                foreign_key_columns(&constraint.definition),
            ) else {
                continue;
            };
            if t == table && own.iter().any(|c| c == column) && target != *table {
                out.insert(target);
            } else if target == *table && referenced.iter().any(|c| c == column) && t != table {
                out.insert(t.clone());
            }
        }
    }
    out.into_iter().collect()
}

/// An identity's options after its column's type changes to `type_name`:
/// Postgres gives the sequence the new type, and moves a minimum or a
/// maximum that was the old type's bound to the new type's.
fn retyped_identity(identity: &Identity, type_name: &str) -> Identity {
    let bounds = |t: &str| match t {
        "smallint" => Some((i64::from(i16::MIN), i64::from(i16::MAX))),
        "integer" => Some((i64::from(i32::MIN), i64::from(i32::MAX))),
        "bigint" => Some((i64::MIN, i64::MAX)),
        _ => None,
    };
    let mut out = identity.clone();
    if let (Some((old_min, old_max)), Some((min, max))) =
        (bounds(&identity.options.type_name), bounds(type_name))
    {
        if out.options.min == old_min {
            out.options.min = min;
        }
        if out.options.max == old_max {
            out.options.max = max;
        }
    }
    out.options.type_name = type_name.to_owned();
    out
}

fn column_ops(
    table: &QualifiedName,
    name: &str,
    was: &Column,
    col: &Column,
    context: Context<'_>,
    push: &mut impl FnMut(OpKind),
) {
    let Context {
        before,
        after,
        generated,
        linked,
    } = context;
    let from_type = ColumnType {
        type_name: was.type_name.clone(),
        collation: was.collation.clone(),
    };
    let to_type = ColumnType {
        type_name: col.type_name.clone(),
        collation: col.collation.clone(),
    };
    let retyped = from_type != to_type;
    // Identity added to a column with a default, or a default put back in
    // its place, is one op that owns the default (R-1199).
    let swap_in = was.identity.is_none() && col.identity.is_some() && was.default.is_some();
    let swap_out = was.identity.is_some() && col.identity.is_none() && col.default.is_some();
    if !swap_in && !swap_out {
        if retyped && was.default.is_some() {
            // A default goes off before a type change and back on after
            // it, so it never has to be cast to the new type.
            push(OpKind::SetDefault {
                table: table.clone(),
                column: name.to_owned(),
                from: was.default.clone(),
                to: None,
            });
            if col.default.is_some() {
                push(OpKind::SetDefault {
                    table: table.clone(),
                    column: name.to_owned(),
                    from: None,
                    to: col.default.clone(),
                });
            }
        } else if was.default != col.default {
            push(OpKind::SetDefault {
                table: table.clone(),
                column: name.to_owned(),
                from: was.default.clone(),
                to: col.default.clone(),
            });
        }
    }
    if retyped {
        push(OpKind::SetType {
            table: table.clone(),
            column: name.to_owned(),
            from: from_type.clone(),
            to: to_type.clone(),
            generated,
            linked,
        });
    }
    if was.not_null != col.not_null {
        push(OpKind::SetNotNull {
            table: table.clone(),
            column: name.to_owned(),
            from: was.not_null,
            to: col.not_null,
        });
    } else if col.not_null && was.not_null_validated != col.not_null_validated {
        // Postgres 18's NOT NULL ... NOT VALID, on one side (R-0528).
        let kind = if col.not_null_validated {
            OpKind::ValidateNotNull {
                table: table.clone(),
                column: name.to_owned(),
            }
        } else {
            OpKind::InvalidateNotNull {
                table: table.clone(),
                column: name.to_owned(),
            }
        };
        push(kind);
    }
    match (&was.identity, &col.identity) {
        (None, Some(identity)) => {
            if let Some(default) = &was.default {
                push(OpKind::ReplaceDefaultWithIdentity(IdentitySwap {
                    table: table.clone(),
                    column: name.to_owned(),
                    default: default.clone(),
                    owned: owned_sequence(before, table, name),
                    identity: identity.clone(),
                    restores: false,
                }));
            } else {
                push(OpKind::AddIdentity {
                    table: table.clone(),
                    column: name.to_owned(),
                    identity: identity.clone(),
                    stored: false,
                    next: None,
                });
            }
        }
        (Some(identity), None) => {
            if let Some(default) = &col.default {
                push(OpKind::ReplaceIdentityWithDefault(IdentitySwap {
                    table: table.clone(),
                    column: name.to_owned(),
                    default: default.clone(),
                    owned: owned_sequence(after, table, name),
                    identity: identity.clone(),
                    restores: false,
                }));
            } else {
                push(OpKind::DropIdentity {
                    table: table.clone(),
                    column: name.to_owned(),
                    identity: identity.clone(),
                    next: None,
                });
            }
        }
        (Some(a), Some(b)) if a != b => {
            // A type change moves the sequence's type and bounds itself
            // (S30-16): what's left is set after it when it widens, on the
            // new type, and before it when it narrows, on the old type, so
            // each value fits the type it's set on.
            let (from, to) = match (
                integer_rank(&from_type.type_name),
                integer_rank(&to_type.type_name),
            ) {
                (Some(x), Some(y)) if x > y => {
                    (a.clone(), retyped_identity(b, &from_type.type_name))
                }
                (Some(_), Some(_)) if retyped => {
                    (retyped_identity(a, &to_type.type_name), b.clone())
                }
                _ => (a.clone(), b.clone()),
            };
            if from != to {
                push(OpKind::SetIdentity {
                    table: table.clone(),
                    column: name.to_owned(),
                    from,
                    to,
                });
            }
        }
        _ => {}
    }
    if was.comment != col.comment {
        push(OpKind::SetComment {
            target: CommentTarget::Column(table.clone(), name.to_owned()),
            from: was.comment.clone(),
            to: col.comment.clone(),
        });
    }
}

/// One object that takes a relation name: a table, an index, or the index
/// behind a key, unique or exclusion constraint.
struct Relation<'m> {
    model: &'m Model,
    what: &'static str,
    fields: Vec<&'m str>,
}

/// Refuses, before any SQL runs, two objects of one schema that share a
/// relation name (R-0547): such as two models' generated unique
/// constraints (`__UNQ_a_b_c__` from table `a`'s `b_c` and table `a_b`'s
/// `c`), or an explicit index name equal to another model's table or
/// index. The error names both models and fields and says to give one an
/// explicit `name`. Tables, indexes and the indexes behind primary keys,
/// unique and exclusion constraints share one namespace in each schema.
pub fn check_names(manifest: &Manifest) -> Result<()> {
    let mut seen: BTreeMap<(String, String), Relation<'_>> = BTreeMap::new();
    for model in &manifest.models {
        let schema = model.schema.clone().unwrap_or_else(|| "public".to_owned());
        let fields_of = |text: &str| -> Vec<&str> {
            model
                .columns
                .iter()
                .filter(|c| mentions(text, &c.name))
                .map(|c| c.field.as_str())
                .collect()
        };
        let mut names: Vec<(String, Relation<'_>)> = vec![(
            model.table.clone(),
            Relation {
                model,
                what: "table",
                fields: Vec::new(),
            },
        )];
        if !model.primary_key.is_empty() {
            names.push((
                crate::ops::pg_object_name(&model.table, None, "pkey"),
                Relation {
                    model,
                    what: "primary key",
                    fields: model
                        .columns
                        .iter()
                        .filter(|c| model.primary_key.contains(&c.name))
                        .map(|c| c.field.as_str())
                        .collect(),
                },
            ));
        }
        for i in &model.indexes {
            names.push((
                i.name.clone(),
                Relation {
                    model,
                    what: "index",
                    fields: fields_of(&i.key),
                },
            ));
        }
        for c in &model.constraints {
            if matches!(c.kind, MetaKind::Unique | MetaKind::Exclude) {
                names.push((
                    c.name.clone(),
                    Relation {
                        model,
                        what: "constraint",
                        fields: fields_of(&c.definition),
                    },
                ));
            }
        }
        for (name, relation) in names {
            let key = (schema.clone(), name);
            if let Some(first) = seen.get(&key) {
                let side = |r: &Relation<'_>| {
                    let mut s = format!("{} `{}` of model `{}`", r.what, key.1, r.model.rust_name);
                    if !r.fields.is_empty() {
                        s.push_str(&format!(
                            " (field{} {})",
                            if r.fields.len() == 1 { "" } else { "s" },
                            r.fields
                                .iter()
                                .map(|f| format!("`{f}`"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    s
                };
                return Err(Error::NameClash {
                    message: format!(
                        "the {} and the {} share the relation name `{}` in schema `{}`, \
                         and Postgres keeps one relation per name in a schema: give one of \
                         them an explicit `name`",
                        side(first),
                        side(&relation),
                        key.1,
                        key.0
                    )
                    .into(),
                });
            }
            seen.insert(key, relation);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
