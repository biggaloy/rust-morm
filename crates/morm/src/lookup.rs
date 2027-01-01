//! Result types the driver doesn't know, so a run never stops at one
//! (S15-14, S15-19, R-0716).
//!
//! tokio-postgres's `query_typed` looks a result column's type it doesn't
//! know up when the row description arrives, through statements of its own
//! on the same connection, while the first query's rows fill its response
//! channel; past about 200 rows the lookup's answer is never read and the
//! run never returns. Its `prepare` looks each type up before it returns,
//! from the statement itself, so it needs no type's name and no privilege on
//! its schema. So `exec.rs` runs no statement through `query_typed` straight
//! to Postgres, or behind a pooler with the caches on: it prepares the text
//! and runs that statement, which is closed after.
//!
//! Behind a pooler with the caches off, a statement the driver prepares is
//! on one server session only, and so are its lookup statements:
//!
//! - raw SQL is prepared and run inside one transaction ([`Types::begin`],
//!   [`end`]), which keeps one session, and whose lock has an `ALTER` of a
//!   table it reads wait until the rows are read. The driver's lookup
//!   statements are put back when a session lacks them, and removed before
//!   the transaction ends;
//! - a read through morm's select lists, which cast every type the driver
//!   doesn't know to `text`, runs unnamed in one round trip, watched
//!   ([`crate::wire`]): a column whose type isn't the one the model was
//!   built with ends it in [`mismatch`]'s error instead. A model with a type
//!   that has no text form is refused before anything is sent ([`refuse`]).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use tokio_postgres::error::SqlState;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, SimpleQueryMessage, Statement};

use crate::reads::quote_ident;
use crate::wire::Unknown;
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

/// The error of a run that met a type the driver doesn't know behind a
/// pooler with the caches off: one finding for each such column, or one for
/// the whole result when the columns can't be told.
pub(crate) fn mismatch(table: &'static str, columns: Vec<Unknown>) -> Error {
    let finding = |column: Option<String>, found: String| SchemaFinding {
        table: if table.is_empty() {
            "the statement's result".to_owned()
        } else {
            table.to_owned()
        },
        column,
        expected: "a built-in type, or one it casts to text".to_owned(),
        found,
        problem: "its type isn't the one this binary was built with, or its `expr` returns a \
                  type that isn't built in, and behind `pooler = \"transaction\"` with \
                  `statement_cache` and `shape_cache` at 0 such a column can't be read, so morm \
                  closed the connection, and a write may have taken effect: build with the \
                  column's new type, cast the `expr` to text, or turn the caches on behind a \
                  PgBouncer that keeps prepared statements"
            .to_owned(),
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
    /// Prepared and run in one transaction: it can return any type, and
    /// Postgres takes it in a transaction block.
    InTransaction,
    /// `CALL`, whose procedure may end transactions, which it can't inside
    /// one: prepared in a transaction of its own, for its `INOUT`
    /// parameters' types, then run alone, watched.
    Alone,
    /// Anything else: a utility, whose result, if any, is of built-in
    /// types, and which a transaction block may refuse, as it does
    /// `VACUUM`. Run alone, watched.
    Utility,
}

/// How `text` runs, by its first word, after white space, comments, nested
/// ones too, and opening parentheses.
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

fn first_word(text: &str) -> &str {
    let mut rest = text;
    loop {
        rest =
            rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\u{b}' || c == '(');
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

/// One of the driver's own lookup statements, as a run found it prepared:
/// put back by name on a server session that lacks it, so it's there when
/// the driver binds it.
struct Kept {
    name: String,
    text: String,
    params: String,
}

/// What the driver has looked up on one connection behind a pooler with the
/// caches off. Empty anywhere else.
#[derive(Default)]
pub(crate) struct Types {
    /// The result types it knows, by oid.
    known: HashSet<u32>,
    /// Its lookup statements.
    kept: Vec<Kept>,
}

/// The savepoint a failed prepare rolls back to, so the transaction can
/// still list and remove what the driver prepared.
const SAVEPOINT: &str = "morm_prepare";

impl Types {
    /// Starts a transaction and prepares `text` in it through the driver,
    /// which looks up each result type it doesn't know before it returns.
    /// Returns the statement and the lookup statements [`end`] must remove
    /// from the server session. A failure has ended the transaction.
    pub(crate) async fn begin(
        &mut self,
        client: &Client,
        text: &str,
        params: &[Type],
    ) -> Result<(Statement, Vec<String>), Failed> {
        let start = format!(
            "BEGIN; SAVEPOINT {SAVEPOINT}; \
             SELECT name, statement FROM pg_catalog.pg_prepared_statements"
        );
        let mut before = HashMap::new();
        for row in simple_rows(client, &start).await? {
            if let (Some(name), Some(text)) = (row.get(0), row.get(1)) {
                before.insert(name.to_owned(), text.to_owned());
            }
        }
        let mut ours = Vec::new();
        match self.prepare(client, text, params, &before, &mut ours).await {
            Ok(statement) => Ok((statement, ours)),
            Err(e) => {
                // What the driver prepared before it failed is on the
                // session too: a rollback doesn't remove a statement.
                if client
                    .simple_query(&format!("ROLLBACK TO SAVEPOINT {SAVEPOINT}"))
                    .await
                    .is_ok()
                    && let Ok(own) = self.keep_new(client, text, &before, &mut ours).await
                {
                    ours.extend(own);
                }
                let _ = end(client, &ours, false).await;
                Err(e)
            }
        }
    }

    async fn prepare(
        &mut self,
        client: &Client,
        text: &str,
        params: &[Type],
        before: &HashMap<String, String>,
        ours: &mut Vec<String>,
    ) -> Result<Statement, Failed> {
        // Another client's statement under the name of one of the driver's
        // would answer its bind wrongly.
        if let Some(k) = self
            .kept
            .iter()
            .find(|k| before.get(&k.name).is_some_and(|text| *text != k.text))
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
        let (mut put_back, mut again) = (false, false);
        let statement = loop {
            let error = match client.prepare_typed(text, params).await {
                Ok(statement) => break statement,
                Err(e) => e,
            };
            let missing = error.code() == Some(&SqlState::INVALID_SQL_STATEMENT_NAME)
                && !put_back
                && !self.kept.is_empty();
            if !missing {
                if error.code() != Some(&SqlState::DUPLICATE_PSTATEMENT) || taken == 0 {
                    return Err(Failed::Pg(error));
                }
                taken -= 1;
            }
            client
                .simple_query(&format!("ROLLBACK TO SAVEPOINT {SAVEPOINT}"))
                .await?;
            let mut sql = String::new();
            for name in self.keep_new(client, text, before, ours).await? {
                let _ = write!(sql, "DEALLOCATE {}; ", quote_ident(&name));
            }
            if missing {
                put_back = true;
                for k in &self.kept {
                    if !before.contains_key(&k.name) && !ours.contains(&k.name) {
                        let _ = write!(
                            sql,
                            "PREPARE {}({}) AS {}; ",
                            quote_ident(&k.name),
                            k.params,
                            k.text
                        );
                        ours.push(k.name.clone());
                    }
                }
            }
            client.simple_query(&sql).await?;
            again = true;
        };
        let new: Vec<u32> = statement
            .columns()
            .iter()
            .map(|c| c.type_().oid())
            .filter(|oid| Type::from_oid(*oid).is_none() && !self.known.contains(oid))
            .collect();
        if again || !new.is_empty() {
            self.keep_new(client, text, before, ours).await?;
            self.known.extend(new);
        }
        Ok(statement)
    }

    /// Keeps the lookup statements the driver has prepared in this
    /// transaction, and adds each to `ours`. Returns those with `text` of
    /// its own: a failed prepare's, or the one about to run, which is closed
    /// as it drops.
    async fn keep_new(
        &mut self,
        client: &Client,
        text: &str,
        before: &HashMap<String, String>,
        ours: &mut Vec<String>,
    ) -> Result<Vec<String>, tokio_postgres::Error> {
        let mut own = Vec::new();
        let sql = "SELECT name, statement, \
                   pg_catalog.array_to_string(parameter_types::pg_catalog.text[], ', ') \
                   FROM pg_catalog.pg_prepared_statements";
        for row in simple_rows(client, sql).await? {
            let (Some(name), Some(statement)) = (row.get(0), row.get(1)) else {
                continue;
            };
            if before.contains_key(name) || ours.iter().any(|o| o == name) {
                continue;
            }
            if statement == text {
                own.push(name.to_owned());
                continue;
            }
            self.kept.push(Kept {
                name: name.to_owned(),
                text: statement.to_owned(),
                params: row.get(2).unwrap_or("").to_owned(),
            });
            ours.push(name.to_owned());
        }
        Ok(own)
    }
}

/// Ends a transaction [`Types::begin`] started, removing the lookup
/// statements it left on the session in the same message, so the pooler
/// can't hand the session on between: with `COMMIT` when `commit`, else with
/// `ROLLBACK`.
pub(crate) async fn end(
    client: &Client,
    ours: &[String],
    commit: bool,
) -> Result<(), tokio_postgres::Error> {
    let mut sql = String::new();
    if !commit {
        sql.push_str("ROLLBACK; ");
    }
    for name in ours {
        let _ = write!(sql, "DEALLOCATE {}; ", quote_ident(name));
    }
    if commit {
        sql.push_str("COMMIT");
    }
    client.simple_query(&sql).await.map(drop)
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
    use super::*;

    // covers: R-0716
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
        ] {
            assert_eq!(raw(text), Raw::InTransaction, "{text}");
        }
        assert_eq!(raw("/* x */ call p(1)"), Raw::Alone);
        for text in [
            "BEGIN",
            "ROLLBACK",
            "LOCK TABLE r",
            "SET x = 1",
            "VACUUM t",
            "EXPLAIN SELECT 1",
            "SHOW x",
            "",
            "/* open",
            "/* a /* b */ SELECT 1",
            "-- SELECT",
            "SELECTED",
        ] {
            assert_eq!(raw(text), Raw::Utility, "{text}");
        }
    }
}
