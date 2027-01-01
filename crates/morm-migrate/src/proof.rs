//! The proof's data part (R-0593): synthetic rows per column type (NULLs,
//! boundaries, empties) go into database A before the up, and the
//! checksums of the columns the up keeps must match after up and down.
//! Rows are inserted and updated after the up too, so a broken trigger
//! fails on scratch and not in production. A row a constraint the up adds
//! refuses by itself is left out, and one a trigger breaks it with fails the
//! proof (`rows`). Rows come from [`VALUES`], a
//! table keyed by column type, so a later step adds a type with a line
//! there, and an op says which values must or must not appear
//! ([`RowRule`], through [`Op::with_rows`](crate::Op::with_rows)). An enum
//! column's rows, and a `TextEnum` column's, use its labels. An op adds
//! checks of its own ([`ProofCheck`], through
//! [`Op::with_check`](crate::Op::with_check)), run after the up on the
//! database the rows are in.
//!
//! Each step runs as `migrate` and `rollback` run it (R-0989): a `tx` or
//! `batch` step in a transaction of its own, with each value an op leaves
//! for its inverse ([`Op::stored_value`](crate::Op::stored_value)) read
//! before it commits and given back in the down's step that reads it
//! ([`Op::given_value`](crate::Op::given_value)), and the settings an op
//! ends ([`Op::ended_values`](crate::Op::ended_values)) recorded empty.

use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::Client;
use tokio_postgres::error::{DbError, SqlState};

use crate::decision::Declared;
use crate::ops::{StoredValue, TxMode};
use crate::plan::Step;
use crate::schema::{QualifiedName, Schema, Table};

/// Which values must or must not appear in the synthetic rows of one
/// column, as an op declares it (R-0593). Each value is SQL, such as
/// `'a'` or `0`, cast to the column's type when it's inserted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowRule {
    /// The table, as it's named before the up.
    pub table: QualifiedName,
    /// The column.
    pub column: String,
    /// Values that must appear, beside the column type's own.
    pub must: Vec<String>,
    /// Values that must not appear.
    pub must_not: Vec<String>,
}

/// A check an op adds to the proof (R-0593), run after the up on the
/// database the synthetic rows are in. It fails when its query returns a
/// row: then `makemigrations` stops with exit code `2`, or, when it opens
/// a decision, with code `3` until that decision is answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofCheck {
    /// One `SELECT`, returning a row for each thing wrong, its first
    /// column naming it as text.
    pub sql: String,
    /// What it checks, for the message.
    pub subject: String,
    /// The decision it opens when it fails, instead of refusing.
    pub opens: Option<Declared>,
}

/// The values a column of each type gets, before NULL, which a nullable
/// column gets too: boundaries, empties and the odd ones, each as SQL.
/// Keyed by the type's name as `format_type` writes it, without its
/// length, precision or scale. A list of a type gets an empty list, a list
/// holding NULL and lists of its element's first values.
pub const VALUES: &[(&str, &[&str])] = &[
    ("smallint", &["0", "1", "-1", "-32768", "32767"]),
    ("integer", &["0", "1", "-1", "-2147483648", "2147483647"]),
    (
        "bigint",
        &[
            "0",
            "1",
            "-1",
            "-9223372036854775808",
            "9223372036854775807",
        ],
    ),
    (
        "numeric",
        &[
            "0",
            "1.5",
            "-1.5",
            "123456789012345678901234567890.123456789",
            "'NaN'",
            "0.000001",
        ],
    ),
    (
        "real",
        &[
            "0",
            "1.5",
            "-1.5",
            "'NaN'",
            "'Infinity'",
            "'-Infinity'",
            "3.4e38",
        ],
    ),
    (
        "double precision",
        &[
            "0",
            "1.5",
            "-1.5",
            "'NaN'",
            "'Infinity'",
            "'-Infinity'",
            "1.7e308",
        ],
    ),
    (
        "text",
        &[
            "''",
            "'a'",
            "'ü字 \"q\" ''s'",
            "pg_catalog.repeat('x', 3000)",
        ],
    ),
    ("character varying", &["''", "'a'", "'ü字 \"q\" ''s'"]),
    ("character", &["''", "'a'", "'ü'"]),
    ("boolean", &["true", "false"]),
    (
        "date",
        &[
            "'2000-01-01'",
            "'1970-01-01'",
            "'infinity'",
            "'-infinity'",
            "'4713-01-01 BC'",
            "'5874897-12-31'",
        ],
    ),
    (
        "timestamp without time zone",
        &[
            "'2000-01-01 00:00:00'",
            "'1999-12-31 23:59:59.999999'",
            "'infinity'",
            "'-infinity'",
            "'4713-01-01 00:00:00 BC'",
            "'294276-12-31 23:59:59.999999'",
        ],
    ),
    (
        "timestamp with time zone",
        &[
            "'2000-01-01 00:00:00+00'",
            "'1999-12-31 23:59:59.999999+00'",
            "'infinity'",
            "'-infinity'",
            "'4713-01-01 00:00:00+00 BC'",
            "'294276-12-31 23:59:59.999999+00'",
        ],
    ),
    (
        "time without time zone",
        &["'00:00:00'", "'23:59:59.999999'", "'24:00:00'"],
    ),
    (
        "time with time zone",
        &["'00:00:00+00'", "'23:59:59.999999-15:59'"],
    ),
    (
        "interval",
        &["'0'", "'1 day'", "'-178000000 years'", "'178000000 years'"],
    ),
    (
        "uuid",
        &[
            "'00000000-0000-0000-0000-000000000000'",
            "'ffffffff-ffff-ffff-ffff-ffffffffffff'",
        ],
    ),
    ("bytea", &["'\\x'", "'\\x00ff'"]),
    (
        "json",
        &[
            "'null'",
            "'{}'",
            "'[]'",
            "'{\"a\": [1, \"b\", null]}'",
            "'\"\"'",
        ],
    ),
    (
        "jsonb",
        &[
            "'null'",
            "'{}'",
            "'[]'",
            "'{\"a\": [1, \"b\", null]}'",
            "'\"\"'",
        ],
    ),
    (
        "inet",
        &["'0.0.0.0'", "'255.255.255.255'", "'::1'", "'10.0.0.0/8'"],
    ),
    ("cidr", &["'0.0.0.0/0'", "'10.0.0.0/8'", "'::/0'"]),
    ("macaddr", &["'00:00:00:00:00:00'", "'ff:ff:ff:ff:ff:ff'"]),
];

/// `type_name` without its length, precision or scale, such as
/// `character varying` for `character varying(20)`.
pub fn base_type(type_name: &str) -> String {
    let mut out = String::with_capacity(type_name.len());
    let mut depth = 0u32;
    for c in type_name.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The values [`VALUES`] gives a column of `type_name`: a list's from its
/// element's; none for a type it doesn't know.
pub fn values_for(type_name: &str) -> Vec<String> {
    let base = base_type(type_name);
    if let Some(element) = base.strip_suffix("[]") {
        let mut out = vec!["'{}'".to_owned(), "ARRAY[NULL]".to_owned()];
        out.extend(
            values_for(element)
                .into_iter()
                .take(2)
                .map(|v| format!("ARRAY[{v}]")),
        );
        return out;
    }
    VALUES
        .iter()
        .find(|(t, _)| *t == base)
        .map(|(_, v)| v.iter().map(|s| (*s).to_owned()).collect())
        .unwrap_or_default()
}

/// How many distinct values past [`VALUES`]'s a column of an integer, text
/// or `uuid` type gets, so each row's key is its own.
const FILLERS: u32 = 8;

/// Those values, for `type_name`; none for other types.
fn fillers(type_name: &str) -> Vec<String> {
    let base = base_type(type_name);
    (0..FILLERS)
        .filter_map(|i| match base.as_str() {
            "smallint" | "integer" | "bigint" | "numeric" => Some(format!("{}", 100 + i)),
            "text" | "character varying" => Some(format!("'r{i}'")),
            "uuid" => Some(format!("'00000000-0000-0000-0000-{:012}'", i + 1)),
            _ => None,
        })
        .collect()
}

/// A string literal, under `standard_conforming_strings = on`.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

pub(crate) fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

pub(crate) fn qualified(name: &QualifiedName) -> String {
    format!("{}.{}", quote(&name.schema), quote(&name.name))
}

/// What a column's rows hold: each value, as SQL cast to its type.
#[derive(Clone, Debug, Default)]
struct ColumnRows {
    name: String,
    values: Vec<String>,
}

/// What the proof needs to fill one table's synthetic rows.
#[derive(Clone, Debug, Default)]
pub struct Fill<'a> {
    /// Each enum type's labels, by its name as `format_type` writes it.
    pub enums: BTreeMap<String, Vec<String>>,
    /// Labels a model gives a column, a `TextEnum`'s, by table and column.
    pub labels: BTreeMap<(QualifiedName, String), Vec<String>>,
    /// The ops' row rules.
    pub rules: Vec<&'a RowRule>,
    /// Each column whose type the up changes, by table and column, with
    /// its type after: a value goes in only when it comes back unchanged
    /// through that type, so up and down keep it.
    pub changes: BTreeMap<(QualifiedName, String), String>,
}

impl Fill<'_> {
    /// The enums of `schema`, by the name `format_type` gives them.
    pub fn enums_of(schema: &Schema) -> BTreeMap<String, Vec<String>> {
        schema
            .enums
            .iter()
            .flat_map(|(n, e)| {
                [
                    (format!("{}.{}", n.schema, n.name), e.labels.clone()),
                    (qualified(n), e.labels.clone()),
                ]
            })
            .collect()
    }
}

/// Whether `expr` cast to `ty` is accepted on `client`, and, with
/// `through`, comes back unchanged through that type.
async fn fits(client: &Client, expr: &str, ty: &str, through: Option<&str>) -> bool {
    let sql = match through {
        None => format!("SELECT ({expr})::{ty}"),
        Some(to) => format!(
            "SELECT (({expr})::{ty})::{to}::{ty} IS NOT DISTINCT FROM ({expr})::{ty} \
             AND ((({expr})::{ty})::{to}::{ty})::text = (({expr})::{ty})::text"
        ),
    };
    match through {
        None => client.batch_execute(&sql).await.is_ok(),
        Some(_) => match client.query_one(sql.as_str(), &[]).await {
            Ok(row) => row.get::<_, Option<bool>>(0) == Some(true),
            Err(_) => false,
        },
    }
}

/// The columns of `table` the rows set, each with its values, checked on
/// `client`: no generated column and no `GENERATED ALWAYS` identity.
async fn columns(
    client: &Client,
    name: &QualifiedName,
    table: &Table,
    fill: &Fill<'_>,
) -> Vec<ColumnRows> {
    let mut out = Vec::new();
    for (column, c) in &table.columns {
        if c.generated.is_some() || c.identity.as_ref().is_some_and(|i| i.always) {
            continue;
        }
        let key = (name.clone(), column.clone());
        let mut candidates = match fill
            .enums
            .get(&c.type_name)
            .or_else(|| fill.labels.get(&key))
        {
            Some(labels) => labels.iter().map(|l| literal(l)).collect(),
            None => values_for(&c.type_name),
        };
        for rule in fill
            .rules
            .iter()
            .filter(|r| r.table == *name && r.column == *column)
        {
            for v in &rule.must {
                if !candidates.contains(v) {
                    candidates.push(v.clone());
                }
            }
            candidates.retain(|v| !rule.must_not.contains(v));
        }
        // Distinct values past the type's own, so a key or a unique column
        // has one for every row.
        candidates.extend(fillers(&c.type_name));
        let through = fill.changes.get(&key).map(String::as_str);
        let mut values = Vec::new();
        for v in candidates {
            if fits(client, &v, &c.type_name, through).await {
                values.push(format!("({v})::{}", c.type_name));
            }
        }
        if !c.not_null {
            values.insert(0, "NULL".to_owned());
        }
        if values.is_empty() {
            // Nothing this column can hold that the rows know: the table's
            // rows would all fail, so it gets none.
            return Vec::new();
        }
        out.push(ColumnRows {
            name: column.clone(),
            values,
        });
    }
    out
}

/// The `INSERT`s that fill `table`: as many rows as its longest list of
/// values, row `i` taking each column's value `i`, wrapping round.
fn inserts(name: &QualifiedName, cols: &[ColumnRows]) -> Vec<Row> {
    let rows = cols.iter().map(|c| c.values.len()).max().unwrap_or(0);
    let names: Vec<String> = cols.iter().map(|c| quote(&c.name)).collect();
    (0..rows)
        .map(|i| {
            let values: Vec<&str> = cols
                .iter()
                .map(|c| c.values[i % c.values.len()].as_str())
                .collect();
            Row {
                table: name.clone(),
                sql: format!(
                    "INSERT INTO {} ({}) VALUES ({})",
                    qualified(name),
                    names.join(", "),
                    values.join(", ")
                ),
                values: cols
                    .iter()
                    .zip(&values)
                    .map(|(c, v)| (c.name.clone(), (*v).to_owned()))
                    .collect(),
            }
        })
        .collect()
}

/// One synthetic row, as the `INSERT` that puts it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Its table.
    pub table: QualifiedName,
    /// The `INSERT`.
    pub sql: String,
    /// Each column it sets, with its value as SQL.
    pub values: Vec<(String, String)>,
}

/// The synthetic rows of every table of `schema` but those in `skip`, each
/// value checked on `client`, in an order that's the same each time.
pub async fn rows(
    client: &Client,
    schema: &Schema,
    fill: &Fill<'_>,
    skip: &[QualifiedName],
) -> Vec<Row> {
    let mut out = Vec::new();
    for (name, table) in &schema.tables {
        if skip.contains(name) {
            continue;
        }
        let cols = columns(client, name, table, fill).await;
        out.extend(inserts(name, &cols));
    }
    out
}

/// Puts in each of `rows` whose place `wanted` takes, and gives the places
/// of those that went in: one the table's own constraints or triggers
/// refuse is left out.
pub async fn insert(
    client: &Client,
    rows: &[Row],
    wanted: impl Fn(usize) -> bool,
) -> BTreeSet<usize> {
    let mut went = BTreeSet::new();
    for (i, row) in rows.iter().enumerate() {
        if wanted(i) && client.batch_execute(&row.sql).await.is_ok() {
            went.insert(i);
        }
    }
    went
}

/// Fills every table of `schema` with its synthetic rows ([`rows`],
/// [`insert`]) on `client`.
pub async fn fill(client: &Client, schema: &Schema, fill: &Fill<'_>) {
    let rows = rows(client, schema, fill, &[]).await;
    insert(client, &rows, |_| true).await;
}

/// Why [`write_after`] failed.
#[derive(Debug)]
pub struct WriteError {
    /// What failed, naming the table.
    pub message: String,
    /// The server's error, when it's the update of the rows that were in
    /// the table before the up that failed.
    pub update: Option<Box<DbError>>,
}

impl From<tokio_postgres::Error> for WriteError {
    fn from(e: tokio_postgres::Error) -> Self {
        WriteError {
            message: crate::error::db_text(&e),
            update: None,
        }
    }
}

/// What [`insert_after`] put in, before it took it back.
#[derive(Debug, Default)]
pub(crate) struct Wrote {
    /// The rows, in the order they were put in.
    pub rows: Vec<Row>,
    /// The places of those that went in.
    pub went: BTreeSet<usize>,
    /// Each one a constraint refused, by its place, with the server's error.
    pub refused: Vec<(usize, Box<DbError>)>,
}

/// Inserts rows into every table of `schema`, the up's, and updates every
/// row, in one transaction that's rolled back, so a broken trigger or
/// constraint fails here: a row a unique, foreign key, CHECK or NOT NULL
/// constraint refuses is left out (`insert_after` says what of that is a
/// trigger's doing), and any other error is the proof's failure, naming the
/// table. An update a constraint refuses fails too, with the server's error.
pub async fn write_after(
    client: &Client,
    schema: &Schema,
    fill: &Fill<'_>,
) -> Result<(), WriteError> {
    written(client, schema, fill, true).await.map(|_| ())
}

/// Inserts rows into every table of `schema`, the up's, in one transaction
/// that's rolled back, on a database no made-up row is in, so none is refused
/// for a key a row there has already. A row a constraint refuses is left
/// out, and given back for the caller to tell one the constraint refuses
/// itself from one a trigger broke it with; any other error is the proof's
/// failure, naming the table.
pub(crate) async fn insert_after(
    client: &Client,
    schema: &Schema,
    fill: &Fill<'_>,
) -> Result<Wrote, WriteError> {
    written(client, schema, fill, false).await
}

async fn written(
    client: &Client,
    schema: &Schema,
    fill: &Fill<'_>,
    updates: bool,
) -> Result<Wrote, WriteError> {
    // Each column's values are checked before the transaction, where a
    // value a type refuses would abort it.
    let rows = rows(client, schema, fill, &[]).await;
    past_made_up(client).await?;
    client.batch_execute("BEGIN").await?;
    let result = written_in(client, schema, rows, updates).await;
    let _ = client.batch_execute("ROLLBACK").await;
    result
}

/// Moves each sequence past the numbers the made-up rows hold, so a key a
/// trigger's own insert takes from one never meets a made-up row's: that
/// would be the rows' doing, and not the trigger's.
pub(crate) async fn past_made_up(client: &Client) -> Result<(), tokio_postgres::Error> {
    client
        .batch_execute(
            "SELECT pg_catalog.setval(s.seqrelid::pg_catalog.regclass, 1000) \
             FROM pg_catalog.pg_sequence s \
             WHERE s.seqincrement > 0 AND s.seqmin <= 1000 AND s.seqmax >= 10000 \
             AND pg_catalog.has_sequence_privilege(s.seqrelid, 'USAGE') \
             AND pg_catalog.has_sequence_privilege(s.seqrelid, 'UPDATE') \
             AND COALESCE(pg_catalog.pg_sequence_last_value(s.seqrelid), s.seqstart) < 1000",
        )
        .await
}

async fn written_in(
    client: &Client,
    schema: &Schema,
    rows: Vec<Row>,
    updates: bool,
) -> Result<Wrote, WriteError> {
    let mut went = BTreeSet::new();
    let mut refused = Vec::new();
    for (name, table) in &schema.tables {
        for (i, row) in rows.iter().enumerate().filter(|(_, r)| r.table == *name) {
            match in_savepoint(client, &row.sql).await? {
                None => {
                    went.insert(i);
                }
                Some(e) => match e.as_db_error() {
                    Some(d) if integrity(e.code()) => refused.push((i, Box::new(d.clone()))),
                    _ => {
                        return Err(WriteError {
                            message: format!(
                                "inserting a row into {name} after the up failed: {}",
                                crate::error::db_text(&e)
                            ),
                            update: None,
                        });
                    }
                },
            }
        }
        if updates
            && let Some(sql) = update(name, table)
            && let Err(e) = client.batch_execute(&sql).await
        {
            return Err(WriteError {
                message: format!(
                    "updating {name}'s rows after the up failed: {}",
                    crate::error::db_text(&e)
                ),
                update: e.as_db_error().map(|d| Box::new(d.clone())),
            });
        }
    }
    Ok(Wrote {
        rows,
        went,
        refused,
    })
}

/// Runs `sql` in the transaction `client` is in, and takes it back alone
/// when it fails, giving why.
pub(crate) async fn in_savepoint(
    client: &Client,
    sql: &str,
) -> Result<Option<tokio_postgres::Error>, tokio_postgres::Error> {
    let sql = format!("SAVEPOINT morm_row; {sql}; RELEASE SAVEPOINT morm_row");
    let Err(e) = client.batch_execute(&sql).await else {
        return Ok(None);
    };
    client
        .batch_execute("ROLLBACK TO SAVEPOINT morm_row; RELEASE SAVEPOINT morm_row")
        .await?;
    Ok(Some(e))
}

/// Whether `code` is one of a constraint's refusals.
pub(crate) fn integrity(code: Option<&SqlState>) -> bool {
    code.is_some_and(|c| c.code().starts_with("23"))
}

/// The `UPDATE` that sets a column of every row of `table` to itself, when
/// one can be set.
fn update(name: &QualifiedName, table: &Table) -> Option<String> {
    let (column, _) = table
        .columns
        .iter()
        .find(|(_, c)| c.generated.is_none() && !c.identity.as_ref().is_some_and(|i| i.always))?;
    let column = quote(column);
    Some(format!(
        "UPDATE {} SET {column} = {column}",
        qualified(name)
    ))
}

/// Updates every row of every table of `schema` in a transaction that's
/// rolled back.
pub(crate) async fn update_all(
    client: &Client,
    schema: &Schema,
) -> Result<(), tokio_postgres::Error> {
    client.batch_execute("BEGIN").await?;
    let result = updates(client, schema).await;
    let _ = client.batch_execute("ROLLBACK").await;
    result
}

/// [`update_all`]'s updates, in the transaction `client` is in.
pub(crate) async fn updates(client: &Client, schema: &Schema) -> Result<(), tokio_postgres::Error> {
    for sql in schema.tables.iter().filter_map(|(n, t)| update(n, t)) {
        client.batch_execute(&sql).await?;
    }
    Ok(())
}

/// Each table's checksum over `keep`'s columns, by table: its row count
/// and the MD5 of its rows' text, sorted, so the order rows come in
/// doesn't count.
pub async fn checksums(
    client: &Client,
    keep: &BTreeMap<QualifiedName, Vec<String>>,
) -> crate::Result<BTreeMap<QualifiedName, (i64, String)>> {
    let mut out = BTreeMap::new();
    for (table, cols) in keep {
        if cols.is_empty() {
            continue;
        }
        let list: Vec<String> = cols.iter().map(|c| quote(c)).collect();
        let sql = format!(
            "SELECT pg_catalog.count(*)::pg_catalog.int8, pg_catalog.md5(COALESCE(\
             pg_catalog.string_agg(r, E'\\n' ORDER BY r), '')) \
             FROM (SELECT ROW({})::text AS r FROM {}) s",
            list.join(", "),
            qualified(table)
        );
        let row = client.query_one(sql.as_str(), &[]).await?;
        out.insert(table.clone(), (row.get(0), row.get(1)));
    }
    Ok(out)
}

/// Runs `step` on `client` as `migrate` or `rollback` runs it: a `tx` or
/// `batch` step in a transaction of its own, given each value `stored`
/// holds for an op of it that reads one, and recording, before it commits,
/// each value an op leaves for its inverse and the empty value for each
/// setting an op ends (R-0989); a `no-tx` step's statements each on its
/// own.
pub async fn run_step(
    client: &Client,
    step: &Step,
    stored: &mut BTreeMap<String, String>,
) -> Result<(), tokio_postgres::Error> {
    if step.mode == TxMode::NoTx {
        for statement in step.statements() {
            client.batch_execute(&statement).await?;
        }
        return Ok(());
    }
    client.batch_execute("BEGIN").await?;
    let result = async {
        for op in &step.ops {
            if let Some(given) = op.given_value()
                && let Some(value) = stored.get(given.setting())
            {
                client.batch_execute(&given.give_sql(value)).await?;
            }
        }
        for statement in step.statements() {
            client.batch_execute(&statement).await?;
        }
        let mut kept = Vec::new();
        for op in &step.ops {
            for ended in op.ended_values() {
                if stored.contains_key(ended.setting()) {
                    kept.push((ended.setting().to_owned(), StoredValue::EMPTY.to_owned()));
                }
            }
            if let Some(value) = op.stored_value() {
                let row = client.query_one(value.sql().as_str(), &[]).await?;
                if let Some(v) = row.get::<_, Option<String>>(0) {
                    kept.push((value.setting().to_owned(), v));
                }
            }
        }
        client.batch_execute("COMMIT").await?;
        Ok(kept)
    }
    .await;
    match result {
        Ok(kept) => {
            stored.extend(kept);
            Ok(())
        }
        Err(e) => {
            let _ = client.batch_execute("ROLLBACK").await;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0593
    #[test]
    fn values_come_from_a_table_keyed_by_type() {
        assert_eq!(base_type("character varying(20)"), "character varying");
        assert_eq!(
            base_type("timestamp(3) without time zone"),
            "timestamp without time zone"
        );
        assert_eq!(base_type("numeric(20,4)[]"), "numeric[]");
        assert!(values_for("bigint").contains(&"9223372036854775807".to_owned()));
        assert!(values_for("text").contains(&"''".to_owned()));
        let list = values_for("integer[]");
        assert_eq!(list[..2], ["'{}'".to_owned(), "ARRAY[NULL]".to_owned()]);
        assert_eq!(list[2], "ARRAY[0]");
        assert!(values_for("no_such_type").is_empty());
        let cols = [
            ColumnRows {
                name: "a".into(),
                values: vec!["NULL".into(), "1".into(), "2".into()],
            },
            ColumnRows {
                name: "b".into(),
                values: vec!["'x'".into()],
            },
        ];
        let rows = inserts(&QualifiedName::new("public", "t"), &cols);
        assert_eq!(rows[1].values[1], ("b".to_owned(), "'x'".to_owned()));
        let rows: Vec<String> = rows.into_iter().map(|r| r.sql).collect();
        assert_eq!(
            rows,
            [
                "INSERT INTO \"public\".\"t\" (\"a\", \"b\") VALUES (NULL, 'x')",
                "INSERT INTO \"public\".\"t\" (\"a\", \"b\") VALUES (1, 'x')",
                "INSERT INTO \"public\".\"t\" (\"a\", \"b\") VALUES (2, 'x')",
            ]
        );
    }
}
