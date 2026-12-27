//! Result types looked up before an unnamed run reads rows (S15-14, R-0716).
//!
//! tokio-postgres's `query_typed` looks a result column's type it doesn't
//! know up when the row description arrives, through statements of its own
//! on the same connection, while the first query's rows fill its response
//! channel; past about 200 rows the lookup's answer is never read and the
//! run never returns. So the driver must know every result type before an
//! unnamed run starts:
//!
//! - a read through morm's select lists knows its model's types
//!   (`Model::__LOOKUPS`): each connection looks up every model's met so
//!   far in the process when it opens, and one met later before its first
//!   unnamed run;
//! - a statement whose result types can't be known ahead, such as raw SQL,
//!   is described first, by SQL `PREPARE` and `pg_prepared_statements`, a
//!   fresh parse even behind a PgBouncer that keeps prepared statements;
//!   each result type the driver doesn't know is then looked up.
//!
//! The driver looks a type up when it prepares `SELECT NULL::<type>, ..`.
//! Behind a pooler with the caches off its lookup statements would be left
//! on one server session and missing on the next, so there a describe runs
//! in a transaction of its own, puts back the lookup statements the driver
//! already has, and removes every statement it prepared before it commits;
//! and a model with a type that has no text form is refused, since its reads
//! would need the driver's lookups on every server session.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, SimpleQueryMessage};

use crate::Error;

/// `Model::__LOOKUPS`' entry for one read column: its column type when it
/// has no read cast, else `""`. Not public API.
#[doc(hidden)]
pub const fn lookup_type(read_as: &'static str, cast: &'static str) -> &'static str {
    if read_as.is_empty() { cast } else { "" }
}

/// Every model's list an unnamed run has met in this process, so a
/// connection opened later looks its types up when it opens.
static MET: Mutex<Vec<&'static [&'static str]>> = Mutex::new(Vec::new());

/// A list's identity: its address and length.
fn key(list: &'static [&'static str]) -> (usize, usize) {
    (list.as_ptr() as usize, list.len())
}

/// The types in `list` the driver must look up: not empty, and not a
/// Postgres built-in.
fn needed(list: &[&'static str], out: &mut Vec<&'static str>) {
    for &cast in list {
        if !cast.is_empty()
            && !morm_core::cast::is_built_in(&morm_core::cast::type_key(cast))
            && !out.contains(&cast)
        {
            out.push(cast);
        }
    }
}

/// What a lookup failed on.
pub(crate) enum Failed {
    /// The server refused a statement, or the connection was lost.
    Pg(tokio_postgres::Error),
    /// morm refused.
    Refused(Error),
    /// `PREPARE` doesn't take the statement: the run goes ahead.
    Unpreparable,
}

impl From<tokio_postgres::Error> for Failed {
    fn from(e: tokio_postgres::Error) -> Self {
        Failed::Pg(e)
    }
}

/// How a describe reaches the server.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    /// Straight to Postgres: one session.
    Direct,
    /// Behind a pooler that keeps prepared statements, the caches on: in a
    /// transaction of its own, so its statements reach one server session.
    Pooled,
    /// Behind a pooler with the caches off: in a transaction of its own,
    /// with the driver's lookup statements put back and removed.
    Pinned,
}

/// One of the driver's own lookup statements, as a describe behind a pooler
/// with the caches off found it prepared: put back by name on the next
/// server session a describe reaches, so the driver's cached statement is
/// there when it binds it.
struct Kept {
    name: String,
    text: String,
    params: String,
}

/// What one connection has looked up.
#[derive(Default)]
pub(crate) struct Types {
    /// The model lists whose types the driver knows on this connection.
    handled: HashSet<(usize, usize)>,
    /// The result types a describe made the driver look up.
    taught: HashSet<u32>,
    /// The driver's lookup statements, behind a pooler with the caches off.
    kept: Vec<Kept>,
    /// The server's `server_version_num`, read at the first describe:
    /// `pg_prepared_statements.result_types` is there from Postgres 16.
    version: Option<i32>,
}

/// Refuses, before anything is sent, a read of a model with a type the
/// driver would have to look up, behind a pooler with the caches off.
pub(crate) fn refuse(list: &'static [&'static str]) -> Result<(), Error> {
    let mut names = Vec::new();
    needed(list, &mut names);
    match names.first() {
        None => Ok(()),
        Some(name) => Err(Error::Config {
            message: format!(
                "a column of type `{name}` is read in binary, with no text form \
                 (`SqlType::READ_AS = \"\"`), which behind `pooler = \"transaction\"` with \
                 `statement_cache` and `shape_cache` at 0 the driver would look up through \
                 a statement another server session doesn't have: give the type a text \
                 form (`READ_AS = \"text\"`), or turn the caches on behind a PgBouncer \
                 that keeps prepared statements"
            )
            .into(),
        }),
    }
}

/// `SELECT NULL::a, NULL::b, ..`, which the driver looks each type up to
/// prepare, after `prefix`, the statement generation's marker behind a
/// pooler with the caches on, so a type made again under the same name after
/// a migration is a new text.
fn teaching(prefix: Option<&str>, names: &[&str]) -> String {
    let mut text = String::from(prefix.unwrap_or(""));
    text.push_str("SELECT ");
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        text.push_str("NULL::");
        text.push_str(name);
    }
    text
}

/// Prepares `text` and drops it: the driver looks up each result type it
/// doesn't know before the prepare returns.
async fn prepare(client: &Client, text: &str) -> Result<(), tokio_postgres::Error> {
    let statement = client.prepare_typed(text, &[]).await?;
    drop(statement);
    Ok(())
}

/// The SQL `PREPARE` name a describe uses, `_morm_describe_<n>`, removed
/// before it ends; a new `n` each time, so one left behind by a failure
/// never blocks the next.
static DESCRIBES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Each result column's type, a domain's as its base, as the row
/// description gives it: its oid and its qualified name.
const RESULT_TYPES: &str = "WITH RECURSIVE d(t) AS ( \
     SELECT x FROM pg_catalog.pg_prepared_statements, \
     pg_catalog.unnest(result_types::pg_catalog.oid[]) x WHERE name = $1 \
     UNION ALL SELECT y.typbasetype FROM d JOIN pg_catalog.pg_type y ON y.oid = d.t \
     WHERE y.typtype = 'd') \
     SELECT DISTINCT y.oid, pg_catalog.format('%I.%I', n.nspname, y.typname) \
     FROM d JOIN pg_catalog.pg_type y ON y.oid = d.t \
     JOIN pg_catalog.pg_namespace n ON n.oid = y.typnamespace WHERE y.typtype <> 'd'";

impl Types {
    /// Whether the driver knows every type in a model's `list` on this
    /// connection.
    pub(crate) fn handled(&self, list: &'static [&'static str]) -> bool {
        self.handled.contains(&key(list))
    }

    /// Makes sure the driver knows every type in a model's `list` before an
    /// unnamed run on `client` reads rows: once per list per connection.
    pub(crate) async fn known(
        &mut self,
        client: &Client,
        list: &'static [&'static str],
        prefix: Option<&str>,
    ) -> Result<(), tokio_postgres::Error> {
        let key = key(list);
        if self.handled.contains(&key) {
            return Ok(());
        }
        {
            let mut met = MET.lock().unwrap_or_else(|e| e.into_inner());
            if !met.iter().any(|&m| self::key(m) == key) {
                met.push(list);
            }
        }
        let mut names = Vec::new();
        needed(list, &mut names);
        if !names.is_empty() {
            prepare(client, &teaching(prefix, &names)).await?;
        }
        self.handled.insert(key);
        Ok(())
    }

    /// When a connection opens, straight to Postgres or behind a pooler with
    /// the caches on: looks up every type of every model met so far in this
    /// process, in one statement. If that fails, as when a model's type
    /// isn't in this database, nothing is marked, and each model's first
    /// unnamed run looks its own up.
    pub(crate) async fn at_open(&mut self, client: &Client, prefix: Option<&str>) {
        let lists: Vec<_> = MET.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut names = Vec::new();
        for list in &lists {
            needed(list, &mut names);
        }
        if names.is_empty() || prepare(client, &teaching(prefix, &names)).await.is_ok() {
            self.handled.extend(lists.iter().map(|&l| key(l)));
        }
    }

    /// Describes `text` before its unnamed run and looks up each result
    /// type the driver doesn't know, so none is looked up mid-result.
    /// Returns the result types that aren't built in, by oid and name, so
    /// a later run of the same call, as row C2's, needs no describe of its
    /// own: [`teach`](Self::teach) looks them up on its connection.
    /// `PREPARE` is sent through the extended protocol, which refuses more
    /// than one statement, so the text can't run anything. Behind a pooler
    /// every statement of it runs in one transaction, on one server session.
    /// Inside a transaction (step 20) the session is already held, so the
    /// caller passes [`Route::Direct`]. Only a statement `PREPARE` takes is
    /// described: anything else, a utility such as `LOCK`, `SET` or
    /// `ROLLBACK`, whose result if any is built in, runs as it is, so a
    /// describe never fails where the run itself wouldn't, as inside a
    /// transaction, where its error would end the transaction.
    pub(crate) async fn describe(
        &mut self,
        client: &Client,
        text: &str,
        params: &[Type],
        route: Route,
        prefix: Option<&str>,
    ) -> Result<Vec<(u32, String)>, Failed> {
        if !preparable(text) {
            return Ok(Vec::new());
        }
        if self.version.is_none() {
            let row = client
                .query_typed(
                    "SELECT pg_catalog.current_setting('server_version_num')::int4",
                    &[],
                )
                .await?;
            self.version = Some(row.first().map_or(0, |r| r.get(0)));
        }
        self.wrapped(client, route, prefix, Job::Describe(text, params))
            .await
    }

    /// Looks up each of `found`, a describe's result types, that the driver
    /// doesn't know on this connection.
    pub(crate) async fn teach(
        &mut self,
        client: &Client,
        found: &[(u32, String)],
        route: Route,
        prefix: Option<&str>,
    ) -> Result<(), Failed> {
        if found.iter().all(|(oid, _)| self.taught.contains(oid)) {
            return Ok(());
        }
        self.wrapped(client, route, prefix, Job::Teach(found))
            .await
            .map(drop)
    }

    /// Runs `job` as `route` says: straight, or in a transaction of its own
    /// behind a pooler, with the driver's lookup statements put back and
    /// removed when the caches are off.
    async fn wrapped(
        &mut self,
        client: &Client,
        route: Route,
        prefix: Option<&str>,
        job: Job<'_>,
    ) -> Result<Vec<(u32, String)>, Failed> {
        let before = match route {
            Route::Direct => HashMap::new(),
            Route::Pooled => {
                client.simple_query("BEGIN").await?;
                HashMap::new()
            }
            Route::Pinned => match statements(client).await {
                Ok(before) => before,
                Err(e) => {
                    let _ = client.simple_query("ROLLBACK").await;
                    return Err(Failed::Pg(e));
                }
            },
        };
        let mut ours = Vec::new();
        let r = self
            .job(client, route, prefix, job, &before, &mut ours)
            .await;
        if route == Route::Direct {
            return match r {
                Err(Failed::Unpreparable) => Ok(Vec::new()),
                r => r,
            };
        }
        // A prepared statement outlives a rollback, so each one this made is
        // removed before the transaction ends.
        let mut end = String::new();
        if r.is_err() {
            end.push_str(if route == Route::Pooled {
                "ROLLBACK"
            } else {
                "ROLLBACK TO SAVEPOINT morm_describe; "
            });
        }
        if route == Route::Pinned {
            for n in &ours {
                end.push_str(&format!("DEALLOCATE {}; ", crate::reads::quote_ident(n)));
            }
            end.push_str("COMMIT");
        } else if r.is_ok() {
            end.push_str("COMMIT");
        }
        let ended = client.simple_query(&end).await;
        let found = match r {
            Err(Failed::Unpreparable) => Vec::new(),
            r => r?,
        };
        if let Err(e) = ended {
            let _ = client.simple_query("ROLLBACK").await;
            return Err(Failed::Pg(e));
        }
        Ok(found)
    }

    async fn job(
        &mut self,
        client: &Client,
        route: Route,
        prefix: Option<&str>,
        job: Job<'_>,
        before: &HashMap<String, String>,
        ours: &mut Vec<String>,
    ) -> Result<Vec<(u32, String)>, Failed> {
        let found = match job {
            Job::Describe(text, params) if self.version < Some(160_000) => {
                return self
                    .described_by_driver(client, text, params, route, before, ours)
                    .await;
            }
            Job::Describe(text, params) => result_types(client, text, params).await?,
            Job::Teach(found) => found.to_vec(),
        };
        let mut oids = Vec::new();
        let mut names = Vec::new();
        for (oid, name) in &found {
            if !self.taught.contains(oid) {
                oids.push(*oid);
                names.push(name.as_str());
            }
        }
        if names.is_empty() {
            return Ok(found);
        }
        if route == Route::Pinned {
            self.put_back(client, before, ours).await?;
            let teach = teaching(None, &names);
            prepare(client, &teach).await?;
            // The driver's new lookup statements, kept for the next session.
            for (n, (t, params)) in statements_with_params(client).await? {
                if t != teach && !before.contains_key(&n) && !ours.contains(&n) {
                    self.kept.push(Kept {
                        name: n.clone(),
                        text: t,
                        params,
                    });
                    ours.push(n);
                }
            }
        } else {
            prepare(client, &teaching(prefix, &names)).await?;
        }
        self.taught.extend(oids);
        Ok(found)
    }

    /// Postgres 15's describe, which has no `result_types`: the driver's
    /// own prepare of the statement, which looks up each result type before
    /// it returns. Behind a pooler with the caches on the text starts with
    /// a comment of its own, so PgBouncer, which shares a server statement
    /// among clients by its text, never answers it from a statement planned
    /// before a change; with the caches off the driver's lookup statements
    /// are put back first and kept after, as for a lookup.
    async fn described_by_driver(
        &mut self,
        client: &Client,
        text: &str,
        params: &[Type],
        route: Route,
        before: &HashMap<String, String>,
        ours: &mut Vec<String>,
    ) -> Result<Vec<(u32, String)>, Failed> {
        if route == Route::Pinned {
            self.put_back(client, before, ours).await?;
        }
        let sent = if route == Route::Pooled {
            format!(
                "/* morm describe {} */ {text}",
                DESCRIBES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            )
        } else {
            text.to_owned()
        };
        let statement = match client.prepare_typed(&sent, params).await {
            Ok(s) => s,
            Err(e) => {
                return Err(match e.code() {
                    Some(
                        &tokio_postgres::error::SqlState::SYNTAX_ERROR
                        | &tokio_postgres::error::SqlState::IN_FAILED_SQL_TRANSACTION,
                    ) => Failed::Unpreparable,
                    _ => Failed::Pg(e),
                });
            }
        };
        let mut found: Vec<(u32, String)> = Vec::new();
        for c in statement.columns() {
            let t = c.type_();
            if Type::from_oid(t.oid()).is_none() && !found.iter().any(|(o, _)| *o == t.oid()) {
                let name = format!(
                    "{}.{}",
                    crate::reads::quote_ident(t.schema()),
                    crate::reads::quote_ident(t.name())
                );
                found.push((t.oid(), name));
            }
        }
        // Its Close is sent as it drops, before anything below.
        drop(statement);
        self.taught.extend(found.iter().map(|(o, _)| *o));
        if route == Route::Pinned {
            for (n, (t, params)) in statements_with_params(client).await? {
                if t != sent && !before.contains_key(&n) && !ours.contains(&n) {
                    self.kept.push(Kept {
                        name: n.clone(),
                        text: t,
                        params,
                    });
                    ours.push(n);
                }
            }
        }
        Ok(found)
    }

    /// Puts back each kept lookup statement this server session doesn't
    /// have, naming it in `ours`; one another client left under that name
    /// with other text would answer the driver's bind wrongly, so it's
    /// refused.
    async fn put_back(
        &self,
        client: &Client,
        before: &HashMap<String, String>,
        ours: &mut Vec<String>,
    ) -> Result<(), Failed> {
        let mut put = String::new();
        for k in &self.kept {
            match before.get(&k.name) {
                Some(text) if *text == k.text => {}
                Some(_) => {
                    return Err(Failed::Refused(Error::Config {
                        message: format!(
                            "behind `pooler = \"transaction\"` with the caches off, a server \
                             session already has a prepared statement named `{}` that isn't \
                             the driver's type lookup: another client left it there",
                            k.name
                        )
                        .into(),
                    }));
                }
                None => {
                    put.push_str(&format!(
                        "PREPARE {}({}) AS {}; ",
                        crate::reads::quote_ident(&k.name),
                        k.params,
                        k.text
                    ));
                    ours.push(k.name.clone());
                }
            }
        }
        if !put.is_empty() {
            client.simple_query(&put).await?;
        }
        Ok(())
    }
}

/// Whether `text` is a statement `PREPARE` takes: its first word, after
/// white space, comments and opening parentheses, is `SELECT`, `WITH`,
/// `VALUES`, `TABLE`, `INSERT`, `UPDATE`, `DELETE` or `MERGE`.
fn preparable(text: &str) -> bool {
    let mut rest = text;
    loop {
        let t = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '(');
        if let Some(after) = t.strip_prefix("--") {
            rest = after.split_once('\n').map_or("", |(_, r)| r);
        } else if let Some(after) = t.strip_prefix("/*") {
            rest = after.split_once("*/").map_or("", |(_, r)| r);
        } else {
            rest = t;
            break;
        }
    }
    let word: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    [
        "SELECT", "WITH", "VALUES", "TABLE", "INSERT", "UPDATE", "DELETE", "MERGE",
    ]
    .iter()
    .any(|k| word.eq_ignore_ascii_case(k))
}

/// What a wrapped lookup does.
enum Job<'a> {
    /// Describes a statement, then looks up its result types.
    Describe(&'a str, &'a [Type]),
    /// Looks up result types a describe found.
    Teach(&'a [(u32, String)]),
}

/// A statement's result types that aren't built in, by SQL `PREPARE` and
/// `pg_prepared_statements`, each domain as its base.
async fn result_types(
    client: &Client,
    text: &str,
    params: &[Type],
) -> Result<Vec<(u32, String)>, Failed> {
    let name = format!(
        "_morm_describe_{}",
        DESCRIBES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let mut sql = format!("PREPARE {name}");
    if !params.is_empty() {
        sql.push('(');
        for (i, t) in params.iter().enumerate() {
            if i > 0 {
                sql.push_str(", ");
            }
            sql.push_str(&format!("{}.{}", t.schema(), t.name()));
        }
        sql.push(')');
    }
    sql.push_str(" AS ");
    sql.push_str(text);
    // A statement `PREPARE` refuses anyway is a syntax error here, and in a
    // failed transaction every statement is refused: the run itself
    // reports either.
    if let Err(e) = client.query_typed(&sql, &[]).await {
        return Err(match e.code() {
            Some(
                &tokio_postgres::error::SqlState::SYNTAX_ERROR
                | &tokio_postgres::error::SqlState::IN_FAILED_SQL_TRANSACTION,
            ) => Failed::Unpreparable,
            _ => Failed::Pg(e),
        });
    }
    let found = client
        .query_typed(RESULT_TYPES, &[(&name as &(dyn ToSql + Sync), Type::TEXT)])
        .await;
    let gone = client.query_typed(&format!("DEALLOCATE {name}"), &[]).await;
    let found = found?;
    gone?;
    let mut out = Vec::new();
    for row in &found {
        let oid: u32 = row.try_get(0)?;
        let name: &str = row.try_get(1)?;
        if Type::from_oid(oid).is_none() {
            out.push((oid, name.to_owned()));
        }
    }
    Ok(out)
}

/// Starts a pinned describe's transaction and lists the session's prepared
/// statements by name, with their text.
async fn statements(client: &Client) -> Result<HashMap<String, String>, tokio_postgres::Error> {
    let sql = "BEGIN; SAVEPOINT morm_describe; \
               SELECT name, statement FROM pg_catalog.pg_prepared_statements";
    let mut out = HashMap::new();
    for m in client.simple_query(sql).await? {
        if let SimpleQueryMessage::Row(row) = m
            && let (Some(name), Some(text)) = (row.get(0), row.get(1))
        {
            out.insert(name.to_owned(), text.to_owned());
        }
    }
    Ok(out)
}

/// The session's prepared statements by name, with their text and their
/// parameter types as `PREPARE` lists them.
async fn statements_with_params(
    client: &Client,
) -> Result<Vec<(String, (String, String))>, tokio_postgres::Error> {
    let sql = "SELECT name, statement, \
               array_to_string(parameter_types::text[], ', ') \
               FROM pg_catalog.pg_prepared_statements";
    let mut out = Vec::new();
    for m in client.simple_query(sql).await? {
        if let SimpleQueryMessage::Row(row) = m
            && let (Some(name), Some(text)) = (row.get(0), row.get(1))
        {
            let params = row.get(2).unwrap_or("").to_owned();
            out.push((name.to_owned(), (text.to_owned(), params)));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::preparable;

    // covers: R-0716
    #[test]
    fn only_a_statement_prepare_takes_is_described() {
        for text in [
            "SELECT 1",
            "  /* t */ -- x\n (select 1)",
            "WITH a AS (SELECT 1) SELECT * FROM a",
            "values (1)",
            "INSERT INTO t VALUES (1) RETURNING *",
            "update t set a = 1",
            "DELETE FROM t",
            "MERGE INTO t USING s ON true WHEN MATCHED THEN DO NOTHING",
            "TABLE t",
        ] {
            assert!(preparable(text), "{text}");
        }
        for text in [
            "BEGIN",
            "ROLLBACK",
            "LOCK TABLE r",
            "SET x = 1",
            "EXPLAIN SELECT 1",
            "SHOW x",
            "",
            "/* open",
        ] {
            assert!(!preparable(text), "{text}");
        }
    }
}
