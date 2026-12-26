//! The catalog reader: reads a database's schema into the [`Schema`] IR
//! through Postgres's own catalog functions (`pg_get_viewdef`,
//! `pg_get_functiondef`, `pg_get_triggerdef`, `pg_get_constraintdef`,
//! `pg_get_indexdef`, `pg_get_expr`, `format_type`), so Postgres normalizes
//! every definition, and a scratch database built from models and one built
//! by replaying a chain read through the same queries (R-0546).
//!
//! It reads with `search_path` set to empty for its own transaction, so every
//! name Postgres prints is schema-qualified, whatever the connection's
//! `search_path` is, and reads the same on every database. Every other
//! setting that changes how Postgres prints a constant, a name or an
//! expression is pinned for the read too, to the values in [`PINNED`], and
//! put back afterwards, so the reader reads the same whatever the session's,
//! the role's or the database's settings are (R-0546). It reads every
//! schema but Postgres's own and morm's ledger, `_morm`, and leaves out every
//! object an extension owns.
//!
//! What a child or a partition holds from its parent is read once, on the
//! table it was created on (R-1174): a constraint with `coninhcount > 0` or
//! `conparentid <> 0`, and an index with a parent index in `pg_inherits`,
//! are left out of the table that holds them, and Postgres 18's `NOT NULL`
//! rows are never objects, nullability being a column's `attnotnull`, with,
//! on 18, whether its `NOT NULL` is validated. A
//! partition's held key is recorded on it as [`HeldKey`] (R-1183), and a
//! partition's column reads with no identity (R-1187). Enum labels come from
//! `pg_enum` by `enumsortorder`, never through `enum_range` or a cast, so the
//! reader works inside a transaction after `ALTER TYPE ... ADD VALUE`
//! (R-0986).

use std::collections::{BTreeMap, HashMap};

use tokio_postgres::types::{FromSql, Kind, Type};
use tokio_postgres::{Client, IsolationLevel, Row, Transaction};

use crate::error::Result;
use crate::schema::{
    Attribute, Column, Composite, Constraint, ConstraintKind, Domain, Enum, Extension, Generated,
    Grant, Grantee, HeldKey, Identity, Index, Key, MaterializedView, Namespace, OnRelation, Policy,
    QualifiedName, Routine, RoutineKind, RoutineName, Schema, Sequence, SequenceOptions, Table,
    Trigger, View,
};

/// The schemas the reader reads, for a query naming `pg_namespace` as `n`:
/// every one but Postgres's own, temporary schemas and `_morm`. It holds no
/// backslash and no `LIKE`, so it reads the same whatever the session's
/// `standard_conforming_strings` is.
const USER_NS: &str = "n.nspname NOT IN ('pg_catalog', 'information_schema', 'pg_toast', '_morm') \
     AND left(n.nspname, 8) <> 'pg_temp_' AND left(n.nspname, 14) <> 'pg_toast_temp_'";

/// Leaves out an object an extension owns: `catalog` is its catalog, `oid`
/// the expression for its OID.
fn not_extension(catalog: &str, oid: &str) -> String {
    format!(
        "NOT EXISTS (SELECT 1 FROM pg_depend e WHERE e.classid = '{catalog}'::regclass \
         AND e.objid = {oid} AND e.deptype = 'e')"
    )
}

/// The collation `oid` names, qualified, when it isn't 0 or `type_oid`'s
/// own collation.
fn collation(oid: &str, type_oid: &str) -> String {
    format!(
        "CASE WHEN {oid} <> 0 AND {oid} <> (SELECT ty.typcollation FROM pg_type ty \
         WHERE ty.oid = {type_oid}) THEN (SELECT quote_ident(cn.nspname) || '.' || \
         quote_ident(co.collname) FROM pg_collation co JOIN pg_namespace cn ON cn.oid = \
         co.collnamespace WHERE co.oid = {oid}) END"
    )
}

/// Reads the database `client` is connected to, in a read-only `REPEATABLE
/// READ` transaction of its own, so every query sees one snapshot.
pub async fn read(client: &mut Client) -> Result<Schema> {
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await?;
    let schema = read_in(&tx).await?;
    tx.commit().await?;
    Ok(schema)
}

/// The settings the reader pins for its read, with the values it reads
/// under, each one changing how Postgres prints something the catalog
/// functions return (R-0546):
///
/// - `search_path`: empty, so every name is printed schema-qualified;
/// - `quote_all_identifiers`: off, so a name is quoted only where it must be;
/// - `standard_conforming_strings`: on, so a backslash in a string constant
///   is printed once, not doubled;
/// - `DateStyle`, `IntervalStyle` and `TimeZone`: `ISO, MDY`, `postgres` and
///   `UTC`, for `date`, `time`, `timestamp`, `timestamptz` and `interval`
///   constants;
/// - `extra_float_digits`: 1, Postgres's default, so a `real` or `double
///   precision` constant prints in its shortest exact form;
/// - `bytea_output`: `hex`, for `bytea` constants;
/// - `lc_monetary`: `C`, for `money` constants, whose currency sign and
///   separators otherwise follow the locale;
/// - `client_encoding`: `UTF8`, so every name and text arrives as UTF-8. In
///   another encoding a non-ASCII name's bytes can happen to be UTF-8 for
///   other text (`Ã©` in `LATIN1` arrives as the bytes of `é`), so it would
///   read wrong with no error. It is set before the others are read, so
///   their values, put back afterwards, are read in UTF-8 too.
pub const PINNED: &[(&str, &str)] = &[
    ("search_path", ""),
    ("quote_all_identifiers", "off"),
    ("standard_conforming_strings", "on"),
    ("DateStyle", "ISO, MDY"),
    ("IntervalStyle", "postgres"),
    ("TimeZone", "UTC"),
    ("extra_float_digits", "1"),
    ("bytea_output", "hex"),
    ("lc_monetary", "C"),
    ("client_encoding", "UTF8"),
];

/// The setting in [`PINNED`] that [`read_in`] sets first.
const ENCODING: &str = "client_encoding";

/// Reads the database inside a transaction the caller has open, such as a
/// migration's before it commits, where a fingerprint is read (R-0986).
/// Every setting in [`PINNED`] is set for the transaction alone while it
/// reads, and is the same afterwards as before, also when the read fails
/// while the transaction can still run a statement.
///
/// A cancelled read doesn't put them back: when this future is dropped
/// before it's done (a timeout, a `select!`), the pinned values, among them
/// `TimeZone = UTC`, an empty `search_path` and `client_encoding = UTF8`,
/// stay in force in `tx` until it ends, so a caller that cancels it rolls
/// `tx` back instead of carrying on in it.
///
/// A session that set its own `client_encoding` reads the same, since
/// `client_encoding` is pinned to `UTF8` too. As a second guard, text the
/// server sends that isn't UTF-8 is `Error::Postgres`, never a panic.
pub async fn read_in(tx: &Transaction<'_>) -> Result<Schema> {
    let encoding = settings(tx, |name| name == ENCODING).await?;
    set(
        tx,
        PINNED.iter().filter(|(name, _)| *name == ENCODING).copied(),
    )
    .await?;
    let read = read_pinned(tx).await;
    let restored = set(
        tx,
        std::iter::once(ENCODING).zip(encoding.iter().map(String::as_str)),
    )
    .await;
    let schema = read?;
    restored?;
    Ok(schema)
}

/// Pins every setting in [`PINNED`] but `client_encoding`, which
/// [`read_in`] has set already, reads, and puts them back.
async fn read_pinned(tx: &Transaction<'_>) -> Result<Schema> {
    let others = |name: &str| name != ENCODING;
    let before = settings(tx, others).await?;
    set(tx, PINNED.iter().filter(|(name, _)| others(name)).copied()).await?;
    let read = Reader { tx }.read().await;
    let restored = set(
        tx,
        PINNED
            .iter()
            .filter(|(name, _)| others(name))
            .zip(&before)
            .map(|((name, _), value)| (*name, value.as_str())),
    )
    .await;
    let schema = read?;
    restored?;
    Ok(schema)
}

/// The current values of the settings in [`PINNED`] that `which` picks, in
/// its order.
async fn settings(tx: &Transaction<'_>, which: impl Fn(&str) -> bool) -> Result<Vec<String>> {
    let columns: Vec<String> = PINNED
        .iter()
        .filter(|(name, _)| which(name))
        .map(|(name, _)| format!("pg_catalog.current_setting('{name}')"))
        .collect();
    let row = tx
        .query_one(&format!("SELECT {}", columns.join(", ")), &[])
        .await?;
    checked(std::slice::from_ref(&row))?;
    Ok((0..columns.len()).map(|i| row.get(i)).collect())
}

/// Sets each `(name, value)` for the transaction alone, in one statement,
/// the values sent as parameters.
async fn set<'v>(
    tx: &Transaction<'_>,
    pairs: impl Iterator<Item = (&'static str, &'v str)>,
) -> Result<()> {
    let pairs: Vec<(&str, &str)> = pairs.collect();
    let columns: Vec<String> = pairs
        .iter()
        .enumerate()
        .map(|(i, (name, _))| format!("pg_catalog.set_config('{name}', ${}, true)", i + 1))
        .collect();
    let values: Vec<String> = pairs.iter().map(|(_, v)| (*v).to_owned()).collect();
    let params: Vec<(
        &(dyn tokio_postgres::types::ToSql + Sync),
        tokio_postgres::types::Type,
    )> = values
        .iter()
        .map(|v| {
            (
                v as &(dyn tokio_postgres::types::ToSql + Sync),
                tokio_postgres::types::Type::TEXT,
            )
        })
        .collect();
    tx.query_typed(&format!("SELECT {}", columns.join(", ")), &params)
        .await?;
    Ok(())
}

/// Checks that every text value in `rows`, arrays of text included, is
/// UTF-8, so the reader's `row.get` calls never panic. With
/// `client_encoding` pinned it always is; this is a second guard, so text
/// that somehow isn't is `Error::Postgres` naming the column.
fn checked(rows: &[Row]) -> Result<()> {
    for row in rows {
        for i in 0..row.len() {
            row.try_get::<_, Utf8>(i)?;
        }
    }
    Ok(())
}

/// Decodes any value, checking a text one, or an array of text, is UTF-8.
struct Utf8;

impl<'a> FromSql<'a> for Utf8 {
    fn from_sql(
        ty: &Type,
        raw: &'a [u8],
    ) -> std::result::Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        match ty.kind() {
            Kind::Array(element) if <&str as FromSql>::accepts(element) => {
                <Vec<Option<&str>> as FromSql>::from_sql(ty, raw)?;
            }
            _ if <&str as FromSql>::accepts(ty) => {
                <&str as FromSql>::from_sql(ty, raw)?;
            }
            _ => {}
        }
        Ok(Utf8)
    }

    fn from_sql_null(
        _: &Type,
    ) -> std::result::Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Utf8)
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

struct Reader<'a, 't> {
    tx: &'a Transaction<'t>,
}

fn qualified(row: &Row, schema: usize, name: usize) -> QualifiedName {
    QualifiedName::new(row.get::<_, String>(schema), row.get::<_, String>(name))
}

fn char_at(row: &Row, i: usize) -> char {
    row.get::<_, String>(i).chars().next().unwrap_or(' ')
}

fn sequence_options(row: &Row, first: usize) -> SequenceOptions {
    SequenceOptions {
        type_name: row.get(first),
        start: row.get(first + 1),
        increment: row.get(first + 2),
        min: row.get(first + 3),
        max: row.get(first + 4),
        cache: row.get(first + 5),
        cycle: row.get(first + 6),
    }
}

/// A table's place while it's read: its name, and whether it's a
/// partition.
struct Relation {
    name: QualifiedName,
    partition: bool,
    partitioned: bool,
}

impl Reader<'_, '_> {
    async fn rows(&self, sql: &str) -> Result<Vec<Row>> {
        let rows = self.tx.query(sql, &[]).await?;
        checked(&rows)?;
        Ok(rows)
    }

    async fn read(&self) -> Result<Schema> {
        let mut schema = Schema::default();
        self.namespaces(&mut schema).await?;
        self.extensions(&mut schema).await?;
        self.enums(&mut schema).await?;
        self.domains(&mut schema).await?;
        self.composites(&mut schema).await?;
        self.sequences(&mut schema).await?;
        let relations = self.relations(&mut schema).await?;
        self.columns(&mut schema, &relations).await?;
        self.constraints(&mut schema, &relations).await?;
        self.indexes(&mut schema, &relations).await?;
        self.routines(&mut schema).await?;
        self.triggers(&mut schema).await?;
        self.policies(&mut schema).await?;
        self.grants(&mut schema).await?;
        Ok(schema)
    }

    async fn namespaces(&self, schema: &mut Schema) -> Result<()> {
        let sql = format!(
            "SELECT n.nspname::text, obj_description(n.oid, 'pg_namespace') FROM pg_namespace n \
             WHERE {USER_NS} AND {}",
            not_extension("pg_namespace", "n.oid")
        );
        for row in self.rows(&sql).await? {
            schema.schemas.insert(
                row.get(0),
                Namespace {
                    comment: row.get(1),
                },
            );
        }
        Ok(())
    }

    async fn extensions(&self, schema: &mut Schema) -> Result<()> {
        let sql = "SELECT x.extname::text, n.nspname::text FROM pg_extension x \
                   JOIN pg_namespace n ON n.oid = x.extnamespace";
        for row in self.rows(sql).await? {
            schema
                .extensions
                .insert(row.get(0), Extension { schema: row.get(1) });
        }
        Ok(())
    }

    async fn enums(&self, schema: &mut Schema) -> Result<()> {
        // Labels from pg_enum, by enumsortorder: never enum_range, and never
        // a label cast to its type, which fail in a transaction after ADD
        // VALUE (R-0986).
        let sql = format!(
            "SELECT n.nspname::text, t.typname::text, \
             ARRAY(SELECT e.enumlabel::text FROM pg_enum e WHERE e.enumtypid = t.oid \
                   ORDER BY e.enumsortorder), \
             obj_description(t.oid, 'pg_type') \
             FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace \
             WHERE t.typtype = 'e' AND {USER_NS} AND {}",
            not_extension("pg_type", "t.oid")
        );
        for row in self.rows(&sql).await? {
            schema.enums.insert(
                qualified(&row, 0, 1),
                Enum {
                    labels: row.get(2),
                    comment: row.get(3),
                },
            );
        }
        Ok(())
    }

    async fn domains(&self, schema: &mut Schema) -> Result<()> {
        let sql = format!(
            "SELECT n.nspname::text, t.typname::text, format_type(t.typbasetype, t.typtypmod), \
             {}, t.typnotnull, t.typdefault, obj_description(t.oid, 'pg_type') \
             FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace \
             WHERE t.typtype = 'd' AND {USER_NS} AND {}",
            collation("t.typcollation", "t.typbasetype"),
            not_extension("pg_type", "t.oid")
        );
        for row in self.rows(&sql).await? {
            schema.domains.insert(
                qualified(&row, 0, 1),
                Domain {
                    base_type: row.get(2),
                    collation: row.get(3),
                    not_null: row.get(4),
                    default: row.get(5),
                    checks: BTreeMap::new(),
                    comment: row.get(6),
                },
            );
        }
        // Its CHECKs; a domain's NOT NULL is typnotnull, also where Postgres
        // 17 and later keep a pg_constraint row for it.
        let sql = "SELECT n.nspname::text, t.typname::text, c.conname::text, \
                   pg_get_constraintdef(c.oid) FROM pg_constraint c \
                   JOIN pg_type t ON t.oid = c.contypid \
                   JOIN pg_namespace n ON n.oid = t.typnamespace WHERE c.contype = 'c'";
        for row in self.rows(sql).await? {
            if let Some(domain) = schema.domains.get_mut(&qualified(&row, 0, 1)) {
                domain.checks.insert(row.get(2), row.get(3));
            }
        }
        Ok(())
    }

    async fn composites(&self, schema: &mut Schema) -> Result<()> {
        let sql = format!(
            "SELECT n.nspname::text, t.typname::text, obj_description(t.oid, 'pg_type') \
             FROM pg_type t JOIN pg_class c ON c.oid = t.typrelid AND c.relkind = 'c' \
             JOIN pg_namespace n ON n.oid = t.typnamespace WHERE {USER_NS} AND {}",
            not_extension("pg_type", "t.oid")
        );
        for row in self.rows(&sql).await? {
            schema.composites.insert(
                qualified(&row, 0, 1),
                Composite {
                    attributes: Vec::new(),
                    comment: row.get(2),
                },
            );
        }
        let sql = format!(
            "SELECT n.nspname::text, c.relname::text, a.attname::text, \
             format_type(a.atttypid, a.atttypmod), {} \
             FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid AND c.relkind = 'c' \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE a.attnum > 0 AND NOT a.attisdropped ORDER BY 1, 2, a.attnum",
            collation("a.attcollation", "a.atttypid")
        );
        for row in self.rows(&sql).await? {
            if let Some(c) = schema.composites.get_mut(&qualified(&row, 0, 1)) {
                c.attributes.push(Attribute {
                    name: row.get(2),
                    type_name: row.get(3),
                    collation: row.get(4),
                });
            }
        }
        Ok(())
    }

    async fn sequences(&self, schema: &mut Schema) -> Result<()> {
        // An identity column's sequence is part of its column's identity.
        let sql = format!(
            "SELECT n.nspname::text, c.relname::text, format_type(s.seqtypid, NULL), \
             s.seqstart, s.seqincrement, s.seqmin, s.seqmax, s.seqcache, s.seqcycle, \
             o.nspname, o.relname, o.attname, obj_description(c.oid, 'pg_class') \
             FROM pg_sequence s JOIN pg_class c ON c.oid = s.seqrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             LEFT JOIN LATERAL (SELECT tn.nspname::text, tc.relname::text, ta.attname::text \
               FROM pg_depend d JOIN pg_class tc ON tc.oid = d.refobjid \
               JOIN pg_namespace tn ON tn.oid = tc.relnamespace \
               JOIN pg_attribute ta ON ta.attrelid = tc.oid AND ta.attnum = d.refobjsubid \
               WHERE d.classid = 'pg_class'::regclass AND d.objid = c.oid \
               AND d.refclassid = 'pg_class'::regclass AND d.deptype = 'a' LIMIT 1) \
               o(nspname, relname, attname) ON true \
             WHERE {USER_NS} AND {} AND NOT EXISTS (SELECT 1 FROM pg_depend d \
               WHERE d.classid = 'pg_class'::regclass AND d.objid = c.oid \
               AND d.deptype = 'i')",
            not_extension("pg_class", "c.oid")
        );
        for row in self.rows(&sql).await? {
            let owned_by = row
                .get::<_, Option<String>>(9)
                .map(|s| (QualifiedName::new(s, row.get::<_, String>(10)), row.get(11)));
            schema.sequences.insert(
                qualified(&row, 0, 1),
                Sequence {
                    options: sequence_options(&row, 2),
                    owned_by,
                    comment: row.get(12),
                },
            );
        }
        Ok(())
    }

    /// Tables, views and materialized views, by OID, for the queries that
    /// read what's on them.
    async fn relations(&self, schema: &mut Schema) -> Result<HashMap<u32, Relation>> {
        let sql = format!(
            "SELECT c.oid, n.nspname::text, c.relname::text, c.relkind::text, \
             c.relispartition, coalesce(c.reloptions, '{{}}')::text[], c.relrowsecurity, \
             c.relforcerowsecurity, obj_description(c.oid, 'pg_class'), \
             CASE WHEN c.relkind IN ('v', 'm') THEN pg_get_viewdef(c.oid) END \
             FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE c.relkind IN ('r', 'p', 'v', 'm') AND {USER_NS} AND {}",
            not_extension("pg_class", "c.oid")
        );
        let mut relations = HashMap::new();
        for row in self.rows(&sql).await? {
            let name = qualified(&row, 1, 2);
            let kind = char_at(&row, 3);
            let mut options: Vec<String> = row.get(5);
            options.sort();
            let comment: Option<String> = row.get(8);
            match kind {
                'v' => {
                    schema.views.insert(
                        name.clone(),
                        View {
                            definition: row.get(9),
                            options,
                            comment,
                        },
                    );
                }
                'm' => {
                    schema.materialized_views.insert(
                        name.clone(),
                        MaterializedView {
                            definition: row.get(9),
                            options,
                            indexes: BTreeMap::new(),
                            comment,
                        },
                    );
                }
                _ => {
                    schema.tables.insert(
                        name.clone(),
                        Table {
                            options,
                            row_security: row.get(6),
                            force_row_security: row.get(7),
                            comment,
                            ..Table::default()
                        },
                    );
                }
            }
            relations.insert(
                row.get::<_, u32>(0),
                Relation {
                    name,
                    partition: row.get(4),
                    partitioned: kind == 'p',
                },
            );
        }
        Ok(relations)
    }

    async fn columns(&self, schema: &mut Schema, relations: &HashMap<u32, Relation>) -> Result<()> {
        let sql = format!(
            "SELECT a.attrelid, a.attname::text, format_type(a.atttypid, a.atttypmod), {}, \
             a.attnotnull, pg_get_expr(ad.adbin, ad.adrelid), a.attidentity::text, \
             a.attgenerated::text, col_description(a.attrelid, a.attnum), \
             format_type(s.seqtypid, NULL), s.seqstart, s.seqincrement, s.seqmin, s.seqmax, \
             s.seqcache, s.seqcycle, \
             NOT EXISTS (SELECT 1 FROM pg_constraint nn WHERE nn.conrelid = a.attrelid \
               AND nn.contype = 'n' AND a.attnum = ANY (nn.conkey) AND NOT nn.convalidated) \
             FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
               AND c.relkind IN ('r', 'p') \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             LEFT JOIN pg_attrdef ad ON ad.adrelid = a.attrelid AND ad.adnum = a.attnum \
             LEFT JOIN LATERAL (SELECT q.* FROM pg_depend d \
               JOIN pg_sequence q ON q.seqrelid = d.objid \
               WHERE d.classid = 'pg_class'::regclass AND d.refclassid = 'pg_class'::regclass \
               AND d.refobjid = a.attrelid AND d.refobjsubid = a.attnum AND d.deptype = 'i' \
               LIMIT 1) s ON true \
             WHERE a.attnum > 0 AND NOT a.attisdropped AND {USER_NS}",
            collation("a.attcollation", "a.atttypid")
        );
        for row in self.rows(&sql).await? {
            let Some(rel) = relations.get(&row.get::<_, u32>(0)) else {
                continue;
            };
            let Some(table) = schema.tables.get_mut(&rel.name) else {
                continue;
            };
            let expr: Option<String> = row.get(5);
            let identity_kind = char_at(&row, 6);
            let generated_kind = char_at(&row, 7);
            let (default, generated) = match generated_kind {
                's' | 'v' => (
                    None,
                    expr.map(|expression| Generated {
                        expression,
                        stored: generated_kind == 's',
                    }),
                ),
                _ => (expr, None),
            };
            // A partition's identity is its parent's, read once on the
            // parent's column, whatever the catalog shows here (R-1187).
            let identity = match identity_kind {
                'a' | 'd' if !rel.partition && row.get::<_, Option<String>>(9).is_some() => {
                    Some(Identity {
                        always: identity_kind == 'a',
                        options: sequence_options(&row, 9),
                    })
                }
                _ => None,
            };
            table.columns.insert(
                row.get(1),
                Column {
                    type_name: row.get(2),
                    collation: row.get(3),
                    not_null: row.get(4),
                    // Postgres 18's NOT NULL ... NOT VALID sets attnotnull
                    // while NULLs may remain; only its row's convalidated
                    // tells. 15 to 17 have no such row: always validated.
                    not_null_validated: row.get(16),
                    default,
                    identity,
                    generated,
                    comment: row.get(8),
                },
            );
        }
        Ok(())
    }

    async fn constraints(
        &self,
        schema: &mut Schema,
        relations: &HashMap<u32, Relation>,
    ) -> Result<()> {
        // NOT NULL rows (contype 'n', Postgres 18) and constraint triggers
        // ('t', read as triggers) aren't constraints here.
        let sql = format!(
            "SELECT k.conrelid, k.conname::text, k.contype::text, pg_get_constraintdef(k.oid), \
             k.condeferrable, k.condeferred, k.convalidated, k.coninhcount::int4, \
             k.conparentid <> 0, obj_description(k.oid, 'pg_constraint'), \
             ARRAY(SELECT a.attname::text FROM unnest(k.conkey) WITH ORDINALITY u(num, ord) \
                   JOIN pg_attribute a ON a.attrelid = k.conrelid AND a.attnum = u.num \
                   ORDER BY u.ord), \
             pn.nspname::text, pc.relname::text, pk.conname::text \
             FROM pg_constraint k JOIN pg_class c ON c.oid = k.conrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             LEFT JOIN pg_constraint pk ON pk.oid = k.conparentid \
             LEFT JOIN pg_class pc ON pc.oid = pk.conrelid \
             LEFT JOIN pg_namespace pn ON pn.oid = pc.relnamespace \
             WHERE k.contype IN ('p', 'u', 'c', 'f', 'x') AND {USER_NS}"
        );
        for row in self.rows(&sql).await? {
            let Some(rel) = relations.get(&row.get::<_, u32>(0)) else {
                continue;
            };
            let Some(table) = schema.tables.get_mut(&rel.name) else {
                continue;
            };
            let name: String = row.get(1);
            let kind = char_at(&row, 2);
            let inherited = row.get::<_, i32>(7) > 0;
            let from_parent = row.get::<_, bool>(8);
            if inherited || from_parent {
                // The parent's object, read once on the table it was created
                // on (R-1174); a partition records the key it holds (R-1183).
                if kind == 'p' && from_parent && rel.partition {
                    table.held_key = Some(HeldKey {
                        name,
                        columns: row.get(10),
                        parent: qualified(&row, 11, 12),
                        parent_key: row.get(13),
                        comment: row.get(9),
                    });
                }
                continue;
            }
            let definition: String = row.get(3);
            let deferrable: bool = row.get(4);
            let deferred: bool = row.get(5);
            let comment: Option<String> = row.get(9);
            let kind = match kind {
                'p' => {
                    table.primary_key = Some(Key {
                        name,
                        columns: row.get(10),
                        definition,
                        deferrable,
                        deferred,
                        comment,
                    });
                    continue;
                }
                'u' => ConstraintKind::Unique,
                'c' => ConstraintKind::Check,
                'f' => ConstraintKind::ForeignKey,
                _ => ConstraintKind::Exclude,
            };
            table.constraints.insert(
                name,
                Constraint {
                    kind,
                    definition,
                    deferrable,
                    deferred,
                    validated: row.get(6),
                    comment,
                },
            );
        }
        Ok(())
    }

    async fn indexes(&self, schema: &mut Schema, relations: &HashMap<u32, Relation>) -> Result<()> {
        // An index that backs a key, unique or exclusion constraint is that
        // constraint's; one linked to a parent index in pg_inherits is the
        // parent's (R-1174).
        let sql = format!(
            "SELECT x.indrelid, i.relname::text, quote_ident(i.relname), \
             pg_get_indexdef(x.indexrelid), obj_description(x.indexrelid, 'pg_class') \
             FROM pg_index x JOIN pg_class i ON i.oid = x.indexrelid \
             JOIN pg_class c ON c.oid = x.indrelid AND c.relkind IN ('r', 'p', 'm') \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE {USER_NS} \
             AND NOT EXISTS (SELECT 1 FROM pg_constraint k WHERE k.conindid = x.indexrelid \
               AND k.conrelid = x.indrelid AND k.contype IN ('p', 'u', 'x')) \
             AND NOT EXISTS (SELECT 1 FROM pg_inherits h WHERE h.inhrelid = x.indexrelid)"
        );
        for row in self.rows(&sql).await? {
            let Some(rel) = relations.get(&row.get::<_, u32>(0)) else {
                continue;
            };
            let mut definition: String = row.get(3);
            if rel.partitioned {
                definition = without_only(&definition, &row.get::<_, String>(2));
            }
            let index = Index {
                definition,
                comment: row.get(4),
            };
            let name: String = row.get(1);
            if let Some(table) = schema.tables.get_mut(&rel.name) {
                table.indexes.insert(name, index);
            } else if let Some(view) = schema.materialized_views.get_mut(&rel.name) {
                view.indexes.insert(name, index);
            }
        }
        Ok(())
    }

    async fn routines(&self, schema: &mut Schema) -> Result<()> {
        let sql = format!(
            "SELECT n.nspname::text, p.proname::text, pg_get_function_identity_arguments(p.oid), \
             p.prokind::text, pg_get_functiondef(p.oid), obj_description(p.oid, 'pg_proc'), \
             p.prosecdef, coalesce(p.proconfig, '{{}}')::text[] \
             FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
             WHERE p.prokind IN ('f', 'p') AND {USER_NS} AND {}",
            not_extension("pg_proc", "p.oid")
        );
        for row in self.rows(&sql).await? {
            schema.routines.insert(
                RoutineName {
                    schema: row.get(0),
                    name: row.get(1),
                    arguments: row.get(2),
                },
                Routine {
                    kind: if char_at(&row, 3) == 'p' {
                        RoutineKind::Procedure
                    } else {
                        RoutineKind::Function
                    },
                    definition: row.get(4),
                    comment: row.get(5),
                    security_definer: row.get(6),
                    config: row.get(7),
                },
            );
        }
        Ok(())
    }

    async fn triggers(&self, schema: &mut Schema) -> Result<()> {
        // A partition's copy of its parent's trigger has tgparentid set, and
        // is the parent's.
        let sql = format!(
            "SELECT n.nspname::text, c.relname::text, t.tgname::text, \
             pg_get_triggerdef(t.oid), t.tgenabled::text, obj_description(t.oid, 'pg_trigger') \
             FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE NOT t.tgisinternal AND t.tgparentid = 0 AND {USER_NS} AND {}",
            not_extension("pg_trigger", "t.oid")
        );
        for row in self.rows(&sql).await? {
            schema.triggers.insert(
                OnRelation {
                    relation: qualified(&row, 0, 1),
                    name: row.get(2),
                },
                Trigger {
                    definition: row.get(3),
                    enabled: char_at(&row, 4),
                    comment: row.get(5),
                },
            );
        }
        Ok(())
    }

    async fn policies(&self, schema: &mut Schema) -> Result<()> {
        let sql = format!(
            "SELECT n.nspname::text, c.relname::text, p.polname::text, p.polpermissive, \
             p.polcmd::text, \
             CASE WHEN p.polroles = '{{0}}' THEN ARRAY['public'] ELSE ARRAY(SELECT \
               r.rolname::text FROM pg_roles r WHERE r.oid = ANY (p.polroles) ORDER BY 1) END, \
             pg_get_expr(p.polqual, p.polrelid), pg_get_expr(p.polwithcheck, p.polrelid), \
             obj_description(p.oid, 'pg_policy') \
             FROM pg_policy p JOIN pg_class c ON c.oid = p.polrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace WHERE {USER_NS}"
        );
        for row in self.rows(&sql).await? {
            let command = match char_at(&row, 4) {
                'r' => "SELECT",
                'a' => "INSERT",
                'w' => "UPDATE",
                'd' => "DELETE",
                _ => "ALL",
            };
            schema.policies.insert(
                OnRelation {
                    relation: qualified(&row, 0, 1),
                    name: row.get(2),
                },
                Policy {
                    permissive: row.get(3),
                    command: command.to_owned(),
                    roles: row.get(5),
                    using: row.get(6),
                    with_check: row.get(7),
                    comment: row.get(8),
                },
            );
        }
        Ok(())
    }

    async fn grants(&self, schema: &mut Schema) -> Result<()> {
        // Each ACL is read with Postgres's default filled in when it's null
        // (acldefault), so a REVOKE from PUBLIC or from the owner reads
        // differently from the default. The owner's own entries read as
        // Grantee::Owner, by no name, since the owner differs between
        // scratch and a live database. Every name stays its own field, so
        // no two objects read the same whatever their names hold.
        let grantee = |owner: &str| {
            format!(
                "CASE WHEN a.grantee = 0 THEN 'p' WHEN a.grantee = {owner} THEN 'o' ELSE 'r' END, \
                 CASE WHEN a.grantee <> 0 AND a.grantee <> {owner} \
                 THEN pg_get_userbyid(a.grantee)::text END"
            )
        };
        // An identity column's sequence is part of its column. Only a
        // sequence: a partitioned table has an internal pg_depend row too.
        let not_identity = "(c.relkind <> 'S' OR NOT EXISTS (SELECT 1 FROM pg_depend d \
                            WHERE d.classid = 'pg_class'::regclass AND d.objid = c.oid \
                            AND d.deptype = 'i'))";
        let sql = format!(
            "SELECT CASE c.relkind WHEN 'S' THEN 'sequence' WHEN 'v' THEN 'view' \
               WHEN 'm' THEN 'materialized view' ELSE 'table' END, \
               n.nspname::text, c.relname::text, NULL::text, NULL::text, {}, \
               a.privilege_type, a.is_grantable \
             FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace, \
             aclexplode(coalesce(c.relacl, acldefault(CASE c.relkind WHEN 'S' THEN 's' \
               ELSE 'r' END::\"char\", c.relowner))) a \
             WHERE c.relkind IN ('r', 'p', 'v', 'm', 'S') \
             AND {USER_NS} AND {} AND {not_identity} \
             UNION ALL \
             SELECT 'column', n.nspname::text, c.relname::text, t.attname::text, NULL, {}, \
               a.privilege_type, a.is_grantable \
             FROM pg_attribute t JOIN pg_class c ON c.oid = t.attrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace, aclexplode(t.attacl) a \
             WHERE c.relkind IN ('r', 'p', 'v', 'm') AND t.attnum > 0 \
             AND NOT t.attisdropped AND {USER_NS} AND {} \
             UNION ALL \
             SELECT CASE p.prokind WHEN 'p' THEN 'procedure' ELSE 'function' END, \
               n.nspname::text, p.proname::text, NULL, \
               pg_get_function_identity_arguments(p.oid), {}, a.privilege_type, a.is_grantable \
             FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace, \
             aclexplode(coalesce(p.proacl, acldefault('f', p.proowner))) a \
             WHERE p.prokind IN ('f', 'p') AND {USER_NS} AND {} \
             UNION ALL \
             SELECT 'schema', n.nspname::text, NULL, NULL, NULL, {}, a.privilege_type, \
               a.is_grantable \
             FROM pg_namespace n, aclexplode(coalesce(n.nspacl, acldefault('n', n.nspowner))) a \
             WHERE {USER_NS} AND {} \
             UNION ALL \
             SELECT 'type', n.nspname::text, t.typname::text, NULL, NULL, {}, \
               a.privilege_type, a.is_grantable \
             FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace, \
             aclexplode(coalesce(t.typacl, acldefault('T', t.typowner))) a \
             WHERE (t.typtype IN ('e', 'd') OR (t.typtype = 'c' AND EXISTS (SELECT 1 FROM \
               pg_class r WHERE r.oid = t.typrelid AND r.relkind = 'c'))) \
             AND {USER_NS} AND {}",
            grantee("c.relowner"),
            not_extension("pg_class", "c.oid"),
            grantee("c.relowner"),
            not_extension("pg_class", "c.oid"),
            grantee("p.proowner"),
            not_extension("pg_proc", "p.oid"),
            grantee("n.nspowner"),
            not_extension("pg_namespace", "n.oid"),
            grantee("t.typowner"),
            not_extension("pg_type", "t.oid"),
        );
        for row in self.rows(&sql).await? {
            let grantee = match char_at(&row, 5) {
                'p' => Grantee::Public,
                'o' => Grantee::Owner,
                _ => Grantee::Role(row.get(6)),
            };
            schema.grants.insert(Grant {
                kind: row.get(0),
                schema: row.get(1),
                name: row.get(2),
                column: row.get(3),
                arguments: row.get(4),
                grantee,
                privilege: row.get(7),
                grantable: row.get(8),
            });
        }
        Ok(())
    }
}

/// A partitioned table's index definition as the same index on a plain
/// table: Postgres prints every index on a partitioned table with `ON ONLY`,
/// even one created without it, and scratch builds the index on a plain
/// table (R-1174). `quoted` is the index's name as Postgres quotes it.
fn without_only(definition: &str, quoted: &str) -> String {
    for prefix in ["CREATE INDEX ", "CREATE UNIQUE INDEX "] {
        let head = format!("{prefix}{quoted} ON ONLY ");
        if let Some(rest) = definition.strip_prefix(&head) {
            return format!("{prefix}{quoted} ON {rest}");
        }
    }
    definition.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-1174
    #[test]
    fn a_partitioned_tables_index_reads_as_on_a_plain_table() {
        assert_eq!(
            without_only("CREATE INDEX p_a_ix ON ONLY x.p USING btree (a)", "p_a_ix"),
            "CREATE INDEX p_a_ix ON x.p USING btree (a)"
        );
        assert_eq!(
            without_only(
                "CREATE UNIQUE INDEX \"ON ONLY\" ON ONLY x.p USING btree (a)",
                "\"ON ONLY\""
            ),
            "CREATE UNIQUE INDEX \"ON ONLY\" ON x.p USING btree (a)"
        );
        // Only the table's ONLY: a predicate that says ON ONLY keeps it.
        let plain = "CREATE INDEX i ON x.p USING btree (a) WHERE (b <> 'ON ONLY x')";
        assert_eq!(without_only(plain, "i"), plain);
    }
}
