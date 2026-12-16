//! Reading a `search_path` as Postgres reads one: the loader refuses a value
//! Postgres's list syntax refuses (R-0109), and step 41's startup check
//! compares the session's list with the configured one, as the server
//! returns it, through the same reading (R-1234).
//!
//! This is Postgres's `SplitIdentifierString`, which `search_path` goes
//! through: names separated by commas, the spaces around each ignored; an
//! unquoted name runs to the next comma or space and is folded to lower case;
//! a double-quoted name is kept as written, with `""` for a quote; no name may
//! be empty unless quoted, and no quote may be left open.
//!
//! Names are kept whole, never cut to 63 bytes. Postgres cuts an identifier at
//! 63 bytes of the database's encoding, which this can't know: in `LATIN1` or
//! `EUC_JP` a name longer than 63 bytes of UTF-8 can be kept whole. Cutting at
//! 63 bytes of UTF-8 could make two different names read as one, so step 41's
//! comparison could pass a session on another schema; read whole, a cut never
//! does.
//!
//! Only ASCII letters are folded. That is what Postgres does in a database
//! whose encoding takes several bytes for a character, `UTF8` among them. In
//! a database with a one-byte encoding, such as `LATIN9`, Postgres also folds
//! an unquoted non-ASCII letter as the database's locale says, which this
//! can't know; [`Schema::quoted`] says which names that could touch. This
//! reading alone doesn't make two names Postgres keeps apart read as two:
//! step 41's startup check has the server fold those letters, and refuses a
//! session `search_path` that a trip through UTF-8 changes, as in `EUC_JP`,
//! where some characters have two byte sequences (R-1234).

use std::fmt;

/// One schema name of a `search_path`, as Postgres reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    /// The name: unquoted, with its ASCII letters folded to lower case;
    /// quoted, as written, with `""` read as one quote; never cut.
    pub name: String,
    /// Whether it was written in double quotes.
    pub quoted: bool,
}

/// Why Postgres's list syntax refuses a `search_path`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListError {
    /// A name is empty, as in `app,,public`, `app,` or `,app`.
    EmptyName,
    /// A double quote opens a name and nothing closes it.
    UnclosedQuote,
    /// Something other than a comma follows a name, as in `a b` or `"a"b`.
    NoComma,
}

impl fmt::Display for ListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ListError::EmptyName => {
                "Postgres can't read it as a list: a schema name is empty, as between two \
                 commas or after the last one"
            }
            ListError::UnclosedQuote => {
                "Postgres can't read it as a list: a double quote opens a schema name and \
                 nothing closes it"
            }
            ListError::NoComma => {
                "Postgres can't read it as a list: a schema name is followed by something \
                 other than a comma; a name holding a space or a quote is written in double \
                 quotes, with \"\" for a quote"
            }
        })
    }
}

impl std::error::Error for ListError {}

/// The spaces Postgres's list syntax skips: `scanner_isspace`'s, which
/// depend on no locale.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
}

/// Reads `text` as Postgres reads a `search_path`, or says why Postgres would
/// refuse it. An empty value, or one of spaces alone, is an empty list, as
/// Postgres reads it.
pub fn parse(text: &str) -> Result<Vec<Schema>, ListError> {
    let mut rest = text.trim_start_matches(is_space);
    let mut list = Vec::new();
    if rest.is_empty() {
        return Ok(list);
    }
    loop {
        let schema = if let Some(after) = rest.strip_prefix('"') {
            let mut name = String::new();
            let mut tail = after;
            loop {
                let end = tail.find('"').ok_or(ListError::UnclosedQuote)?;
                name.push_str(&tail[..end]);
                tail = &tail[end + 1..];
                match tail.strip_prefix('"') {
                    Some(more) => {
                        name.push('"');
                        tail = more;
                    }
                    None => break,
                }
            }
            rest = tail;
            Schema { name, quoted: true }
        } else {
            let end = rest
                .find(|c: char| c == ',' || is_space(c))
                .unwrap_or(rest.len());
            if end == 0 {
                return Err(ListError::EmptyName);
            }
            let name = rest[..end].to_ascii_lowercase();
            rest = &rest[end..];
            Schema {
                name,
                quoted: false,
            }
        };
        list.push(schema);
        rest = rest.trim_start_matches(is_space);
        if let Some(after) = rest.strip_prefix(',') {
            rest = after.trim_start_matches(is_space);
        } else if rest.is_empty() {
            return Ok(list);
        } else {
            return Err(ListError::NoComma);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<(String, bool)> {
        parse(text)
            .unwrap()
            .into_iter()
            .map(|s| (s.name, s.quoted))
            .collect()
    }

    fn plain(list: &[&str]) -> Vec<(String, bool)> {
        list.iter().map(|n| ((*n).to_owned(), false)).collect()
    }

    // covers: R-0109
    #[test]
    fn a_list_reads_as_postgres_reads_it() {
        assert_eq!(names("public"), plain(&["public"]));
        assert_eq!(names("app, public"), plain(&["app", "public"]));
        assert_eq!(names("  APP ,\tPublic  "), plain(&["app", "public"]));
        assert_eq!(
            names("\"$user\", public"),
            vec![("$user".into(), true), ("public".into(), false)]
        );
        assert_eq!(names("$user"), plain(&["$user"]));
        assert_eq!(names("\"App\""), vec![("App".into(), true)]);
        assert_eq!(names("\"a\"\"b\""), vec![("a\"b".into(), true)]);
        assert_eq!(names("\"a, b\""), vec![("a, b".into(), true)]);
        assert_eq!(names("\"\""), vec![(String::new(), true)]);
        // A quote inside an unquoted name, and any character but a comma or
        // a space, is part of it, as in Postgres.
        assert_eq!(names("a\"b"), plain(&["a\"b"]));
        assert_eq!(names("my-schema"), plain(&["my-schema"]));
        // Only ASCII letters fold.
        assert_eq!(names("CittÀ"), plain(&["cittÀ"]));
        assert_eq!(names(""), plain(&[]));
        assert_eq!(names("   "), plain(&[]));
        // Never cut: two names sharing their first 63 bytes stay two names,
        // as Postgres keeps them in a database whose encoding holds them in
        // fewer bytes (S10-19).
        let long = "a".repeat(62) + "àb";
        assert_eq!(names(&long), plain(&[&long]));
        assert_eq!(names(&"x".repeat(70)), plain(&[&"x".repeat(70)]));
        let (x, y) = ("à".repeat(40) + "x", "à".repeat(40) + "y");
        assert_eq!(x.as_bytes()[..63], y.as_bytes()[..63]);
        assert_ne!(parse(&x), parse(&y));
    }

    // covers: R-0109
    #[test]
    fn what_postgres_refuses_is_refused() {
        for (text, e) in [
            ("app,,public", ListError::EmptyName),
            ("app,", ListError::EmptyName),
            (",app", ListError::EmptyName),
            ("app, ", ListError::EmptyName),
            ("\"unterminated", ListError::UnclosedQuote),
            ("\"a\"\"", ListError::UnclosedQuote),
            ("a b", ListError::NoComma),
            ("\"a\"b", ListError::NoComma),
            ("app public", ListError::NoComma),
        ] {
            assert_eq!(parse(text), Err(e), "{text:?}");
        }
    }
}
