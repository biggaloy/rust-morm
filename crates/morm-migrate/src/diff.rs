//! The diff: two schemas, read through the catalog reader, into typed
//! [`Op`]s (R-0547, R-0551) that move a database from the first to the
//! second, for the planner ([`crate::plan`]) to order.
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
//! op drops or rebuilds is that op's.
//!
//! [`check_names`] runs on the models before any SQL does: two objects of
//! one schema can't share a relation name.

use std::collections::{BTreeMap, BTreeSet};

use morm_core::manifest::{Manifest, Model};
use morm_core::meta::ConstraintKind as MetaKind;

use crate::error::{Error, Result};
use crate::ops::{ColumnType, CommentTarget, IdentitySwap, Op, OpKind, identifier};
use crate::schema::{
    Column, Constraint, ConstraintKind, Key, QualifiedName, Schema, Sequence, Table,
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

    for (name, table) in &after.tables {
        match before.tables.get(name) {
            None => {
                let (plain, keys) = without_foreign_keys(table);
                push(OpKind::CreateTable {
                    name: name.clone(),
                    table: plain,
                });
                for (c, constraint) in keys {
                    push(OpKind::AddConstraint {
                        table: name.clone(),
                        name: c,
                        constraint,
                    });
                }
            }
            Some(old) => table_ops(name, old, table, before, after, &mut push),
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
            });
        }
    }
    ops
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

fn table_ops(
    name: &QualifiedName,
    old: &Table,
    new: &Table,
    before: &Schema,
    after: &Schema,
    push: &mut impl FnMut(OpKind),
) {
    // Columns a generated expression change rebuilds: dropped and added
    // back, with every constraint and index that names them.
    let mut rebuilt = BTreeSet::new();
    for (c, col) in &new.columns {
        let Some(was) = old.columns.get(c) else {
            push(OpKind::AddColumn {
                table: name.clone(),
                name: c.clone(),
                column: col.clone(),
            });
            continue;
        };
        if was.generated != col.generated {
            rebuilt.insert(c.clone());
            push(OpKind::DropColumn {
                table: name.clone(),
                name: c.clone(),
                column: was.clone(),
            });
            push(OpKind::AddColumn {
                table: name.clone(),
                name: c.clone(),
                column: col.clone(),
            });
            continue;
        }
        column_ops(name, c, was, col, before, after, push);
    }
    for (c, col) in &old.columns {
        if !new.columns.contains_key(c) {
            push(OpKind::DropColumn {
                table: name.clone(),
                name: c.clone(),
                column: col.clone(),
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
                name: held.name.clone(),
                columns: held.columns.clone(),
                definition: format!(
                    "PRIMARY KEY ({})",
                    held.columns
                        .iter()
                        .map(|c| crate::ops::quote(c))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                deferrable: false,
                deferred: false,
                comment: None,
            };
            push(OpKind::ChangePrimaryKey {
                table: name.clone(),
                from,
                to: to.clone(),
            });
        }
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

fn column_ops(
    table: &QualifiedName,
    name: &str,
    was: &Column,
    col: &Column,
    before: &Schema,
    after: &Schema,
    push: &mut impl FnMut(OpKind),
) {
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
            from: from_type,
            to: to_type,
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
                }));
            } else {
                push(OpKind::AddIdentity {
                    table: table.clone(),
                    column: name.to_owned(),
                    identity: identity.clone(),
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
                }));
            } else {
                push(OpKind::DropIdentity {
                    table: table.clone(),
                    column: name.to_owned(),
                    identity: identity.clone(),
                });
            }
        }
        (Some(a), Some(b)) if a != b => push(OpKind::SetIdentity {
            table: table.clone(),
            column: name.to_owned(),
            from: a.clone(),
            to: b.clone(),
        }),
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
                morm_core::names::fit_name(&format!("{}_pkey", model.table)).into_owned(),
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
