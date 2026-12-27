//! Result types looked up before an unnamed run reads rows (S15-14, R-1220).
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
//!   far when it opens, and one met later before its first unnamed run;
//! - a statement whose result types can't be known ahead, such as raw SQL,
//!   is described first, which looks each of them up.
//!
//! Behind a pooler with the caches off, the driver's lookup statements would
//! be left on one server session and missing on the next, so a describe
//! runs in a transaction of its own, puts back the lookup statements the
//! driver already has, and removes every statement it prepared before it
//! commits; and a model with a type that has no text form is refused, since
//! its reads would need lookups on every server session.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use tokio_postgres::types::Type;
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
    /// morm refused before anything was sent.
    Refused(Error),
}

impl From<tokio_postgres::Error> for Failed {
    fn from(e: tokio_postgres::Error) -> Self {
        Failed::Pg(e)
    }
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
    /// The driver's lookup statements, behind a pooler with the caches off.
    kept: Vec<Kept>,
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

impl Types {
    /// Makes sure the driver knows every type in a model's `list` before an
    /// unnamed run on `client` reads rows: once per list per connection.
    pub(crate) async fn known(
        &mut self,
        client: &Client,
        list: &'static [&'static str],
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
            look_up(client, &names).await?;
        }
        self.handled.insert(key);
        Ok(())
    }

    /// When a connection opens, straight to Postgres or behind a pooler with
    /// the caches on: looks up every type of every model met so far in this
    /// process, in one statement. If that fails, as when a model's type
    /// isn't in this database, nothing is marked, and each model's first
    /// unnamed run looks its own up.
    pub(crate) async fn at_open(&mut self, client: &Client) {
        let lists: Vec<_> = MET.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut names = Vec::new();
        for list in &lists {
            needed(list, &mut names);
        }
        if names.is_empty() || look_up(client, &names).await.is_ok() {
            self.handled.extend(lists.iter().map(|&l| key(l)));
        }
    }

    /// Describes `text` before its unnamed run, which makes the driver look
    /// up every result type it doesn't know, before any row comes. Behind
    /// a pooler with the caches off (`pinned`), it runs in a transaction of
    /// its own, so every statement reaches one server session, with the
    /// driver's lookup statements put back first and every statement it
    /// prepared removed before it commits.
    pub(crate) async fn describe(
        &mut self,
        client: &Client,
        text: &str,
        params: &[Type],
        pinned: bool,
    ) -> Result<(), Failed> {
        if !pinned {
            let statement = client.prepare_typed(text, params).await?;
            drop(statement);
            return Ok(());
        }
        let before = statements(client, "BEGIN; SAVEPOINT morm_describe; ").await?;
        // Each kept statement this session doesn't have is put back, and
        // removed again at the end; one another client left under that name
        // with other text would answer the driver's bind wrongly.
        let mut ours: Vec<String> = Vec::new();
        let mut put = String::new();
        for k in &self.kept {
            match before.get(&k.name) {
                Some(text) if *text == k.text => {}
                Some(_) => {
                    let _ = client.simple_query("ROLLBACK").await;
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
        if !put.is_empty()
            && let Err(e) = client.simple_query(&put).await
        {
            let _ = client.simple_query("ROLLBACK").await;
            return Err(Failed::Pg(e));
        }
        let described = client.prepare_typed(text, params).await;
        let failed = match described {
            Ok(statement) => {
                let after = statements_with_params(client).await;
                // The described statement's own Close is sent as it drops.
                drop(statement);
                match after {
                    Ok(after) => {
                        for (n, (t, params)) in after {
                            if t != text && !before.contains_key(&n) && !ours.contains(&n) {
                                self.kept.push(Kept {
                                    name: n.clone(),
                                    text: t,
                                    params,
                                });
                                ours.push(n);
                            }
                        }
                        None
                    }
                    Err(e) => Some(e),
                }
            }
            Err(e) => {
                let _ = client
                    .simple_query("ROLLBACK TO SAVEPOINT morm_describe")
                    .await;
                Some(e)
            }
        };
        // A prepared statement outlives a rollback, so each one this
        // describe made is removed before the transaction ends.
        let mut end = String::new();
        for n in &ours {
            end.push_str(&format!("DEALLOCATE {}; ", crate::reads::quote_ident(n)));
        }
        end.push_str("COMMIT");
        let ended = client.simple_query(&end).await;
        if let Some(e) = failed {
            return Err(Failed::Pg(e));
        }
        if let Err(e) = ended {
            let _ = client.simple_query("ROLLBACK").await;
            return Err(Failed::Pg(e));
        }
        Ok(())
    }
}

/// Prepares `SELECT NULL::a, NULL::b, ..`, which makes the driver look up
/// each type, and drops it.
async fn look_up(client: &Client, names: &[&str]) -> Result<(), tokio_postgres::Error> {
    let mut text = String::from("SELECT ");
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        text.push_str("NULL::");
        text.push_str(name);
    }
    let statement = client.prepare_typed(&text, &[]).await?;
    drop(statement);
    Ok(())
}

/// The session's prepared statements by name, with their text, after
/// `start` (statements run first, in the same simple query).
async fn statements(
    client: &Client,
    start: &str,
) -> Result<HashMap<String, String>, tokio_postgres::Error> {
    let sql = format!("{start}SELECT name, statement FROM pg_catalog.pg_prepared_statements");
    let mut out = HashMap::new();
    for m in client.simple_query(&sql).await? {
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
