//! Fingerprints (R-0595, R-0596, R-0600): the SHA-256 of a schema written
//! in a canonical form of its own, defined here field by field and
//! versioned, never Rust's `Debug` text, so a fingerprint a morm-admin
//! wrote reads the same under a later one, whatever the IR's types or the
//! Rust release (step 32's review 1, S32-8).
//!
//! **Canonical form, version 1.** The first line is `morm-schema 1`. Then
//! each object, in the order below and by its key within each kind, is one
//! line naming it, its kind and then each part of its name, followed by one
//! line per field, two spaces in, its name, a space and its value. A text
//! value is written between `"`, with `"` as `\"`, `\` as `\\` and every
//! character below U+0020 and U+007F as `\u` and four lower-case hex
//! digits; every other character is written as its UTF-8 bytes. A missing
//! value is `null`, a flag `true` or `false`, a number in decimal, a list
//! `[` its items, each followed by `,`, `]`. Every line ends with `\n`.
//! The kinds, in order: `schema`, `extension`, `enum`, `domain`,
//! `composite`, `sequence`, `table` (with its columns, key, held key,
//! constraints and indexes, each as a nested object four spaces in),
//! `view`, `materialized-view`, `routine`, `trigger`, `policy`, `grant`.
//! The fingerprint is `v1:` and the 64 lower-case hex digits of the
//! SHA-256 of that text. A change to any of this is a new version, with its
//! own tag, and the old one is kept, so step 33's gate can still check a
//! fingerprint an older morm-admin wrote.
//!
//! **Managed objects.** [`Schema::objects`] names every object a schema
//! holds, one line each, [`managed`] those of them the chain made or
//! changed, as `meta.json`'s `objects` records them, and
//! [`Schema::restrict`] keeps only the objects a list names, so step 33
//! fingerprints a live database's managed objects alone (R-0600): the
//! parent migration's before an up, and [`read_after`]'s after it. What database A holds of its own before the chain,
//! such as the schema `public`, its comment and grants, and the extension
//! `plpgsql`, is in neither fingerprint until a migration changes it, since
//! an administrator may have locked it down, changed it or dropped it on
//! the live database (step 32's check 4, S32-43). A new object's default
//! grants are in neither too, until a migration grants or revokes them
//! itself: an `ALTER DEFAULT PRIVILEGES` there may keep them from it (step
//! 32's question 10).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::schema::{
    Attribute, Column, Composite, Constraint, ConstraintKind, Domain, Enum, Extension, Generated,
    Grant, Grantee, HeldKey, Identity, Index, Key, MaterializedView, Namespace, OnRelation, Policy,
    QualifiedName, Routine, RoutineKind, RoutineName, Schema, Sequence, SequenceOptions, Table,
    Trigger, View,
};

/// The canonical form's version, which the fingerprint's tag names.
pub const VERSION: u32 = 1;

/// Writes the canonical form.
struct W {
    out: String,
}

fn text(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A value of the canonical form.
enum V<'a> {
    T(&'a str),
    O(Option<&'a str>),
    B(bool),
    N(i64),
    L(Vec<String>),
}

impl W {
    fn head(&mut self, indent: usize, kind: &str, parts: &[&str]) {
        for _ in 0..indent {
            self.out.push(' ');
        }
        self.out.push_str(kind);
        for p in parts {
            self.out.push(' ');
            text(&mut self.out, p);
        }
        self.out.push('\n');
    }

    fn field(&mut self, indent: usize, name: &str, value: V<'_>) {
        for _ in 0..indent + 2 {
            self.out.push(' ');
        }
        self.out.push_str(name);
        self.out.push(' ');
        match value {
            V::T(s) => text(&mut self.out, s),
            V::O(None) => self.out.push_str("null"),
            V::O(Some(s)) => text(&mut self.out, s),
            V::B(b) => self.out.push_str(if b { "true" } else { "false" }),
            V::N(n) => {
                let _ = write!(self.out, "{n}");
            }
            V::L(items) => {
                self.out.push('[');
                for i in &items {
                    text(&mut self.out, i);
                    self.out.push(',');
                }
                self.out.push(']');
            }
        }
        self.out.push('\n');
    }

    fn options(&mut self, indent: usize, o: &SequenceOptions) {
        let SequenceOptions {
            type_name,
            start,
            increment,
            min,
            max,
            cache,
            cycle,
        } = o;
        self.field(indent, "type", V::T(type_name));
        self.field(indent, "start", V::N(*start));
        self.field(indent, "increment", V::N(*increment));
        self.field(indent, "min", V::N(*min));
        self.field(indent, "max", V::N(*max));
        self.field(indent, "cache", V::N(*cache));
        self.field(indent, "cycle", V::B(*cycle));
    }

    fn table(&mut self, name: &QualifiedName, t: &Table) {
        let Table {
            columns,
            primary_key,
            held_key,
            constraints,
            indexes,
            options,
            row_security,
            force_row_security,
            comment,
        } = t;
        self.head(0, "table", &[&name.schema, &name.name]);
        self.field(0, "options", V::L(options.clone()));
        self.field(0, "row_security", V::B(*row_security));
        self.field(0, "force_row_security", V::B(*force_row_security));
        self.field(0, "comment", V::O(comment.as_deref()));
        for (n, c) in columns {
            let Column {
                type_name,
                collation,
                not_null,
                not_null_validated,
                default,
                identity,
                generated,
                comment,
            } = c;
            self.head(2, "column", &[n]);
            self.field(2, "type", V::T(type_name));
            self.field(2, "collation", V::O(collation.as_deref()));
            self.field(2, "not_null", V::B(*not_null));
            self.field(2, "not_null_validated", V::B(*not_null_validated));
            self.field(2, "default", V::O(default.as_deref()));
            match identity {
                None => self.field(2, "identity", V::O(None)),
                Some(Identity { always, options }) => {
                    self.field(
                        2,
                        "identity",
                        V::T(if *always { "always" } else { "by default" }),
                    );
                    self.options(4, options);
                }
            }
            match generated {
                None => self.field(2, "generated", V::O(None)),
                Some(Generated { expression, stored }) => {
                    self.field(2, "generated", V::T(expression));
                    self.field(2, "stored", V::B(*stored));
                }
            }
            self.field(2, "comment", V::O(comment.as_deref()));
        }
        if let Some(Key {
            name,
            columns,
            definition,
            deferrable,
            deferred,
            comment,
        }) = primary_key
        {
            self.head(2, "key", &[name]);
            self.field(2, "columns", V::L(columns.clone()));
            self.field(2, "definition", V::T(definition));
            self.field(2, "deferrable", V::B(*deferrable));
            self.field(2, "deferred", V::B(*deferred));
            self.field(2, "comment", V::O(comment.as_deref()));
        }
        if let Some(HeldKey {
            name,
            columns,
            parent,
            parent_key,
            comment,
        }) = held_key
        {
            self.head(2, "held-key", &[name]);
            self.field(2, "columns", V::L(columns.clone()));
            self.field(2, "parent_schema", V::T(&parent.schema));
            self.field(2, "parent", V::T(&parent.name));
            self.field(2, "parent_key", V::T(parent_key));
            self.field(2, "comment", V::O(comment.as_deref()));
        }
        for (n, c) in constraints {
            let Constraint {
                kind,
                definition,
                deferrable,
                deferred,
                validated,
                comment,
            } = c;
            self.head(2, "constraint", &[n]);
            self.field(
                2,
                "kind",
                V::T(match kind {
                    ConstraintKind::Unique => "unique",
                    ConstraintKind::Check => "check",
                    ConstraintKind::ForeignKey => "foreign key",
                    ConstraintKind::Exclude => "exclude",
                }),
            );
            self.field(2, "definition", V::T(definition));
            self.field(2, "deferrable", V::B(*deferrable));
            self.field(2, "deferred", V::B(*deferred));
            self.field(2, "validated", V::B(*validated));
            self.field(2, "comment", V::O(comment.as_deref()));
        }
        for (n, i) in indexes {
            self.index(2, n, i);
        }
    }

    fn index(&mut self, indent: usize, name: &str, i: &Index) {
        let Index {
            definition,
            comment,
        } = i;
        self.head(indent, "index", &[name]);
        self.field(indent, "definition", V::T(definition));
        self.field(indent, "comment", V::O(comment.as_deref()));
    }
}

fn grantee(g: &Grantee) -> String {
    match g {
        Grantee::Public => "public".to_owned(),
        Grantee::Owner => "owner".to_owned(),
        Grantee::Role(r) => format!("role:{r}"),
    }
}

/// The parts that name a grant: its object, grantee and privilege.
fn grant_parts(g: &Grant) -> Vec<String> {
    let Grant {
        kind,
        schema,
        name,
        column,
        arguments,
        grantee: who,
        privilege,
        grantable,
    } = g;
    let opt = |o: &Option<String>| o.clone().unwrap_or_else(|| "-".to_owned());
    vec![
        kind.clone(),
        schema.clone(),
        opt(name),
        opt(column),
        opt(arguments),
        grantee(who),
        privilege.clone(),
        if *grantable { "grantable" } else { "-" }.to_owned(),
    ]
}

/// One line naming an object: its kind and each part of its name, as the
/// canonical form's head line writes them.
fn line(kind: &str, parts: &[&str]) -> String {
    let mut out = kind.to_owned();
    for p in parts {
        out.push(' ');
        text(&mut out, p);
    }
    out
}

impl Schema {
    /// This schema in the canonical form, version 1, as the module's doc
    /// defines it.
    pub fn canonical(&self) -> String {
        let Schema {
            schemas,
            extensions,
            enums,
            domains,
            composites,
            sequences,
            tables,
            views,
            materialized_views,
            routines,
            triggers,
            policies,
            grants,
        } = self;
        let mut w = W {
            out: format!("morm-schema {VERSION}\n"),
        };
        for (n, Namespace { comment }) in schemas {
            w.head(0, "schema", &[n]);
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for (n, Extension { schema }) in extensions {
            w.head(0, "extension", &[n]);
            w.field(0, "schema", V::T(schema));
        }
        for (n, Enum { labels, comment }) in enums {
            w.head(0, "enum", &[&n.schema, &n.name]);
            w.field(0, "labels", V::L(labels.clone()));
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for (n, d) in domains {
            let Domain {
                base_type,
                collation,
                not_null,
                default,
                checks,
                comment,
            } = d;
            w.head(0, "domain", &[&n.schema, &n.name]);
            w.field(0, "base_type", V::T(base_type));
            w.field(0, "collation", V::O(collation.as_deref()));
            w.field(0, "not_null", V::B(*not_null));
            w.field(0, "default", V::O(default.as_deref()));
            for (c, def) in checks {
                w.head(2, "check", &[c]);
                w.field(2, "definition", V::T(def));
            }
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for (
            n,
            Composite {
                attributes,
                comment,
            },
        ) in composites
        {
            w.head(0, "composite", &[&n.schema, &n.name]);
            for Attribute {
                name,
                type_name,
                collation,
            } in attributes
            {
                w.head(2, "attribute", &[name]);
                w.field(2, "type", V::T(type_name));
                w.field(2, "collation", V::O(collation.as_deref()));
            }
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for (n, s) in sequences {
            let Sequence {
                options,
                owned_by,
                comment,
            } = s;
            w.head(0, "sequence", &[&n.schema, &n.name]);
            w.options(0, options);
            match owned_by {
                None => w.field(0, "owned_by", V::O(None)),
                Some((t, c)) => w.field(
                    0,
                    "owned_by",
                    V::L(vec![t.schema.clone(), t.name.clone(), c.clone()]),
                ),
            }
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for (n, t) in tables {
            w.table(n, t);
        }
        for (n, v) in views {
            let View {
                definition,
                options,
                comment,
            } = v;
            w.head(0, "view", &[&n.schema, &n.name]);
            w.field(0, "definition", V::T(definition));
            w.field(0, "options", V::L(options.clone()));
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for (n, m) in materialized_views {
            let MaterializedView {
                definition,
                options,
                indexes,
                comment,
            } = m;
            w.head(0, "materialized-view", &[&n.schema, &n.name]);
            w.field(0, "definition", V::T(definition));
            w.field(0, "options", V::L(options.clone()));
            w.field(0, "comment", V::O(comment.as_deref()));
            for (i, idx) in indexes {
                w.index(2, i, idx);
            }
        }
        for (n, r) in routines {
            let RoutineName {
                schema,
                name,
                arguments,
            } = n;
            let Routine {
                kind,
                definition,
                comment,
                security_definer,
                config,
            } = r;
            w.head(0, "routine", &[schema, name, arguments]);
            w.field(
                0,
                "kind",
                V::T(match kind {
                    RoutineKind::Function => "function",
                    RoutineKind::Procedure => "procedure",
                }),
            );
            w.field(0, "definition", V::T(definition));
            w.field(0, "comment", V::O(comment.as_deref()));
            w.field(0, "security_definer", V::B(*security_definer));
            w.field(0, "config", V::L(config.clone()));
        }
        for (OnRelation { relation, name }, t) in triggers {
            let Trigger {
                definition,
                enabled,
                comment,
            } = t;
            w.head(0, "trigger", &[&relation.schema, &relation.name, name]);
            w.field(0, "definition", V::T(definition));
            w.field(0, "enabled", V::T(&enabled.to_string()));
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for (OnRelation { relation, name }, p) in policies {
            let Policy {
                permissive,
                command,
                roles,
                using,
                with_check,
                comment,
            } = p;
            w.head(0, "policy", &[&relation.schema, &relation.name, name]);
            w.field(0, "permissive", V::B(*permissive));
            w.field(0, "command", V::T(command));
            w.field(0, "roles", V::L(roles.clone()));
            w.field(0, "using", V::O(using.as_deref()));
            w.field(0, "with_check", V::O(with_check.as_deref()));
            w.field(0, "comment", V::O(comment.as_deref()));
        }
        for g in grants {
            let parts = grant_parts(g);
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
            w.head(0, "grant", &parts);
        }
        w.out
    }

    /// Its fingerprint (R-0595, R-0592): `v1:` and the 64 hex digits of the
    /// SHA-256 of [`Schema::canonical`], so two databases that read the
    /// same give the same fingerprint, and any difference the reader sees
    /// gives another. `schema_before` and `schema_after` in `meta.json`
    /// are fingerprints of what the chain manages ([`managed`]) of database
    /// A before and after a migration's up, and step 33 builds the same on
    /// the live database, restricted ([`Schema::restrict`]) to the parent
    /// migration's `objects` for `schema_before`, and to [`read_after`]'s
    /// for `schema_after`.
    pub fn fingerprint(&self) -> String {
        let mut out = format!("v{VERSION}:");
        for b in morm_core::names::sha256(self.canonical().as_bytes()) {
            let _ = write!(out, "{b:02x}");
        }
        out
    }

    /// Every object it holds, one line each, sorted: its kind and the parts
    /// of its name as the canonical form's head line writes them. A table's
    /// columns, key, constraints and indexes are the table's; a grant is an
    /// object of its own, named by its object, grantee and privilege.
    pub fn objects(&self) -> Vec<String> {
        let mut out = BTreeSet::new();
        for n in self.schemas.keys() {
            out.insert(line("schema", &[n]));
        }
        for n in self.extensions.keys() {
            out.insert(line("extension", &[n]));
        }
        let q = |kind: &str, n: &QualifiedName| line(kind, &[&n.schema, &n.name]);
        out.extend(self.enums.keys().map(|n| q("enum", n)));
        out.extend(self.domains.keys().map(|n| q("domain", n)));
        out.extend(self.composites.keys().map(|n| q("composite", n)));
        out.extend(self.sequences.keys().map(|n| q("sequence", n)));
        out.extend(self.tables.keys().map(|n| q("table", n)));
        out.extend(self.views.keys().map(|n| q("view", n)));
        out.extend(
            self.materialized_views
                .keys()
                .map(|n| q("materialized-view", n)),
        );
        for n in self.routines.keys() {
            out.insert(line("routine", &[&n.schema, &n.name, &n.arguments]));
        }
        for o in self.triggers.keys() {
            out.insert(line(
                "trigger",
                &[&o.relation.schema, &o.relation.name, &o.name],
            ));
        }
        for o in self.policies.keys() {
            out.insert(line(
                "policy",
                &[&o.relation.schema, &o.relation.name, &o.name],
            ));
        }
        for g in &self.grants {
            let parts = grant_parts(g);
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
            out.insert(line("grant", &parts));
        }
        out.into_iter().collect()
    }

    /// This schema with only the objects `objects` names, as
    /// [`Schema::objects`] names them: what step 33 fingerprints on a live
    /// database, so an object the chain doesn't manage can't fail its gate
    /// (R-0600).
    pub fn restrict(&self, objects: &[String]) -> Schema {
        let keep: BTreeSet<&str> = objects.iter().map(String::as_str).collect();
        let has = |l: String| keep.contains(l.as_str());
        let q = |kind: &str, n: &QualifiedName| has(line(kind, &[&n.schema, &n.name]));
        let mut s = self.clone();
        s.schemas.retain(|n, _| has(line("schema", &[n])));
        s.extensions.retain(|n, _| has(line("extension", &[n])));
        s.enums.retain(|n, _| q("enum", n));
        s.domains.retain(|n, _| q("domain", n));
        s.composites.retain(|n, _| q("composite", n));
        s.sequences.retain(|n, _| q("sequence", n));
        s.tables.retain(|n, _| q("table", n));
        s.views.retain(|n, _| q("view", n));
        s.materialized_views
            .retain(|n, _| q("materialized-view", n));
        s.routines
            .retain(|n, _| has(line("routine", &[&n.schema, &n.name, &n.arguments])));
        s.triggers.retain(|o, _| {
            has(line(
                "trigger",
                &[&o.relation.schema, &o.relation.name, &o.name],
            ))
        });
        s.policies.retain(|o, _| {
            has(line(
                "policy",
                &[&o.relation.schema, &o.relation.name, &o.name],
            ))
        });
        s.grants.retain(|g| {
            let parts = grant_parts(g);
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
            has(line("grant", &parts))
        });
        s
    }
}

/// The canonical form's objects: each head line with the lines under it.
fn blocks(text: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut out: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut at: Option<String> = None;
    for l in text.lines().skip(1) {
        if l.starts_with(' ') {
            if let Some(h) = &at {
                out.entry(h.clone()).or_default().push(l.to_owned());
            }
        } else {
            at = Some(l.to_owned());
            out.entry(l.to_owned()).or_default();
        }
    }
    out
}

/// To whom `head` is a grant that Postgres gives a new object by itself: its
/// owner, or `PUBLIC` for a function or a type. Another database may not
/// give it, after an `ALTER DEFAULT PRIVILEGES` there.
fn default_to(head: &str) -> Option<Grantee> {
    let rest = head.strip_prefix("grant \"")?;
    let kind = rest.split('"').next().unwrap_or_default();
    let mut last = rest.rsplit("\" \"");
    let plain = last.next() == Some("-\"");
    match last.nth(1) {
        Some("owner") if plain && kind != "column" => Some(Grantee::Owner),
        Some("public") if plain && ["function", "procedure", "type"].contains(&kind) => {
            Some(Grantee::Public)
        }
        _ => None,
    }
}

/// Of [`Schema::objects`], the grants to `PUBLIC` that Postgres gives by
/// itself: on a database that was told not to, those the chain grants
/// itself, [`managed`]'s `granted`.
pub(crate) fn granted(schema: &Schema) -> BTreeSet<String> {
    let all = schema.objects().into_iter();
    all.filter(|o| default_to(o) == Some(Grantee::Public))
        .collect()
}

/// The grants Postgres gives each function and type of `schema` by itself,
/// whether it holds them or not.
fn defaults(schema: &Schema) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut add = |kind: &str, n: &QualifiedName, arguments: Option<&String>, privilege: &str| {
        for grantee in [Grantee::Public, Grantee::Owner] {
            let parts = grant_parts(&Grant {
                kind: kind.to_owned(),
                schema: n.schema.clone(),
                name: Some(n.name.clone()),
                column: None,
                arguments: arguments.cloned(),
                grantee,
                privilege: privilege.to_owned(),
                grantable: false,
            });
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
            out.insert(line("grant", &parts));
        }
    };
    for (n, r) in &schema.routines {
        let kind = match r.kind {
            RoutineKind::Function => "function",
            RoutineKind::Procedure => "procedure",
        };
        let name = QualifiedName::new(&n.schema, &n.name);
        add(kind, &name, Some(&n.arguments), "EXECUTE");
    }
    let (enums, domains) = (schema.enums.keys(), schema.domains.keys());
    for n in enums.chain(domains).chain(schema.composites.keys()) {
        add("type", n, None, "USAGE");
    }
    out
}

/// The objects the chain manages once a migration's up has taken database A
/// from `before` to `after`, named as [`Schema::objects`] names them: each
/// of `parents`, those its parent's up left managed, that's still there,
/// and each that the up made or changed. So one a fresh database has of its
/// own, which no migration changed, isn't among them (S32-43).
///
/// Nor is a grant Postgres gives a new object by itself, its owner's and
/// `PUBLIC`'s on a function or a type, since an administrator's `ALTER
/// DEFAULT PRIVILEGES` may keep it from one. One to `PUBLIC` the chain grants
/// itself, which `granted` names, is. So is one on a function or a type that
/// the chain takes away, though `after` doesn't hold it, so that one granted
/// again by hand is seen.
pub fn managed(
    before: &Schema,
    after: &Schema,
    parents: &[String],
    granted: &BTreeSet<String>,
) -> Vec<String> {
    let parents: BTreeSet<&str> = parents.iter().map(String::as_str).collect();
    let before = blocks(&before.canonical());
    let now = blocks(&after.canonical());
    let mut out: BTreeSet<String> = defaults(after)
        .into_iter()
        .filter(|head| !now.contains_key(head))
        .collect();
    out.extend(
        now.into_iter()
            .filter(|(head, lines)| {
                if default_to(head).is_some() {
                    granted.contains(head)
                } else {
                    parents.contains(head.as_str()) || before.get(head) != Some(lines)
                }
            })
            .map(|(head, _)| head),
    );
    out.into_iter().collect()
}

/// What the read after a migration's up, and the one before its down, is
/// restricted to (R-0600, R-0601): its own `objects` and its `parents`', so
/// that one it drops is seen when it's still there. Of its parent's, a grant
/// Postgres gives by itself is left out: its own says which of those the
/// chain still manages, and a function made again has the others anew.
pub fn read_after(objects: &[String], parents: &[String]) -> Vec<String> {
    let parents = parents.iter().filter(|o| default_to(o).is_none());
    objects.iter().chain(parents).cloned().collect()
}

/// A head line for a person: its kind, then its name's parts joined by
/// `.`, and a grant as what it grants on what to whom.
fn readable(head: &str) -> String {
    let (kind, rest) = head.split_once(' ').unwrap_or((head, ""));
    let parts: Vec<String> = rest
        .split("\" \"")
        .map(|p| {
            p.trim_matches('"')
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        })
        .collect();
    if kind == "grant" && parts.len() == 8 {
        let mut on = format!("{} {}.{}", parts[0], parts[1], parts[2]);
        if parts[3] != "-" {
            on.push_str(&format!(" ({})", parts[3]));
        }
        if parts[4] != "-" {
            on.push_str(&format!("({})", parts[4]));
        }
        let who = parts[5].strip_prefix("role:").unwrap_or(&parts[5]);
        return format!("grant of {} on {on} to {who}", parts[6]);
    }
    format!("{kind} {}", parts.join("."))
}

/// What differs between `got` and `want`, one line per object, each naming
/// it and, for a table, the parts of it that differ: what `makemigrations`
/// names when the up doesn't reach the models or the down doesn't return to
/// the schema before (S32-2, S32-3).
pub fn differences(got: &Schema, want: &Schema) -> Vec<String> {
    let (g, w) = (blocks(&got.canonical()), blocks(&want.canonical()));
    let mut out = Vec::new();
    for (head, lines) in &w {
        match g.get(head) {
            None => out.push(format!("{} is missing", readable(head))),
            Some(have) if have != lines => {
                // The nested objects and fields that differ.
                let parts = |ls: &Vec<String>| -> BTreeSet<String> {
                    let mut set = BTreeSet::new();
                    let mut sub: Option<String> = None;
                    for l in ls {
                        let t = l.trim_start();
                        let depth = l.len() - t.len();
                        const NESTED: [&str; 7] = [
                            "column ",
                            "key ",
                            "held-key ",
                            "constraint ",
                            "index ",
                            "check ",
                            "attribute ",
                        ];
                        if depth == 2 && NESTED.iter().any(|k| t.starts_with(k)) {
                            sub = Some(t.to_owned());
                        } else if depth == 2 {
                            sub = None;
                        }
                        let key = sub
                            .clone()
                            .unwrap_or_else(|| t.split_once(' ').map_or(t, |(k, _)| k).to_owned());
                        set.insert(format!("{key}\u{0}{l}"));
                    }
                    set
                };
                let (a, b) = (parts(have), parts(lines));
                let mut which: BTreeSet<String> = BTreeSet::new();
                for x in a.symmetric_difference(&b) {
                    which.insert(x.split('\u{0}').next().unwrap_or("").to_owned());
                }
                let which: Vec<String> = which.into_iter().map(|s| readable(&s)).collect();
                out.push(format!("{} differs ({})", readable(head), which.join(", ")));
            }
            Some(_) => {}
        }
    }
    for head in g.keys() {
        if !w.contains_key(head) {
            out.push(format!("{} is there and shouldn't be", readable(head)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample() -> Schema {
        let mut s = Schema::default();
        s.schemas.insert(
            "app".into(),
            Namespace {
                comment: Some("é \"q\"\n".into()),
            },
        );
        let mut t = Table::default();
        t.columns.insert(
            "id".into(),
            Column {
                type_name: "bigint".into(),
                collation: None,
                not_null: true,
                not_null_validated: true,
                default: None,
                identity: Some(Identity {
                    always: false,
                    options: SequenceOptions {
                        type_name: "bigint".into(),
                        start: 1,
                        increment: 1,
                        min: 1,
                        max: i64::MAX,
                        cache: 1,
                        cycle: false,
                    },
                }),
                generated: None,
                comment: None,
            },
        );
        t.primary_key = Some(Key {
            name: "t_pkey".into(),
            columns: vec!["id".into()],
            definition: "PRIMARY KEY (id)".into(),
            deferrable: false,
            deferred: false,
            comment: None,
        });
        s.tables.insert(QualifiedName::new("app", "t"), t);
        s.grants.insert(Grant {
            kind: "table".into(),
            schema: "app".into(),
            name: Some("t".into()),
            column: None,
            arguments: None,
            grantee: Grantee::Role("reader".into()),
            privilege: "SELECT".into(),
            grantable: false,
        });
        s
    }

    // The canonical form is pinned: a change to how it writes a schema
    // changes this hash, and so needs a new version (S32-8).
    // covers: R-0595, R-0596
    #[test]
    fn the_fingerprint_is_a_versioned_hash_of_a_fixed_form() {
        let s = sample();
        assert_eq!(
            s.canonical(),
            "morm-schema 1\n\
             schema \"app\"\n  comment \"é \\\"q\\\"\\u000a\"\n\
             table \"app\" \"t\"\n  options []\n  row_security false\n  \
             force_row_security false\n  comment null\n  \
             column \"id\"\n    type \"bigint\"\n    collation null\n    not_null true\n    \
             not_null_validated true\n    default null\n    identity \"by default\"\n      \
             type \"bigint\"\n      start 1\n      increment 1\n      min 1\n      \
             max 9223372036854775807\n      cache 1\n      cycle false\n    \
             generated null\n    comment null\n  \
             key \"t_pkey\"\n    columns [\"id\",]\n    definition \"PRIMARY KEY (id)\"\n    \
             deferrable false\n    deferred false\n    comment null\n\
             grant \"table\" \"app\" \"t\" \"-\" \"-\" \"role:reader\" \"SELECT\" \"-\"\n"
        );
        let fp = s.fingerprint();
        assert_eq!(
            fp,
            "v1:12aee0cdfb1f647c5639312218e7b91b13607f4793c57c9fc26e7d6a2a65aa28"
        );
        let mut other = s.clone();
        other
            .tables
            .get_mut(&QualifiedName::new("app", "t"))
            .unwrap()
            .comment = Some("c".into());
        assert_ne!(other.fingerprint(), fp);
        assert_eq!(Schema::default().fingerprint().len(), 67);
    }

    /// A schema with one of every kind the IR holds, each field set to
    /// something other than its default.
    fn every_kind() -> Schema {
        let q = |n: &str| QualifiedName::new("app", n);
        let c = |t: &str| Some(t.to_owned());
        let on = |t: &str, n: &str| OnRelation {
            relation: QualifiedName::new("app", t),
            name: n.into(),
        };
        let options = SequenceOptions {
            type_name: "integer".into(),
            start: 5,
            increment: -2,
            min: -9,
            max: 9,
            cache: 3,
            cycle: true,
        };
        let index = |d: &str| Index {
            definition: d.into(),
            comment: Some("ic".into()),
        };
        let mut s = sample();
        s.extensions.insert(
            "ltree".into(),
            Extension {
                schema: "app".into(),
            },
        );
        s.enums.insert(
            q("mood"),
            Enum {
                labels: vec!["sad".into(), "o\"k".into()],
                comment: c("ec"),
            },
        );
        s.domains.insert(
            q("pos"),
            Domain {
                base_type: "text".into(),
                collation: c("pg_catalog.\"C\""),
                not_null: true,
                default: c("'a'::text"),
                checks: BTreeMap::from([("pos_check".into(), "CHECK (VALUE <> '')".into())]),
                comment: c("dc"),
            },
        );
        s.composites.insert(
            q("pair"),
            Composite {
                attributes: vec![Attribute {
                    name: "a".into(),
                    type_name: "text".into(),
                    collation: c("pg_catalog.\"C\""),
                }],
                comment: c("cc"),
            },
        );
        s.sequences.insert(
            q("t_n_seq"),
            Sequence {
                options: options.clone(),
                owned_by: Some((q("t"), "n".into())),
                comment: c("sc"),
            },
        );
        let t = s.tables.get_mut(&q("t")).unwrap();
        t.columns.insert(
            "g".into(),
            Column {
                type_name: "text".into(),
                collation: c("pg_catalog.\"C\""),
                not_null: true,
                not_null_validated: false,
                default: None,
                identity: None,
                generated: Some(Generated {
                    expression: "(id)::text".into(),
                    stored: true,
                }),
                comment: c("gc"),
            },
        );
        t.columns.insert(
            "n".into(),
            Column {
                type_name: "integer".into(),
                collation: None,
                not_null: false,
                not_null_validated: false,
                default: c("1"),
                identity: Some(Identity {
                    always: true,
                    options,
                }),
                generated: None,
                comment: None,
            },
        );
        t.constraints.insert(
            "t_u".into(),
            Constraint {
                kind: ConstraintKind::Unique,
                definition: "UNIQUE (n)".into(),
                deferrable: true,
                deferred: true,
                validated: false,
                comment: c("uc"),
            },
        );
        t.indexes.insert(
            "t_i".into(),
            index("CREATE INDEX t_i ON app.t USING btree (n)"),
        );
        t.options = vec!["fillfactor=70".into()];
        t.row_security = true;
        t.force_row_security = true;
        t.comment = c("tc");
        s.tables.insert(
            q("part"),
            Table {
                held_key: Some(HeldKey::new("part_pkey", &["id"], q("t"), "t_pkey")),
                ..Table::default()
            },
        );
        s.views.insert(
            q("v"),
            View {
                definition: " SELECT 1;".into(),
                options: vec!["security_barrier=true".into()],
                comment: c("vc"),
            },
        );
        s.materialized_views.insert(
            q("m"),
            MaterializedView {
                definition: " SELECT 1 AS a;".into(),
                options: vec!["fillfactor=70".into()],
                indexes: BTreeMap::from([(
                    "m_i".into(),
                    index("CREATE INDEX m_i ON app.m USING btree (a)"),
                )]),
                comment: c("mc"),
            },
        );
        s.routines.insert(
            RoutineName {
                schema: "app".into(),
                name: "f".into(),
                arguments: "integer".into(),
            },
            Routine {
                kind: RoutineKind::Function,
                definition: "CREATE FUNCTION ...".into(),
                comment: c("rc"),
                security_definer: true,
                config: vec!["search_path=app".into()],
            },
        );
        s.triggers.insert(
            on("t", "tg"),
            Trigger {
                definition: "CREATE TRIGGER tg ...".into(),
                enabled: 'D',
                comment: c("tgc"),
            },
        );
        s.policies.insert(
            on("t", "p"),
            Policy {
                permissive: false,
                command: "r".into(),
                roles: vec!["public".into(), "reader".into()],
                using: c("(id > 0)"),
                with_check: c("true"),
                comment: c("pc"),
            },
        );
        s.grants.insert(Grant {
            kind: "function".into(),
            schema: "app".into(),
            name: c("f"),
            column: None,
            arguments: c("integer"),
            grantee: Grantee::Public,
            privilege: "EXECUTE".into(),
            grantable: true,
        });
        s.grants.insert(Grant {
            kind: "column".into(),
            schema: "app".into(),
            name: c("t"),
            column: c("n"),
            arguments: None,
            grantee: Grantee::Owner,
            privilege: "UPDATE".into(),
            grantable: false,
        });
        s
    }

    // The canonical form of every kind of object is pinned, not a table's
    // alone, so a change to how any is written needs a new version
    // (S32-30).
    // covers: R-0595
    #[test]
    fn every_kinds_form_is_pinned() {
        let s = every_kind();
        // A kind, or a table's part, the IR gains later is added above.
        let Schema {
            schemas,
            extensions,
            enums,
            domains,
            composites,
            sequences,
            tables,
            views,
            materialized_views,
            routines,
            triggers,
            policies,
            grants,
        } = &s;
        for n in [
            schemas.len(),
            extensions.len(),
            enums.len(),
            domains.len(),
            composites.len(),
            sequences.len(),
            tables.len(),
            views.len(),
            materialized_views.len(),
            routines.len(),
            triggers.len(),
            policies.len(),
            grants.len(),
        ] {
            assert!(n > 0);
        }
        assert_eq!(
            s.fingerprint(),
            "v1:df3adc81345db587cd3e9a3214465f6311f40d09466dc78869e26bcb10b2a00a",
            "{}",
            s.canonical()
        );
        assert_eq!(s.restrict(&s.objects()), s);
    }

    // S32-43: what a fresh database has of its own isn't the chain's until a
    // migration changes it, and then stays the chain's.
    // covers: R-0595
    #[test]
    fn what_a_database_has_of_its_own_is_managed_once_a_migration_changes_it() {
        let fresh = |comment: &str| {
            let mut s = Schema::default();
            s.schemas.insert(
                "public".into(),
                Namespace {
                    comment: Some(comment.into()),
                },
            );
            s.extensions.insert(
                "plpgsql".into(),
                Extension {
                    schema: "pg_catalog".into(),
                },
            );
            s
        };
        let with_table = |comment: &str| Schema {
            schemas: [sample().schemas, fresh(comment).schemas]
                .into_iter()
                .flatten()
                .collect(),
            extensions: fresh(comment).extensions,
            ..sample()
        };
        let none = BTreeSet::new();
        let first = managed(&fresh("own"), &with_table("own"), &[], &none);
        assert_eq!(first, sample().objects());
        let public = "schema \"public\"".to_owned();
        let second = managed(&with_table("own"), &with_table("mine"), &first, &none);
        assert!(second.contains(&public), "{second:?}");
        assert!(!second.iter().any(|o| o.contains("plpgsql")), "{second:?}");
        let third = managed(&with_table("mine"), &with_table("mine"), &second, &none);
        assert_eq!(third, second);
        // One the up dropped is gone.
        assert!(managed(&with_table("mine"), &sample(), &second, &none) == first);
    }

    // Restricted to its own objects a schema reads the same; a live
    // database's other objects are left out (R-0600).
    // covers: R-0595
    #[test]
    fn restricting_to_the_chains_objects_leaves_out_the_rest() {
        let s = sample();
        let objects = s.objects();
        assert_eq!(
            objects,
            [
                "grant \"table\" \"app\" \"t\" \"-\" \"-\" \"role:reader\" \"SELECT\" \"-\"",
                "schema \"app\"",
                "table \"app\" \"t\"",
            ]
        );
        assert_eq!(s.restrict(&objects), s);
        let mut live = s.clone();
        live.tables
            .insert(QualifiedName::new("app", "by_hand"), Table::default());
        live.views.insert(
            QualifiedName::new("app", "v"),
            View {
                definition: "SELECT 1".into(),
                options: Vec::new(),
                comment: None,
            },
        );
        live.grants.insert(Grant {
            kind: "table".into(),
            schema: "app".into(),
            name: Some("t".into()),
            column: None,
            arguments: None,
            grantee: Grantee::Role("dba".into()),
            privilege: "SELECT".into(),
            grantable: false,
        });
        assert_eq!(live.restrict(&objects).fingerprint(), s.fingerprint());
        // The read before a migration's up takes its parent's objects: with
        // its own, a table it drops is left out, and `schema_before` never
        // matches (S32-24). After it, its own and its parent's: a table it
        // should have dropped is seen.
        let mut before = s.clone();
        before
            .tables
            .insert(QualifiedName::new("app", "dropped"), Table::default());
        let (parents, own) = (before.objects(), s.objects());
        assert_eq!(
            before.restrict(&parents).fingerprint(),
            before.fingerprint()
        );
        assert_ne!(before.restrict(&own).fingerprint(), before.fingerprint());
        let both = [parents, own].concat();
        assert_eq!(s.restrict(&both).fingerprint(), s.fingerprint());
        assert_ne!(before.restrict(&both).fingerprint(), s.fingerprint());
    }
}
