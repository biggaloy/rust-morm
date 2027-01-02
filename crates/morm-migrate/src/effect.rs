//! Whether hand-written SQL can lose rows or values (R-0949, S32-22): a
//! migration `makemigrations --empty` wrote has no ops to ask, so its SQL is
//! read by its tokens against what is known to lose nothing. It's a list of
//! what's safe, not of what isn't: a statement, an action or a form that
//! isn't on it is taken to lose rows, since an unneeded `lossy` costs a
//! flag at rollback and a missing one costs the rows, and the run prints each
//! statement behind a `lossy` ([`losses`]).

use std::collections::BTreeSet;

use crate::error::Result;
use crate::features::{Token, tokens, tokens_at};

/// `CREATE`'s kinds that run nothing over a table's rows but what
/// [`calls`] finds, and drop nothing.
const CREATES: &[&[&str]] = &[
    &["schema"],
    &["table"],
    &["unlogged", "table"],
    &["foreign", "table"],
    &["index"],
    &["unique", "index"],
    &["view"],
    &["recursive", "view"],
    &["materialized", "view"],
    &["sequence"],
    &["unlogged", "sequence"],
    &["type"],
    &["domain"],
    &["function"],
    &["procedure"],
    &["aggregate"],
    &["operator"],
    &["cast"],
    &["collation"],
    &["extension"],
    &["trigger"],
    &["constraint", "trigger"],
    &["rule"],
    &["policy"],
    &["statistics"],
    &["publication"],
    &["text", "search"],
    &["role"],
];

/// `ALTER`'s kinds that hold no rows, whose every action is safe but for
/// `CASCADE`.
const ALTERS: &[&[&str]] = &[
    &["schema"],
    &["index"],
    &["view"],
    &["function"],
    &["procedure"],
    &["routine"],
    &["aggregate"],
    &["operator"],
    &["collation"],
    &["trigger"],
    &["rule"],
    &["policy"],
    &["statistics"],
    &["publication"],
    &["text", "search"],
    &["role"],
    &["default", "privileges"],
    &["domain"],
];

/// The kinds whose `CREATE` and `ALTER` run nothing: a function's name with
/// its arguments in one names the function, and isn't a call of it, as in
/// `ALTER FUNCTION touch() SET search_path = ''` (S32-46).
const NAMES_ONLY: &[&[&str]] = &[
    &["function"],
    &["procedure"],
    &["routine"],
    &["aggregate"],
    &["operator"],
    &["cast"],
];

/// `DROP`'s kinds that take no rows with them.
const DROPS: &[&[&str]] = &[
    &["index"],
    &["view"],
    &["trigger"],
    &["rule"],
    &["policy"],
    &["function"],
    &["procedure"],
    &["routine"],
    &["aggregate"],
    &["statistics"],
    &["publication"],
    &["cast"],
    &["operator"],
    &["collation"],
    &["text", "search"],
    &["role"],
];

/// An `ALTER TABLE` action's first words that lose nothing. One that
/// starts with a column's name comes after `ALTER [COLUMN] name`, in
/// [`COLUMN_ACTIONS`].
const TABLE_ACTIONS: &[&[&str]] = &[
    &["add"],
    &["drop", "constraint"],
    &["validate", "constraint"],
    &["alter", "constraint"],
    &["rename"],
    &["owner"],
    &["set", "schema"],
    &["set", "tablespace"],
    &["set", "logged"],
    &["set", "without", "cluster"],
    &["set", "("],
    &["reset"],
    &["cluster"],
    &["enable"],
    &["disable"],
    &["force"],
    &["no", "force"],
    &["replica", "identity"],
    &["attach", "partition"],
    &["inherit"],
    &["of"],
    &["not", "of"],
];

/// What `ALTER [COLUMN] name` may do that keeps its values. `DROP IDENTITY`
/// isn't here: its sequence's position goes, as `DROP SEQUENCE` says, and
/// the identity a later action gives the column starts again (S32-38).
const COLUMN_ACTIONS: &[&[&str]] = &[
    &["set", "default"],
    &["drop", "default"],
    &["set", "not", "null"],
    &["drop", "not", "null"],
    &["set", "statistics"],
    &["set", "storage"],
    &["set", "compression"],
    &["set", "("],
    &["reset"],
    &["add", "generated"],
    &["set", "generated"],
    &["set", "increment"],
    &["set", "minvalue"],
    &["set", "maxvalue"],
    &["set", "start"],
    &["set", "cache"],
    &["set", "no"],
    &["set", "cycle"],
    &["drop", "expression"],
];

/// Statements that change no row and call nothing.
const PLAIN: &[&str] = &[
    "comment", "grant", "revoke", "set", "reset", "lock", "analyze", "vacuum", "reindex",
    "cluster", "security",
];

/// Postgres's own volatile functions that a default or an expression calls
/// and that change no row.
const HARMLESS: &[&str] = &[
    "clock_timestamp",
    "gen_random_uuid",
    "nextval",
    "random",
    "random_normal",
    "timeofday",
    "uuidv4",
    "uuidv7",
];

/// The names of every function on `client` that could change rows when a
/// statement calls it over a table's: each that isn't Postgres's own, a
/// `STABLE` or `IMMUTABLE` one too, since either may call a volatile one
/// that writes (S32-37), and Postgres's own volatile ones but [`HARMLESS`].
pub async fn volatile(client: &tokio_postgres::Client) -> Result<BTreeSet<String>> {
    Ok(client
        .query(
            // The first OID an object made after the server's own gets.
            "SELECT DISTINCT proname::text FROM pg_catalog.pg_proc \
             WHERE (oid >= 16384 OR provolatile = 'v' AND NOT (proname::text = ANY ($1))) \
             AND prorettype <> 'pg_catalog.trigger'::pg_catalog.regtype",
            &[&HARMLESS],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect())
}

/// Whether `client`'s session reads a `\` in a plain string as itself, as
/// [`tokens`](crate::features::tokens) does: an earlier step may have set it
/// otherwise, and a string may then end elsewhere (S32-37).
pub async fn standard_strings(client: &tokio_postgres::Client) -> Result<bool> {
    Ok(client
        .query_one(
            "SELECT COALESCE(pg_catalog.current_setting('standard_conforming_strings', true), \
             'on') = 'on'",
            &[],
        )
        .await?
        .get(0))
}

/// Why `sql` may lose a row or a value, each statement of it that isn't
/// known to keep every one, as the run says it (S32-46); none when each is.
/// `volatile` as [`volatile()`] reads it, beside which each function `sql`
/// makes counts too.
pub fn losses(sql: &str, volatile: &BTreeSet<String>) -> Vec<String> {
    // A name in Unicode escapes, `U&"..."`, isn't read, so it could be any.
    if sql.to_ascii_lowercase().contains("u&\"") {
        return vec!["it holds a name in Unicode escapes, U&\"...\", which isn't read".to_owned()];
    }
    let (at, all): (Vec<usize>, Vec<Token>) = tokens_at(sql).into_iter().unzip();
    let mut volatile = volatile.clone();
    volatile.extend(all.split(|t| *t == Token::Semi).filter_map(made));
    let mut out = Vec::new();
    let mut from = 0;
    for t in all.split(|t| *t == Token::Semi) {
        let to = from + t.len();
        if !t.is_empty() {
            let end = at.get(to).copied().unwrap_or(sql.len());
            let statement = shown(&sql[at[from]..end]);
            if changes_strings(t) {
                out.push(format!(
                    "`{statement}` may change how Postgres reads the strings after it"
                ));
            } else if !safe(t, &volatile) {
                out.push(match called(t, &volatile) {
                    Some(f) if safe(t, &BTreeSet::new()) => format!(
                        "`{statement}` calls {f}(), and a function of that name isn't known to \
                         change no row"
                    ),
                    _ => format!("`{statement}` isn't known to keep every row and value"),
                });
            }
        }
        from = to + 1;
    }
    out
}

/// Whether a `DO` block of `sql`, or a function or procedure it calls, turns
/// triggers off in its own body, where no statement of `sql` shows it.
/// `functions` are the name and body of each the database has.
pub(crate) fn turns_triggers_off_inside(sql: &str, functions: &[(String, String)]) -> bool {
    let mut left = functions.to_vec();
    // Each body that runs and is still to read.
    let mut next = Vec::new();
    let all = tokens_at(sql);
    for statement in all.split(|(_, t)| *t == Token::Semi) {
        let t: Vec<Token> = statement.iter().map(|(_, t)| t.clone()).collect();
        let text = |i: usize| (t[i] == Token::Text).then(|| string_at(sql, statement[i].0))?;
        if is(t.first(), "do") {
            next.extend((1..t.len()).filter_map(text));
        } else if is(t.first(), "create")
            && let Some(Token::Word(name) | Token::Quoted(name)) =
                t.iter().take_while(|t| **t != Token::Open).last()
        {
            // Read only once it's called.
            let body = (1..t.len())
                .filter(|i| is(t.get(i - 1), "as"))
                .find_map(text);
            left.extend(body.map(|b| (name.clone(), b)));
        }
    }
    let mut t: Vec<Token> = all.into_iter().map(|(_, t)| t).collect();
    loop {
        left.retain(|(name, body)| {
            let called = calls_named(&t, name);
            if called {
                next.push(body.clone());
            }
            !called
        });
        let Some(body) = next.pop() else {
            return false;
        };
        t = tokens(&body);
        if t.windows(2)
            .any(|w| is(w.first(), "disable") && is(w.get(1), "trigger"))
        {
            return true;
        }
        // What it may `EXECUTE`.
        let strings = tokens_at(&body)
            .into_iter()
            .filter(|(_, t)| *t == Token::Text);
        next.extend(strings.filter_map(|(at, _)| string_at(&body, at)));
    }
}

/// Whether `t` calls a function named `name`, in any schema, and doesn't
/// only make, drop or describe it.
fn calls_named(t: &[Token], name: &str) -> bool {
    (0..t.len()).any(|i| {
        let named = matches!(&t[i], Token::Word(n) | Token::Quoted(n) if n == name);
        if !named || t.get(i + 1) != Some(&Token::Open) {
            return false;
        }
        let mut first = i;
        while first >= 2 && t[first - 1] == Token::Dot {
            first -= 2;
        }
        let before = |n: usize| first.checked_sub(n).and_then(|i| t.get(i));
        // `DROP FUNCTION IF EXISTS` too, but not a trigger's `EXECUTE FUNCTION`.
        let object = ["function", "procedure", "routine", "exists"]
            .iter()
            .any(|w| is(before(1), w));
        !object || is(before(2), "execute")
    })
}

/// What the string of `sql` at `at`, dollar-quoted or not, holds.
fn string_at(sql: &str, at: usize) -> Option<String> {
    let b = sql.as_bytes();
    if b[at] == b'$' {
        let end = crate::default_text::dollar(b, at).ok()?;
        let tag = sql[at + 1..].find('$')? + 2;
        return sql.get(at + tag..end - tag).map(str::to_owned);
    }
    let open = at + sql[at..].find('\'')?;
    let end = crate::default_text::string(b, open, open != at).ok()?;
    Some(sql.get(open + 1..end - 1)?.replace("''", "'"))
}

/// The columns whose type `sql` changes `USING` anything but a cast of the
/// column itself.
pub(crate) fn retyped(sql: &str) -> BTreeSet<String> {
    let (at, all): (Vec<usize>, Vec<Token>) = tokens_at(sql).into_iter().unzip();
    let mut out = BTreeSet::new();
    let mut name: Option<&String> = None;
    for (i, t) in all.iter().enumerate() {
        if *t == Token::Semi {
            name = None;
        }
        if !matches!(t, Token::Word(w) if w == "type") {
            if let (Some(n), true) = (name, is(Some(t), "using")) {
                let itself = matches!(all.get(i + 1), Some(Token::Word(c) | Token::Quoted(c)) if c == n)
                    && at.get(i + 2).is_some_and(|a| sql[*a..].starts_with("::"));
                if !itself {
                    out.insert(n.clone());
                }
                name = None;
            }
            continue;
        }
        // `ALTER [COLUMN] name [SET DATA] TYPE ...`.
        let mut before = &all[..i];
        if let [rest @ .., a, b] = before
            && is(Some(a), "set")
            && is(Some(b), "data")
        {
            before = rest;
        }
        if let [.., a, Token::Word(n) | Token::Quoted(n)] = before
            && (is(Some(a), "alter") || is(Some(a), "column"))
        {
            name = Some(n);
        }
    }
    out
}

/// A statement on one line, its end cut off when it's long.
fn shown(statement: &str) -> String {
    const LONG: usize = 100;
    let line = statement.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LONG {
        return line;
    }
    let start: String = line.chars().take(LONG).collect();
    format!("{} ...", start.trim_end())
}

/// Whether `t` may change how Postgres reads the strings after it: it names
/// `standard_conforming_strings`, or puts every setting back to what the
/// server, the role or the database gives (S32-37).
fn changes_strings(t: &[Token]) -> bool {
    t.iter().any(|x| {
        matches!(x, Token::Word(w) | Token::Quoted(w)
            if w.eq_ignore_ascii_case("standard_conforming_strings"))
    }) || t
        .windows(2)
        .any(|w| is(w.first(), "reset") && is(w.get(1), "all"))
}

/// The name of the function statement `t` makes, if it makes one.
fn made(t: &[Token]) -> Option<String> {
    let t = skip(t, &["create", "or", "replace"]);
    if !is(t.first(), "function") {
        return None;
    }
    let mut name = None;
    for x in &t[1..] {
        match x {
            Token::Word(n) | Token::Quoted(n) => name = Some(cut(n).to_owned()),
            Token::Dot => {}
            _ => break,
        }
    }
    name
}

/// `name` as Postgres cuts a name too long for it: its first 63 bytes, but
/// no part of a character.
fn cut(name: &str) -> &str {
    let mut end = name.len().min(63);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// Whether `t` is the word `w`, or `(` for `"("`.
fn is(t: Option<&Token>, w: &str) -> bool {
    match t {
        Some(Token::Word(x)) => x == w,
        Some(Token::Open) => w == "(",
        _ => false,
    }
}

fn starts(t: &[Token], words: &[&str]) -> bool {
    words.iter().enumerate().all(|(i, w)| is(t.get(i), w))
}

fn any(t: &[Token], list: &[&[&str]]) -> bool {
    list.iter().any(|words| starts(t, words))
}

/// `t` without the words it starts with, each once at most, in this order.
fn skip<'a>(mut t: &'a [Token], words: &[&str]) -> &'a [Token] {
    for w in words {
        if is(t.first(), w) {
            t = &t[1..];
        }
    }
    t
}

/// `t` past a name, qualified or not.
fn past_name(t: &[Token]) -> Option<&[Token]> {
    let mut t = t;
    loop {
        match t {
            [Token::Word(_) | Token::Quoted(_), Token::Dot, rest @ ..] => t = rest,
            [Token::Word(_) | Token::Quoted(_), rest @ ..] => return Some(rest),
            _ => return None,
        }
    }
}

/// The parts of `t` between commas outside every parenthesis.
fn parts(t: &[Token]) -> Vec<&[Token]> {
    let mut depth = 0i32;
    let mut start = 0;
    let mut out = Vec::new();
    for (i, x) in t.iter().enumerate() {
        match x {
            Token::Open | Token::OpenBracket => depth += 1,
            Token::Close | Token::CloseBracket => depth -= 1,
            Token::Comma if depth == 0 => {
                out.push(&t[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&t[start..]);
    out
}

/// Whether `t` drops what depends on its object: `CASCADE` that isn't a
/// foreign key's action.
fn cascades(t: &[Token]) -> bool {
    t.iter().enumerate().any(|(i, x)| {
        is(Some(x), "cascade")
            && !(i >= 2
                && is(t.get(i - 2), "on")
                && (is(t.get(i - 1), "delete") || is(t.get(i - 1), "update")))
    })
}

/// The first function `t` calls that can change rows.
fn called<'a>(t: &'a [Token], volatile: &BTreeSet<String>) -> Option<&'a str> {
    t.windows(2).find_map(|w| match (&w[0], &w[1]) {
        (Token::Word(n) | Token::Quoted(n), Token::Open) => {
            Some(cut(n)).filter(|n| volatile.contains(*n))
        }
        _ => None,
    })
}

/// Whether `t` calls a function that can change rows.
fn calls(t: &[Token], volatile: &BTreeSet<String>) -> bool {
    called(t, volatile).is_some()
}

fn safe(t: &[Token], volatile: &BTreeSet<String>) -> bool {
    let Some(Token::Word(first)) = t.first() else {
        return false;
    };
    if PLAIN.contains(&first.as_str()) {
        return true;
    }
    let rest = &t[1..];
    match first.as_str() {
        "create" => {
            let rest = skip(rest, &["or", "replace"]);
            if !any(rest, CREATES) {
                return false;
            }
            // A body or a definition that runs later, not now.
            let later = ["view", "trigger", "rule", "policy"];
            if later.iter().any(|w| is(rest.first(), w))
                || is(rest.get(1), "trigger")
                || any(rest, NAMES_ONLY)
            {
                return true;
            }
            // `CREATE TABLE ... AS` and `CREATE MATERIALIZED VIEW ... AS`
            // run a query: a view's may only read.
            let table = any(
                rest,
                &[&["table"], &["unlogged", "table"], &["foreign", "table"]],
            );
            let mut depth = 0i32;
            let runs = table
                && rest.iter().any(|x| {
                    match x {
                        Token::Open => depth += 1,
                        Token::Close => depth -= 1,
                        _ => {}
                    }
                    depth == 0 && (is(Some(x), "as") || is(Some(x), "execute"))
                });
            !runs && !calls(rest, volatile)
        }
        "alter" => {
            if cascades(rest) {
                return false;
            }
            if any(rest, &[&["table"], &["foreign", "table"]]) {
                return alter_table(rest, volatile);
            }
            if is(rest.first(), "sequence") {
                return !rest.iter().any(|x| is(Some(x), "restart"));
            }
            if is(rest.first(), "type") {
                return past_name(&rest[1..]).is_some_and(|a| {
                    parts(a).iter().all(|a| {
                        any(
                            a,
                            &[
                                &["add"],
                                &["rename"],
                                &["owner"],
                                &["set", "schema"],
                                &["set", "("],
                            ],
                        )
                    })
                });
            }
            if is(rest.first(), "extension") {
                return past_name(&rest[1..]).is_some_and(|a| starts(a, &["set", "schema"]));
            }
            if starts(rest, &["materialized", "view"]) {
                return true;
            }
            any(rest, ALTERS) && (any(rest, NAMES_ONLY) || !calls(rest, volatile))
        }
        "drop" => any(rest, DROPS) && !cascades(rest),
        _ => false,
    }
}

/// Whether every action of an `ALTER TABLE`, `t` from its `TABLE` on, keeps
/// the table's rows and values.
fn alter_table(t: &[Token], volatile: &BTreeSet<String>) -> bool {
    let t = skip(t, &["foreign", "table", "if", "exists", "only"]);
    let Some(mut t) = past_name(t) else {
        return false;
    };
    // `ALTER TABLE t * ...`.
    if t.first() == Some(&Token::Other) {
        t = &t[1..];
    }
    parts(t).iter().all(|a| {
        if calls(a, volatile) {
            return false;
        }
        if any(a, TABLE_ACTIONS) {
            return true;
        }
        if !is(a.first(), "alter") {
            return false;
        }
        past_name(skip(&a[1..], &["column"]))
            .is_some_and(|c| any(c, COLUMN_ACTIONS) && !c.iter().any(|x| is(Some(x), "restart")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // S32-42: a type change `USING` more than a cast gives the column values
    // of its own.
    // covers: R-0593
    #[test]
    fn a_type_change_using_more_than_a_cast_is_told() {
        for (sql, want) in [
            ("ALTER TABLE t ALTER a TYPE int USING -1", &["a"][..]),
            (
                "ALTER TABLE t ALTER COLUMN \"A b\" SET DATA TYPE int USING 1, ALTER c TYPE int \
                 USING c::int",
                &["A b"],
            ),
            ("ALTER TABLE t ALTER a TYPE int USING a::int", &[]),
            (
                "ALTER TABLE t ALTER a TYPE int; CREATE INDEX i ON t USING btree (a)",
                &[],
            ),
            ("ALTER TABLE t ALTER a TYPE int USING a * 0", &["a"]),
            ("ALTER TABLE t ADD type int; DELETE FROM t USING u", &[]),
        ] {
            let got: Vec<String> = retyped(sql).into_iter().collect();
            assert_eq!(got, want, "{sql}");
        }
    }

    // S32-65: triggers turned off where only a body shows it, its strings'
    // and a called function's among them, and not in a comment or a
    // statement of its own, nor in a string or a function nothing runs
    // (S32-69).
    // covers: R-0593
    #[test]
    fn triggers_turned_off_inside_a_body_are_told() {
        let functions = [
            ("quiet", "BEGIN ALTER TABLE t\n DISABLE  TRIGGER USER; END"),
            ("Via", "BEGIN PERFORM quiet(); END"),
            ("other", "BEGIN -- disable trigger\n NULL; END"),
        ]
        .map(|(n, b)| (n.to_owned(), b.to_owned()));
        for (sql, want) in [
            ("ALTER TABLE t DISABLE TRIGGER USER", false),
            ("DO $$ BEGIN ALTER TABLE t DISABLE TRIGGER g; END $$", true),
            (
                "DO $a$ BEGIN EXECUTE 'ALTER TABLE t disable trigger ALL'; END $a$",
                true,
            ),
            (
                "DO 'BEGIN EXECUTE ''ALTER TABLE t DISABLE TRIGGER g''; END'",
                true,
            ),
            ("DO $$ BEGIN /* DISABLE TRIGGER */ NULL; END $$", false),
            ("SELECT 1; -- DO $$ DISABLE TRIGGER $$", false),
            ("SELECT quiet()", true),
            ("DO $$ BEGIN PERFORM \"Via\"(); END $$", true),
            ("SELECT other()", false),
            ("SELECT public.quiet()", true),
            (
                "CREATE TRIGGER g BEFORE INSERT ON t EXECUTE FUNCTION quiet()",
                true,
            ),
            ("UPDATE t SET quiet = (1)", false),
            ("COMMENT ON TABLE t IS 'disable trigger g first'", false),
            (
                "DROP FUNCTION IF EXISTS bulk(); CREATE OR REPLACE FUNCTION public.bulk() \
                 RETURNS void LANGUAGE plpgsql AS 'BEGIN ALTER TABLE t DISABLE TRIGGER g; END'; \
                 COMMENT ON FUNCTION public.bulk() IS 'x'",
                false,
            ),
            (
                "CREATE PROCEDURE bulk() LANGUAGE plpgsql AS \
                 $$ BEGIN ALTER TABLE t DISABLE TRIGGER g; END $$; CALL bulk()",
                true,
            ),
            ("UPDATE t SET a = 'x'", false),
        ] {
            assert_eq!(turns_triggers_off_inside(sql, &functions), want, "{sql}");
        }
    }

    // S32-22: only what's known to keep every row and value is safe.
    // covers: R-0949
    #[test]
    fn only_what_is_known_to_keep_rows_is_safe() {
        let volatile = BTreeSet::from(["wipe".to_owned()]);
        for sql in [
            "",
            "-- nothing\n;",
            "COMMENT ON TABLE t IS 'DROP TABLE t'",
            "ALTER TYPE mood ADD VALUE IF NOT EXISTS 'happy' BEFORE 'ok'",
            "ALTER TYPE mood RENAME VALUE 'a' TO 'b'",
            "CREATE TABLE t (a int, b int GENERATED ALWAYS AS (a + 1) STORED, \
             FOREIGN KEY (a) REFERENCES u ON DELETE CASCADE ON UPDATE CASCADE)",
            "CREATE OR REPLACE FUNCTION f() RETURNS int LANGUAGE sql AS 'SELECT wipe()'",
            "CREATE OR REPLACE VIEW v AS SELECT wipe()",
            "CREATE TRIGGER t BEFORE UPDATE ON t EXECUTE FUNCTION wipe()",
            "CREATE UNIQUE INDEX CONCURRENTLY i ON t (lower(a))",
            "ALTER TABLE ONLY public.\"T\" ADD COLUMN a numeric(4, 2) DEFAULT 0, \
             ADD CONSTRAINT c CHECK (a > 0) NOT VALID, ALTER COLUMN \"type\" SET NOT NULL, \
             DROP CONSTRAINT d, ALTER b DROP DEFAULT",
            "ALTER TABLE t RENAME COLUMN type TO \"drop\"",
            "ALTER TABLE t ADD CONSTRAINT k FOREIGN KEY (a) REFERENCES u ON DELETE CASCADE",
            "ALTER SEQUENCE s OWNED BY t.a",
            "DROP INDEX i; DROP TRIGGER g ON t; DROP FUNCTION f(int)",
            "SET lock_timeout = '2s'; GRANT SELECT ON t TO r",
            "ALTER EXTENSION x SET SCHEMA y",
            "COMMENT ON TABLE t IS 'a'\n'b'; -- x\rCOMMENT ON TABLE t IS 'it''s'",
            "CREATE FUNCTION g() RETURNS int LANGUAGE sql AS 'SELECT 1'; RESET lock_timeout",
            // S32-46: a function named, not called.
            "ALTER FUNCTION public.wipe() SET search_path = ''; ALTER FUNCTION wipe() OWNER TO r",
            "CREATE FUNCTION g() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END'; \
             ALTER FUNCTION g() SECURITY DEFINER",
            "ALTER ROUTINE wipe(int) RENAME TO wiped",
            "CREATE CAST (a AS b) WITH FUNCTION wipe(a)",
        ] {
            assert!(losses(sql, &volatile).is_empty(), "{sql}");
        }
        for sql in [
            "DELETE FROM t",
            "(SELECT wipe())",
            "\"x\"",
            "WITH d AS (DELETE FROM t RETURNING *) SELECT 1",
            "DO $$ BEGIN END $$",
            "CALL p()",
            "TRUNCATE t",
            "COMMENT ON TABLE t IS 'x'; (SELECT 1)",
            "ALTER TABLE t ALTER COLUMN a TYPE text USING 'x'",
            "ALTER TABLE t ALTER a SET DATA TYPE varchar(3)",
            "ALTER TABLE t ADD COLUMN b int, DROP COLUMN a",
            "ALTER TABLE t DROP a",
            "ALTER TABLE t DROP IF EXISTS a",
            "ALTER TABLE t DROP CONSTRAINT c CASCADE",
            "ALTER TABLE t DETACH PARTITION p",
            "ALTER TABLE t ALTER COLUMN a RESTART",
            "ALTER TABLE t ALTER COLUMN a SET EXPRESSION AS (b)",
            "ALTER TABLE t SET UNLOGGED",
            "ALTER TABLE t SOMETHING NEW",
            "ALTER TABLE t ADD COLUMN a int DEFAULT wipe()",
            "ALTER TABLE t ADD CHECK (public.\"wipe\"() > 0)",
            "CREATE INDEX i ON t ((wipe()))",
            "CREATE TABLE u AS SELECT * FROM t",
            "CREATE TABLE u (a) AS SELECT * FROM t",
            "CREATE TABLE u AS EXECUTE q",
            "CREATE MATERIALIZED VIEW m AS SELECT wipe()",
            "CREATE EVENT TRIGGER e ON ddl_command_end EXECUTE FUNCTION f()",
            "DROP TABLE t",
            "DROP SCHEMA s",
            "DROP TYPE mood",
            "DROP DOMAIN d",
            "DROP EXTENSION e",
            "DROP SEQUENCE s",
            "DROP MATERIALIZED VIEW m",
            "DROP OWNED BY r",
            "DROP FUNCTION f() CASCADE",
            "ALTER SEQUENCE s RESTART WITH 1",
            "ALTER TYPE c DROP ATTRIBUTE a",
            "ALTER TYPE c ALTER ATTRIBUTE a TYPE int",
            "ALTER EXTENSION x UPDATE",
            "REFRESH MATERIALIZED VIEW m",
            "NEWWORD x",
            "CREATE INDEX i ON t ((U&\"\\0077ipe\"()))",
            // S32-37: what hid a statement from the tokens, or a call.
            "COMMENT ON TABLE t IS 'x'; -- it's\rDROP TABLE t; COMMENT ON TABLE t IS 'y'",
            "COMMENT ON TABLE t IS E'a'\n'\\''; DROP TABLE t; COMMENT ON TABLE t IS 'y'",
            "COMMENT ON TABLE t IS E'a' -- it's\n  '\\''; DROP TABLE t; --'",
            "COMMENT ON TABLE t IS $é$ it's $é$; DROP TABLE t; COMMENT ON TABLE t IS 'y'",
            "SET standard_conforming_strings = off; COMMENT ON TABLE t IS '\\'; DROP TABLE t; --'",
            "SET LOCAL \"Standard_Conforming_Strings\" TO off",
            "RESET standard_conforming_strings",
            "RESET ALL",
            "ALTER TABLE t ADD COLUMN b int DEFAULT wipe\u{b}()",
            "CREATE FUNCTION app.g() RETURNS int LANGUAGE sql AS 'SELECT 1'; \
             CREATE INDEX i ON t ((g()))",
            // S32-38: the sequence starts again.
            "ALTER TABLE t ALTER a DROP IDENTITY",
            "ALTER TABLE t ALTER COLUMN a DROP IDENTITY IF EXISTS, ALTER a ADD GENERATED \
             ALWAYS AS IDENTITY",
        ] {
            assert!(!losses(sql, &volatile).is_empty(), "{sql}");
        }
        // S32-46: the run names each statement behind it, and why.
        let sql = "COMMENT ON TABLE t IS 'x;y'; -- a note\nDELETE\n  FROM t; ALTER FUNCTION wipe() \
                   STABLE; ALTER TABLE t ADD b int DEFAULT \"wipe\"(); \
                   SET standard_conforming_strings = off";
        assert_eq!(
            losses(sql, &volatile),
            [
                "`DELETE FROM t` isn't known to keep every row and value",
                "`ALTER TABLE t ADD b int DEFAULT \"wipe\"()` calls wipe(), and a function of that \
                 name isn't known to change no row",
                "`SET standard_conforming_strings = off` may change how Postgres reads the strings \
                 after it",
            ]
        );
        let long = format!("DELETE FROM t WHERE a = E'{}';", "é".repeat(200));
        assert!(
            losses(&long, &volatile)[0].starts_with(&format!(
                "`DELETE FROM t WHERE a = E'{} ...` isn't",
                "é".repeat(74)
            )),
            "{:?}",
            losses(&long, &volatile)
        );
        // A name Postgres cuts to 63 bytes is the one the catalog holds.
        let long = "w".repeat(70);
        let volatile = BTreeSet::from(["w".repeat(63)]);
        assert!(!losses(&format!("CREATE INDEX i ON t (({long}()))"), &volatile).is_empty());
    }
}
