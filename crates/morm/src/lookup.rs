//! Result types the driver doesn't know, so a run never stops at one
//! (S15-14, S15-19, R-0716).
//!
//! tokio-postgres's `query_typed` looks a result column's type it doesn't
//! know up when the row description arrives, through statements of its own
//! on the same connection, while the first query's rows fill its response
//! channel; past about 200 rows the lookup's answer is never read and the
//! run never returns. Its `prepare` looks each type up before it returns,
//! from the statement itself, so it needs no type's name and no privilege on
//! its schema. So `exec.rs` describes each text through `prepare` before it
//! runs it, and straight to Postgres runs that very statement.
//!
//! Behind a pooler the two can reach two server sessions, so the run is a
//! `query_typed` of its own, decoded by what its own answer describes, and
//! when a type changed since the describe to one the connection has never
//! met, [`crate::wire`] keeps the answer aside until [`learn`] has had the
//! type looked up. With the caches off, a statement the driver prepares is on
//! one server session only, and so are its lookup statements:
//!
//! - raw SQL is described and run inside one transaction ([`Types::begin`],
//!   [`end`]), which keeps one session, and whose lock has an `ALTER` of a
//!   table it reads wait until the rows are read. The driver's lookup
//!   statements are put back when a session lacks them, and removed before
//!   the transaction ends;
//! - a read through morm's select lists, which cast every type the driver
//!   doesn't know to `text`, isn't described: [`crate::wire`] catches the
//!   lookup of a column whose type isn't the one the model was built with,
//!   and [`mismatch`]'s error ends the read instead. A
//!   model with a type that has no text form is refused before anything is
//!   sent ([`refuse`]).

use std::collections::HashMap;
use std::fmt::Write as _;

use tokio_postgres::error::SqlState;
use tokio_postgres::types::{Kind, Type};
use tokio_postgres::{Client, SimpleQueryMessage, Statement};

use crate::reads::quote_ident;
use crate::wire::{Prepared, Unknown, Wire};
use crate::{Error, SchemaFinding};

/// `Model::__LOOKUPS`' entry for one read column: its column type when it
/// has no read cast, else `""`. Not public API.
#[doc(hidden)]
pub const fn lookup_type(read_as: &'static str, cast: &'static str) -> &'static str {
    if read_as.is_empty() { cast } else { "" }
}

/// Refuses, before anything is sent, a read of a model with a type the
/// driver would have to look up, behind a pooler with the caches off.
pub(crate) fn refuse(list: &'static [&'static str]) -> Result<(), Error> {
    let unknown = list.iter().find(|cast| {
        !cast.is_empty() && !morm_core::cast::is_built_in(&morm_core::cast::type_key(cast))
    });
    match unknown {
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

/// The error of a run behind a pooler with the caches off that met a type
/// the driver doesn't know: one finding for each such column, or one for the
/// whole result when the columns can't be told.
pub(crate) fn mismatch(table: &'static str, columns: Vec<Unknown>) -> Error {
    let expected = "a built-in type, or one it casts to text";
    let problem = "its type isn't the one this binary was built with, or its `expr` returns a \
                   type that isn't built in, and behind `pooler = \"transaction\"` with \
                   `statement_cache` and `shape_cache` at 0 such a column can't be read, so \
                   morm closed the connection, and a write may have taken effect: build with \
                   the column's new type, cast the `expr` to text, or turn the caches on \
                   behind a PgBouncer that keeps prepared statements";
    let finding = |column: Option<String>, found: String| SchemaFinding {
        table: if table.is_empty() {
            "the statement's result".to_owned()
        } else {
            table.to_owned()
        },
        column,
        expected: expected.to_owned(),
        found,
        problem: problem.to_owned(),
    };
    let findings: Vec<_> = if columns.is_empty() {
        vec![finding(None, "a type that isn't built in".to_owned())]
    } else {
        columns
            .into_iter()
            .map(|c| finding(Some(c.column), format!("the type with OID {}", c.oid)))
            .collect()
    };
    Error::SchemaMismatch(findings.into())
}

/// How a statement behind a pooler with the caches off runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Raw {
    /// Described and run in one transaction: it can return any type, and
    /// Postgres takes it in a transaction block.
    InTransaction,
    /// `CALL`, whose procedure may end transactions, which it can't inside
    /// one: described in a transaction of its own, for its `INOUT`
    /// parameters' types, then run alone, watched.
    Alone,
    /// Anything else: a utility, whose result, if any, is of built-in
    /// types, and which a transaction block may refuse, as it does
    /// `VACUUM`. Run alone, watched.
    Utility,
}

/// Whether `text` may be run once more after an error: it's of a kind
/// Postgres always runs in one transaction, so the error undid all of it. A
/// `CALL` or a `DO` may have committed first, as its body says, and so may a
/// utility such as `VACUUM` or `CREATE INDEX CONCURRENTLY` (S15-31).
pub(crate) fn rerunnable(text: &str) -> bool {
    raw(text) == Raw::InTransaction
}

/// How `text` runs, by its first word, after white space, comments, nested
/// ones too, empty statements and opening parentheses.
pub(crate) fn raw(text: &str) -> Raw {
    let word = first_word(text);
    let is = |words: &[&str]| words.iter().any(|w| word.eq_ignore_ascii_case(w));
    if is(&[
        "SELECT", "WITH", "VALUES", "TABLE", "INSERT", "UPDATE", "DELETE", "MERGE", "FETCH",
        "EXECUTE",
    ]) {
        Raw::InTransaction
    } else if is(&["CALL"]) {
        Raw::Alone
    } else {
        Raw::Utility
    }
}

/// Whether `text` returns the rows of another statement, a cursor's or an
/// SQL-level `PREPARE`'s, whose columns can change with no error from
/// Postgres, straight to it too: it's never cached (S15-36, choice C).
pub(crate) fn borrows(text: &str) -> bool {
    let word = first_word(text);
    word.eq_ignore_ascii_case("FETCH") || word.eq_ignore_ascii_case("EXECUTE")
}

fn first_word(text: &str) -> &str {
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(|c: char| {
            c.is_ascii_whitespace() || matches!(c, '\u{b}' | '(' | ';')
        });
        if let Some(line) = rest.strip_prefix("--") {
            rest = line.split_once(['\n', '\r']).map_or("", |(_, r)| r);
        } else if rest.starts_with("/*") {
            rest = after_comment(rest);
        } else {
            let end = rest
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(rest.len());
            return &rest[..end];
        }
    }
}

/// What follows the block comment `text` starts with, which holds any
/// nested in it, as Postgres reads it; nothing when it's left open.
fn after_comment(text: &str) -> &str {
    let bytes = text.as_bytes();
    let (mut at, mut depth) = (0, 0_usize);
    while at + 1 < bytes.len() {
        match &bytes[at..at + 2] {
            b"/*" => depth += 1,
            b"*/" => depth -= 1,
            _ => {
                at += 1;
                continue;
            }
        }
        at += 2;
        if depth == 0 {
            return &text[at..];
        }
    }
    ""
}

/// How often a text is prepared again when a type went ([`gone`]).
pub(crate) const TRIES: u32 = 3;

/// Whether a prepare failed because a type its text returned was dropped
/// before the driver looked it up, as when a migration swaps an enum: the
/// lookup gave no row, which the driver calls an unexpected message, the one
/// error it has with no cause on an open connection. The text hasn't run, so
/// it can be prepared again, which then finds the new type.
pub(crate) fn gone(client: &Client, error: &tokio_postgres::Error) -> bool {
    !client.is_closed() && std::error::Error::source(error).is_none()
}

/// Describes `text` through the driver's `prepare`, behind a pooler: sent
/// with no name, so nothing of it stays there, and every result type is
/// looked up before this returns.
pub(crate) async fn describe(
    client: &Client,
    wire: &Wire,
    text: &str,
    params: &[Type],
) -> Result<Statement, tokio_postgres::Error> {
    wire.unname(text);
    let result = client.prepare_typed(text, params).await;
    match &result {
        Ok(statement) => wire.met(statement.columns()),
        Err(_) => wire.forget(),
    }
    result
}

/// Has the driver look up `oids`, types a result kept aside is of, by the
/// parameters of a statement that is described and never run. `cached`: the
/// caches are on, so the driver's lookup statements may have names.
pub(crate) async fn learn(
    types: &mut Types,
    client: &Client,
    wire: &Wire,
    oids: &[u32],
    cached: bool,
) -> Result<(), Failed> {
    let mut text = String::from("SELECT");
    let mut params = Vec::with_capacity(oids.len());
    for (i, &oid) in oids.iter().enumerate() {
        let _ = write!(text, "{} ${}", if i == 0 { "" } else { "," }, i + 1);
        // Only its OID is sent.
        params.push(Type::new(String::new(), oid, Kind::Simple, String::new()));
    }
    if cached {
        describe(client, wire, &text, &params).await?;
    } else {
        let begun = types.begin(client, wire, &text, &params).await?;
        end(client, begun, true).await?;
    }
    Ok(())
}

/// What a run in a transaction of its own failed on.
pub(crate) enum Failed {
    /// The server refused a statement, or the connection was lost.
    Pg(tokio_postgres::Error),
    /// morm refused.
    Refused(Error),
}

impl From<tokio_postgres::Error> for Failed {
    fn from(e: tokio_postgres::Error) -> Self {
        Failed::Pg(e)
    }
}

/// What the driver has prepared for its own lookups on one connection behind
/// a pooler with the caches off: each statement put back by name on a server
/// session that lacks it, so it's there when the driver binds it. Empty
/// anywhere else.
#[derive(Default)]
pub(crate) struct Types {
    kept: Vec<Prepared>,
}

/// A text described in a transaction of its own.
pub(crate) struct Begun {
    /// Sent with no name ([`describe`]), so the session's unnamed
    /// statement until its next simple query or unnamed `Parse`.
    pub(crate) statement: Statement,
    /// The driver's lookup statements made or put back in the transaction,
    /// which the session must not keep.
    names: Vec<String>,
}

const LIST: &str = "SELECT name FROM pg_catalog.pg_prepared_statements";

impl Types {
    /// Starts a transaction and prepares `text` in it through the driver,
    /// which looks up each result type it doesn't know before it returns.
    /// A failure has ended the transaction.
    pub(crate) async fn begin(
        &mut self,
        client: &Client,
        wire: &Wire,
        text: &str,
        params: &[Type],
    ) -> Result<Begun, Failed> {
        let start = "BEGIN; SELECT name, statement FROM pg_catalog.pg_prepared_statements";
        let mut before = HashMap::new();
        let rows = match simple_rows(client, start).await {
            Ok(rows) => rows,
            Err(e) => {
                // It may have failed after the `BEGIN`.
                let _ = client.simple_query("ROLLBACK").await;
                return Err(Failed::Pg(e));
            }
        };
        for row in rows {
            if let (Some(name), Some(text)) = (row.get(0), row.get(1)) {
                before.insert(name.to_owned(), text.to_owned());
            }
        }
        let mut names = Vec::new();
        let prepared = self
            .prepare(client, wire, text, params, &before, &mut names)
            .await;
        match prepared {
            Ok(statement) => Ok(Begun { statement, names }),
            Err(e) => {
                let _ = remove(client, &names, false).await;
                Err(e)
            }
        }
    }

    async fn prepare(
        &mut self,
        client: &Client,
        wire: &Wire,
        text: &str,
        params: &[Type],
        before: &HashMap<String, String>,
        names: &mut Vec<String>,
    ) -> Result<Statement, Failed> {
        // Another client's statement under the name of one of the driver's
        // would answer its bind wrongly.
        if let Some(k) = self
            .kept
            .iter()
            .find(|k| before.get(&k.name).is_some_and(|text| !is(text, k)))
        {
            return Err(Failed::Refused(Error::Config {
                message: format!(
                    "behind `pooler = \"transaction\"` with the caches off, a server session \
                     already has a prepared statement named `{}` that isn't the driver's type \
                     lookup: another client left it there",
                    k.name
                )
                .into(),
            }));
        }
        // The driver numbers each statement it prepares, so a name another
        // client left on the session is passed by trying again, at most
        // once for each.
        let mut taken = before.len();
        let mut put_back = false;
        let mut tries = TRIES;
        loop {
            wire.record();
            let result = describe(client, wire, text, params).await;
            let mut sent = wire.recorded();
            // `text`'s own, which goes first, with no name.
            sent.drain(..sent.len().min(1));
            let error = match result {
                Ok(statement) => {
                    names.extend(sent.iter().map(|p| p.name.clone()));
                    self.kept.extend(sent);
                    return Ok(statement);
                }
                Err(e) => e,
            };
            let code = error.code();
            let missing = code == Some(&SqlState::INVALID_SQL_STATEMENT_NAME) && !put_back;
            if sent.is_empty() && !missing && !gone(client, &error) {
                // The text's own error, or the connection's.
                return Err(Failed::Pg(error));
            }
            // What the server took of them is on the session still: a
            // rollback doesn't remove a statement. The chained transaction
            // keeps the session, so they can be removed.
            let list = format!("ROLLBACK AND CHAIN; {LIST}");
            let Ok(there) = simple_rows(client, &list).await else {
                return Err(Failed::Pg(error));
            };
            sent.retain(|p| {
                !before.contains_key(&p.name) && there.iter().any(|r| r.get(0) == Some(&*p.name))
            });
            names.extend(sent.iter().map(|p| p.name.clone()));
            self.kept.extend(sent);
            if missing && !self.kept.is_empty() {
                put_back = true;
                let mut sql = String::new();
                for k in &self.kept {
                    if !before.contains_key(&k.name) && !names.contains(&k.name) {
                        // Each of the driver's lookups takes one OID.
                        let name = quote_ident(&k.name);
                        let _ = write!(sql, "PREPARE {name}(pg_catalog.oid) AS {}; ", k.text);
                        names.push(k.name.clone());
                    }
                }
                client.simple_query(&sql).await?;
            } else if code == Some(&SqlState::DUPLICATE_PSTATEMENT) && taken > 0 {
                taken -= 1;
            } else if gone(client, &error) && tries > 0 {
                tries -= 1;
            } else {
                return Err(Failed::Pg(error));
            }
        }
    }
}

/// Whether a server session's statement is the driver's lookup `k`: with
/// its text, or put back by a `PREPARE`.
fn is(text: &str, k: &Prepared) -> bool {
    text == k.text || (text.starts_with("PREPARE ") && text.ends_with(&*k.text))
}

/// Ends a transaction [`Types::begin`] started, with `COMMIT` when `commit`,
/// else with `ROLLBACK`, removing every statement it left on the session
/// first, so the pooler can't hand the session on between. The transaction
/// is over whatever this returns.
pub(crate) async fn end(
    client: &Client,
    begun: Begun,
    commit: bool,
) -> Result<(), tokio_postgres::Error> {
    remove(client, &begun.names, commit).await
}

async fn remove(
    client: &Client,
    names: &[String],
    mut commit: bool,
) -> Result<(), tokio_postgres::Error> {
    let mut failed = None;
    let mut sql = String::new();
    // Only when the driver looked a type up in the transaction.
    if !names.is_empty() {
        // Only what the session lists is removed, so a `DEALLOCATE` never
        // fails: the SQL may have dropped the statements itself, as a
        // function can, and a PgBouncer that keeps prepared statements has
        // them there under names of its own, for it to remove.
        let list = async |commit: bool| {
            let chain = if commit { "" } else { "ROLLBACK AND CHAIN; " };
            simple_rows(client, &format!("{chain}{LIST}")).await
        };
        let mut there = list(commit).await;
        if commit && let Err(e) = there {
            // The run failed on the server after its caller left its rows.
            (commit, failed) = (false, Some(e));
            there = list(false).await;
        }
        for name in names {
            let listed = |row: &tokio_postgres::SimpleQueryRow| row.get(0) == Some(&**name);
            if there.iter().flatten().any(listed) {
                let _ = write!(sql, "DEALLOCATE {}; ", quote_ident(name));
            }
        }
    }
    sql.push_str(if commit { "COMMIT" } else { "ROLLBACK" });
    let ended = client.simple_query(&sql).await;
    match failed {
        Some(e) => Err(e),
        None => ended.map(drop),
    }
}

async fn simple_rows(
    client: &Client,
    sql: &str,
) -> Result<Vec<tokio_postgres::SimpleQueryRow>, tokio_postgres::Error> {
    let messages = client.simple_query(sql).await?;
    Ok(messages
        .into_iter()
        .filter_map(|m| match m {
            SimpleQueryMessage::Row(row) => Some(row),
            _ => None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::task::{Context, Poll};

    use tokio::io::{
        AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, DuplexStream, ReadBuf,
    };

    use super::*;
    use crate::wire::{Layer, Writer};

    /// A connection's stream, by way of its wire, as `connect.rs` has it.
    struct Through {
        to: DuplexStream,
        wire: Arc<Wire>,
        writer: Writer,
    }

    impl AsyncRead for Through {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Pin::new(&mut self.to).poll_read(cx, buf)
        }
    }

    impl AsyncWrite for Through {
        fn poll_write(
            self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            let this = self.get_mut();
            let to = Pin::new(&mut this.to);
            this.writer
                .poll_write(Some(&this.wire), Layer::Socket, to, cx, buf)
        }

        fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            let this = self.get_mut();
            this.writer.poll_out(Pin::new(&mut this.to), cx)
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.to).poll_shutdown(cx)
        }
    }

    /// A server that takes any statement but one naming `nosuch`, and
    /// returns the body of each `Parse` and `Close` it got.
    async fn server(mut sock: DuplexStream) -> Vec<Vec<u8>> {
        let len = sock.read_u32().await.unwrap() as usize;
        sock.read_exact(&mut vec![0; len - 4]).await.unwrap();
        sock.write_all(b"R\0\0\0\x08\0\0\0\0Z\0\0\0\x05I")
            .await
            .unwrap();
        let (mut seen, mut failed) = (Vec::new(), false);
        while let Ok(tag) = sock.read_u8().await {
            let len = sock.read_u32().await.unwrap() as usize;
            let mut body = vec![0; len - 4];
            sock.read_exact(&mut body).await.unwrap();
            let answer: &[u8] = match tag {
                b'S' => {
                    failed = false;
                    b"Z\0\0\0\x05I"
                }
                b'P' if body.windows(6).any(|w| w == b"nosuch") => {
                    failed = true;
                    b"E\0\0\0\x1dSERROR\0VERROR\0C42P01\0Mx\0\0"
                }
                _ if failed => b"",
                b'P' => b"1\0\0\0\x04",
                b'D' => b"t\0\0\0\x06\0\0n\0\0\0\x04",
                b'C' => b"3\0\0\0\x04",
                _ => break,
            };
            if matches!(tag, b'P' | b'C') {
                seen.push(body);
            }
            sock.write_all(answer).await.unwrap();
        }
        seen
    }

    // A describe that fails leaves nothing behind that later messages are
    // searched for, whether the server refused the text or the driver never
    // sent it, and touches no statement described before it.
    // covers: R-0716
    #[tokio::test]
    async fn a_failed_describe_is_forgotten() {
        let (to, end) = tokio::io::duplex(1 << 16);
        let wire = Arc::new(Wire::default());
        let through = Through {
            to,
            wire: wire.clone(),
            writer: Writer::default(),
        };
        let server = tokio::spawn(server(end));
        let (client, connection) = tokio_postgres::Config::new()
            .user("x")
            .connect_raw(through, tokio_postgres::NoTls)
            .await
            .unwrap();
        let connection = tokio::spawn(connection);
        let describe = |text: &'static str| super::describe(&client, &wire, text, &[]);
        for text in ["SELECT nosuch", "SELECT nosuch", "SELECT '\0'"] {
            let e = describe(text).await.unwrap_err();
            assert_eq!(e.code().is_some(), text.contains("nosuch"), "{e:?}");
            assert_eq!(wire.unnamed(), 0, "{text}");
        }
        let (first, second) = (describe("SELECT 1").await, describe("SELECT 2").await);
        drop(first.unwrap());
        // Its close went out before this, and the second's hasn't.
        describe("SELECT nosuch").await.unwrap_err();
        assert_eq!(wire.unnamed(), 1);
        drop(second.unwrap());
        describe("SELECT nosuch").await.unwrap_err();
        assert_eq!(wire.unnamed(), 0);
        drop(client);
        connection.await.unwrap().unwrap();
        let seen = server.await.unwrap();
        // No name reached the server, in a `Parse` or a `Close`.
        assert_eq!(seen.len(), 8, "{seen:?}");
        assert!(seen.iter().all(|b| b[0] == 0 || b == b"P\0"), "{seen:?}");
    }

    // covers: R-0716, R-0983
    #[test]
    fn a_statement_runs_by_its_first_word() {
        for text in [
            "SELECT 1",
            "  /* t */ -- x\n (select 1)",
            "/* a /* b */ c */ SELECT 1",
            "/* a /* b /* c */*/ */-- d\r\n/**/((SELECT 1))",
            "/*/* x */*/SELECT 1",
            "WITH a AS (SELECT 1) SELECT * FROM a",
            "values (1)",
            "INSERT INTO t VALUES (1) RETURNING *",
            "update t set a = 1",
            "DELETE FROM t",
            "MERGE INTO t USING s ON true WHEN MATCHED THEN DO NOTHING",
            "TABLE t",
            "FETCH 100 FROM c",
            "execute p(1)",
            ";; SELECT 1",
            "; /* a */ ; (VALUES (1))",
        ] {
            assert_eq!(raw(text), Raw::InTransaction, "{text}");
            assert!(rerunnable(text), "{text}");
        }
        assert_eq!(raw("/* x */ call p(1)"), Raw::Alone);
        assert!(!rerunnable("/* x */ call p(1)"));
        for text in [
            "BEGIN",
            "ROLLBACK",
            "LOCK TABLE r",
            "SET x = 1",
            "VACUUM t",
            "DO $$ BEGIN COMMIT; END $$",
            "CREATE INDEX CONCURRENTLY i ON t (a)",
            "EXPLAIN SELECT 1",
            "SHOW x",
            "",
            "/* open",
            "/* a /* b */ SELECT 1",
            "-- SELECT",
            "SELECTED",
        ] {
            assert_eq!(raw(text), Raw::Utility, "{text}");
            assert!(!rerunnable(text), "{text}");
        }
    }
}
