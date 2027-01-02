//! The proof's data part (R-0593): synthetic rows per column type (NULLs,
//! boundaries, empties) go into database A before the up, and the
//! checksums of the columns the up keeps must match after up and down.
//! Rows are inserted and updated after the up too, so a broken trigger
//! fails on scratch and not in production (`writes`). A row a constraint the
//! up adds or a trigger refuses is left out and named, and one that leaves a
//! table no row to write fails the proof (`rows`). Rows come from [`VALUES`], a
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

use tokio_postgres::error::{DbError, SqlState};
use tokio_postgres::{Client, SimpleQueryMessage};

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

/// How many rows a table gets at least, when it has a column of a number,
/// text, `uuid` or date type: each such column gets values past
/// [`VALUES`]'s, each more than the last, until it has one for every row, so
/// a key has one of its own in each, and a row that references a table's
/// finds it there.
const ROWS: usize = 16;

/// The `i`th value past [`VALUES`]'s for the type `base`; `None` for a type
/// that gets none.
fn filler(base: &str, i: usize) -> Option<String> {
    match base {
        "smallint" | "integer" | "bigint" | "numeric" => Some(format!("{}", 100 + i)),
        "text" | "character varying" => Some(format!("'r{i:02}'")),
        "uuid" => Some(format!("'00000000-0000-0000-0000-{:012}'", i + 1)),
        "date" | "timestamp without time zone" | "timestamp with time zone" => {
            Some(format!("'2024-{:02}-{:02}'", 1 + i / 28 % 12, 1 + i % 28))
        }
        _ => None,
    }
}

/// A string literal, under `standard_conforming_strings = on`.
pub(crate) fn literal(text: &str) -> String {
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
    /// Its type, without a length.
    base: String,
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
        let through = fill.changes.get(&key).map(String::as_str);
        let mut values = Vec::new();
        for v in candidates {
            if fits(client, &v, &c.type_name, through).await {
                values.push(format!("({v})::{}", c.type_name));
            }
        }
        out.push(ColumnRows {
            name: column.clone(),
            base: base_type(&c.type_name),
            values,
        });
    }
    let has = |c: &ColumnRows| c.values.len() + usize::from(!table.columns[&c.name].not_null);
    let most = out.iter().map(has).max().unwrap_or(0).max(ROWS);
    for c in &mut out {
        let column = &table.columns[&c.name];
        let ty = &column.type_name;
        let through = fill.changes.get(&(name.clone(), c.name.clone()));
        let need = most - usize::from(!column.not_null);
        for v in (0..2 * most).filter_map(|i| filler(&c.base, i)) {
            if c.values.len() >= need {
                break;
            }
            if fits(client, &v, ty, through.map(String::as_str)).await {
                c.values.push(format!("({v})::{ty}"));
            }
        }
        if !column.not_null {
            // In place of the first value, which goes last, so the others
            // stay beside the same ones of a column that takes no NULL.
            let first = c.values.first().cloned();
            c.values
                .splice(..c.values.len().min(1), ["NULL".to_owned()]);
            c.values.extend(first);
        }
    }
    // One with nothing it can hold that the rows know: the table's rows
    // would all fail, so it gets none.
    if out.iter().any(|c| c.values.is_empty()) {
        return Vec::new();
    }
    out
}

/// The place, in a list of `len` values, of the one row `i` takes for the
/// column that's the `k`th of its type in its table. Of every four rows, the
/// first takes each such column's value from one place, and the others turn
/// three values round, so that a rule such as `ends > starts`, or one that
/// two are equal, holds for some row (S32-57). Each place is still taken
/// once.
fn place_of(i: usize, k: usize, len: usize) -> usize {
    let i = i % len;
    let (block, at) = (i / 4 * 4, i % 4);
    let turn = (len - block).min(4) - 1;
    if at == 0 {
        return i;
    }
    // The other way round in every second four, for a third column's sake.
    let k = if block % 8 == 0 { k } else { k * (turn - 1) };
    block + 1 + (at - 1 + k) % turn
}

/// The `INSERT`s that fill `table`: as many rows as its longest list of
/// values, row `i` taking each column's value at [`place_of`], wrapping
/// round.
fn inserts(name: &QualifiedName, cols: &[ColumnRows]) -> Vec<Row> {
    let rows = cols.iter().map(|c| c.values.len()).max().unwrap_or(0);
    let names: Vec<String> = cols.iter().map(|c| quote(&c.name)).collect();
    let nth = |at: usize| {
        cols[..at]
            .iter()
            .filter(|c| c.base == cols[at].base)
            .count()
    };
    let nths: Vec<usize> = (0..cols.len()).map(nth).collect();
    (0..rows)
        .map(|i| {
            let values: Vec<&str> = cols
                .iter()
                .zip(&nths)
                .map(|(c, k)| c.values[place_of(i, *k, c.values.len())].as_str())
                .collect();
            Row {
                table: name.clone(),
                sql: format!(
                    "INSERT INTO {} ({}) VALUES ({})",
                    qualified(name),
                    names.join(", "),
                    values.join(", ")
                ),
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
/// refuse is left out. One refused is tried again once others are in, since
/// its table's trigger or its key may need a row of a later table.
pub async fn insert(
    client: &Client,
    rows: &[Row],
    wanted: impl Fn(usize) -> bool,
) -> BTreeSet<usize> {
    let mut went = BTreeSet::new();
    let mut left: Vec<usize> = (0..rows.len()).filter(|i| wanted(*i)).collect();
    loop {
        let mut again = Vec::new();
        for i in &left {
            if client.batch_execute(&rows[*i].sql).await.is_ok() {
                went.insert(*i);
            } else {
                again.push(*i);
            }
        }
        if again.is_empty() || again.len() == left.len() {
            return went;
        }
        left = again;
    }
}

/// What came of [`place`].
#[derive(Clone, Debug, Default)]
pub(crate) struct Placed {
    /// Each row refused, with why the last time it was tried.
    pub(crate) refused: BTreeMap<usize, Box<DbError>>,
    /// Those that were taken and wrote no row.
    pub(crate) dropped: BTreeSet<usize>,
}

/// [`insert`] in the transaction `client` is in, of the rows `order` names,
/// in that order, as they'd stand once it commits: what's checked only then,
/// a deferred constraint's or a deferred trigger's, is checked with all of
/// them in (S32-53), and a row that fails it is taken out alone, and the
/// rest tried again (S32-58). Called once in a transaction.
pub(crate) async fn place(
    client: &Client,
    rows: &[Row],
    order: &[usize],
) -> Result<Placed, tokio_postgres::Error> {
    let deferrable: bool = client
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint WHERE condeferrable)",
            &[],
        )
        .await?
        .get(0);
    // Something of the database's own, such as an event trigger, may refuse
    // the marks: then no row can be told from the others.
    let marks = deferrable && in_savepoint(client, MARKS).await?.is_none();
    let mut late: BTreeMap<usize, Box<DbError>> = BTreeMap::new();
    loop {
        client.batch_execute("SAVEPOINT morm_all").await?;
        let mut out = Placed::default();
        let mut went = Vec::new();
        let mut left: Vec<usize> = order.to_vec();
        left.retain(|i| !late.contains_key(i));
        loop {
            out.refused.clear();
            for i in &left {
                let sql = &rows[*i].sql;
                let sql = if marks {
                    format!("{sql}; INSERT INTO pg_temp.morm_mark VALUES (1)")
                } else {
                    sql.clone()
                };
                match written(client, &sql, true).await? {
                    Ok(n) => {
                        went.push(*i);
                        out.dropped.extend((n == 0).then_some(*i));
                    }
                    Err(e) => {
                        out.refused.insert(*i, e);
                    }
                }
            }
            if out.refused.is_empty() || out.refused.len() == left.len() {
                break;
            }
            left = out.refused.keys().copied().collect();
            left.sort_by_key(|i| order.iter().position(|o| o == i));
        }
        let checked = if deferrable {
            written(client, CHECK_NOW, true).await?
        } else {
            Ok(0)
        };
        let Err(e) = checked else {
            client.batch_execute("RELEASE SAVEPOINT morm_all").await?;
            out.refused.extend(late);
            return Ok(out);
        };
        if !marks {
            client
                .batch_execute("ROLLBACK TO SAVEPOINT morm_all; RELEASE SAVEPOINT morm_all")
                .await?;
            late.extend(went.iter().map(|i| (*i, e.clone())));
            continue;
        }
        // A sequence keeps what it counted when the rest is taken back: how
        // many rows' checks were made before the one that failed.
        let passed: i64 = client
            .query_one(
                "SELECT CASE WHEN is_called THEN last_value ELSE 0 END FROM pg_temp.morm_passed",
                &[],
            )
            .await?
            .get(0);
        client
            .batch_execute(
                "ROLLBACK TO SAVEPOINT morm_all; RELEASE SAVEPOINT morm_all; \
                 SELECT pg_catalog.setval('pg_temp.morm_passed', 1, false)",
            )
            .await?;
        let row = usize::try_from(passed).ok().and_then(|n| went.get(n));
        match row {
            Some(i) => {
                late.insert(*i, e);
            }
            None => late.extend(went.iter().map(|i| (*i, e.clone()))),
        }
    }
}

/// Counts the rows whose deferred checks have been made: they're made in the
/// order of the rows, and each is followed by a mark, whose own deferred
/// trigger takes a number. It's made in the transaction that's taken back.
const MARKS: &str = "CREATE EXTENSION IF NOT EXISTS plpgsql; \
     CREATE TEMPORARY SEQUENCE morm_passed; \
     CREATE TEMPORARY TABLE morm_mark (n pg_catalog.int4); \
     CREATE FUNCTION pg_temp.morm_mark() RETURNS trigger LANGUAGE plpgsql AS \
     'BEGIN PERFORM pg_catalog.nextval(''pg_temp.morm_passed''); RETURN NULL; END'; \
     CREATE CONSTRAINT TRIGGER morm_mark AFTER INSERT ON pg_temp.morm_mark \
     DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION pg_temp.morm_mark()";

/// Makes every check a transaction would make only when it commits.
const CHECK_NOW: &str = "SET CONSTRAINTS ALL IMMEDIATE";

/// Runs `sql` in the transaction `client` is in, its deferred checks too,
/// and takes it back: how many rows its first statement wrote, or why it's
/// refused.
pub(crate) async fn trial(
    client: &Client,
    sql: &str,
) -> Result<std::result::Result<u64, Box<DbError>>, tokio_postgres::Error> {
    written(client, &format!("{sql}; {CHECK_NOW}"), false).await
}

/// [`trial`] of each of `all` in one go, which is nearly always enough: how
/// many rows each wrote, or `None` when one is refused.
pub(crate) async fn trials(
    client: &Client,
    all: &[String],
) -> Result<Option<Vec<u64>>, tokio_postgres::Error> {
    let each: Vec<String> = all
        .iter()
        .map(|sql| format!("SAVEPOINT morm_row; {sql}; {CHECK_NOW}; {BACK}"))
        .collect();
    match client.simple_query(&each.join("; ")).await {
        Ok(messages) => {
            let counts = messages.iter().filter_map(|m| match m {
                SimpleQueryMessage::CommandComplete(n) => Some(*n),
                _ => None,
            });
            // The savepoint, the statement, the checks and the two that take
            // it back.
            Ok(Some(counts.skip(1).step_by(5).collect()))
        }
        Err(e) if e.as_db_error().is_some() => {
            client.batch_execute(BACK).await?;
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

const BACK: &str = "ROLLBACK TO SAVEPOINT morm_row; RELEASE SAVEPOINT morm_row";

/// Runs `sql` in the transaction `client` is in, and takes it back when it
/// fails, or unless `keep`: how many rows its first statement wrote, or why
/// it's refused.
async fn written(
    client: &Client,
    sql: &str,
    keep: bool,
) -> Result<std::result::Result<u64, Box<DbError>>, tokio_postgres::Error> {
    let end = if keep {
        "RELEASE SAVEPOINT morm_row"
    } else {
        BACK
    };
    let ran = client
        .simple_query(&format!("SAVEPOINT morm_row; {sql}; {end}"))
        .await;
    match ran {
        Ok(messages) => {
            let mut counts = messages.iter().filter_map(|m| match m {
                SimpleQueryMessage::CommandComplete(n) => Some(*n),
                _ => None,
            });
            Ok(Ok(counts.nth(1).unwrap_or_default()))
        }
        Err(e) => {
            let Some(d) = e.as_db_error().cloned() else {
                return Err(e);
            };
            client.batch_execute(BACK).await?;
            Ok(Err(Box::new(d)))
        }
    }
}

/// Fills every table of `schema` with its synthetic rows ([`rows`],
/// [`insert`]) on `client`.
pub async fn fill(client: &Client, schema: &Schema, fill: &Fill<'_>) {
    let rows = rows(client, schema, fill, &[]).await;
    insert(client, &rows, |_| true).await;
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
pub(crate) fn update(name: &QualifiedName, table: &Table) -> Option<String> {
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
                base: "integer".into(),
                values: vec!["NULL".into(), "1".into(), "2".into()],
            },
            ColumnRows {
                name: "b".into(),
                base: "text".into(),
                values: vec!["'x'".into()],
            },
        ];
        let rows = inserts(&QualifiedName::new("public", "t"), &cols);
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
