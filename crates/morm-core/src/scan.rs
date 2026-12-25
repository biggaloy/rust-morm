//! The SQL text scanner. It renumbers each `$n` in a fragment so fragments can
//! be joined, and writes each parameter's cast as `($n::cast)` (DH2), skipping
//! string literals, quoted names, comments and dollar-quoted bodies.
//!
//! It follows Postgres's `scan.l` for everything that can hide a `$n`
//! (R-1221): standard strings with `''`, escape strings `E'..'` with
//! backslashes, `B'..'`, `X'..'`, `N'..'` and `U&'..'`; quoted identifiers with
//! `""`, and `U&".."`; `--` comments and nested `/* */` comments; dollar quotes
//! `$$..$$` and `$tag$..$tag$`; identifiers that hold `$`, such as `a$1`; and
//! operators, split as Postgres splits them, so a `--` or `/*` inside a run of
//! operator characters starts a comment there. A string literal followed by
//! whitespace holding a newline (`--` comments included) and another `'` goes
//! on in the mode it started in, as `scan.l`'s `quotecontinue` reads it, so a
//! part after `E'..'` is read with backslashes too. Strings are read as
//! `standard_conforming_strings = on` reads them, which every session morm
//! opens sends at startup (and checks at start where a pooler drops it), so a
//! backslash in `'..'` is an ordinary character.

use std::fmt;

/// Why a fragment couldn't be scanned.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScanError {
    /// `$n` names a parameter the fragment wasn't given.
    UnknownParameter {
        /// The `n` written.
        number: u32,
        /// How many parameters the fragment has.
        given: usize,
    },
    /// A literal, quoted name, comment or dollar-quoted body isn't closed.
    Unterminated,
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::UnknownParameter { number, given } => write!(
                f,
                "${number} names a parameter the fragment doesn't have ({given} given)"
            ),
            ScanError::Unterminated => {
                f.write_str("a literal, quoted name, comment or dollar-quoted body isn't closed")
            }
        }
    }
}

impl std::error::Error for ScanError {}

/// Appends `fragment` to `out`, its `$1` renumbered `$first`, `$2`
/// `$first + 1` and so on, each written `($n::cast)` with `casts[n - 1]`.
/// Returns the number the next fragment's first parameter takes.
///
/// A `$n` inside a string, a quoted name, a comment or a dollar-quoted body,
/// or inside an identifier such as `a$1`, is text and stays as written. An
/// unterminated literal, quoted name, block comment or dollar quote is
/// [`ScanError::Unterminated`], and a `$n` past `casts` (or `$0`)
/// [`ScanError::UnknownParameter`]; on an error, `out` is left as it was.
/// An empty cast writes the parameter as `$n`, uncast.
///
/// So `price < $1 AND tag = '$1' AND x = ANY($2) -- $1`, with the casts
/// `numeric` and `text[]` and `first` 3, appends
/// `price < ($3::numeric) AND tag = '$1' AND x = ANY(($4::text[])) -- $1`.
pub fn scan_fragment(
    fragment: &str,
    first: u32,
    casts: &[&str],
    out: &mut String,
) -> Result<u32, ScanError> {
    let start = out.len();
    let result = scan_into(fragment, first, casts, out);
    if result.is_err() {
        out.truncate(start);
    }
    result
}

fn scan_into(
    fragment: &str,
    first: u32,
    casts: &[&str],
    out: &mut String,
) -> Result<u32, ScanError> {
    let given = casts.len();
    let next = first.saturating_add(u32::try_from(given).unwrap_or(u32::MAX));
    out.reserve(fragment.len() + given * 12);
    let mut copied = 0;
    let mut at = 0;
    let b = fragment.as_bytes();
    while at < b.len() {
        let token = next_token(b, at)?;
        if let Token::Param(number) = token.kind {
            let n = number as usize;
            if n == 0 || n > given {
                return Err(ScanError::UnknownParameter { number, given });
            }
            out.push_str(&fragment[copied..at]);
            let slot = first + number - 1;
            let cast = casts[n - 1];
            if cast.is_empty() {
                out.push('$');
                push_u32(out, slot);
            } else {
                out.push_str("($");
                push_u32(out, slot);
                out.push_str("::");
                out.push_str(cast);
                out.push(')');
            }
            copied = token.end;
        }
        at = token.end;
    }
    out.push_str(&fragment[copied..]);
    Ok(next)
}

fn push_u32(out: &mut String, n: u32) {
    use fmt::Write;
    let _ = write!(out, "{n}");
}

/// What a token is, as far as the scanner cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    /// `$n`, with its number.
    Param(u32),
    /// An operator, `scan.l`'s `operator` or `self` after its splitting.
    Operator,
    /// Anything else: a literal, a name, a comment, a number, whitespace.
    Other,
}

struct Next {
    kind: Token,
    end: usize,
}

fn ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

fn ident_cont(c: u8) -> bool {
    ident_start(c) || c.is_ascii_digit() || c == b'$'
}

/// `scan.l`'s `op_chars`.
fn op_char(c: u8) -> bool {
    matches!(
        c,
        b'~' | b'!'
            | b'@'
            | b'#'
            | b'^'
            | b'&'
            | b'|'
            | b'`'
            | b'?'
            | b'+'
            | b'-'
            | b'*'
            | b'/'
            | b'%'
            | b'<'
            | b'>'
            | b'='
    )
}

/// The token starting at `at`.
fn next_token(b: &[u8], at: usize) -> Result<Next, ScanError> {
    let c = b[at];
    let peek = |i: usize| b.get(at + i).copied();
    let other = |end: usize| {
        Ok(Next {
            kind: Token::Other,
            end,
        })
    };
    // Comments first: they win over any operator they start inside.
    if c == b'-' && peek(1) == Some(b'-') {
        let end = b[at..]
            .iter()
            .position(|&c| c == b'\n' || c == b'\r')
            .map_or(b.len(), |p| at + p);
        return other(end);
    }
    if c == b'/' && peek(1) == Some(b'*') {
        return other(block_comment(b, at)?);
    }
    match c {
        b'\'' => other(quoted(b, at + 1, b'\'', false)?),
        b'"' => other(quoted(b, at + 1, b'"', false)?),
        b'$' => dollar(b, at),
        b'e' | b'E' if peek(1) == Some(b'\'') => other(quoted(b, at + 2, b'\'', true)?),
        b'b' | b'B' | b'x' | b'X' | b'n' | b'N' if peek(1) == Some(b'\'') => {
            other(quoted(b, at + 2, b'\'', false)?)
        }
        b'u' | b'U' if peek(1) == Some(b'&') && peek(2) == Some(b'\'') => {
            other(quoted(b, at + 3, b'\'', false)?)
        }
        b'u' | b'U' if peek(1) == Some(b'&') && peek(2) == Some(b'"') => {
            other(quoted(b, at + 3, b'"', false)?)
        }
        c if ident_start(c) => {
            let mut end = at + 1;
            while end < b.len() && ident_cont(b[end]) {
                end += 1;
            }
            other(end)
        }
        c if c.is_ascii_digit() || (c == b'.' && peek(1).is_some_and(|d| d.is_ascii_digit())) => {
            // A number, and any letters, digits or `.` stuck to it, which
            // Postgres reads as part of it or refuses as junk: no `$` hides in
            // it, and a `$` after it starts a token of its own.
            let mut end = at + 1;
            while end < b.len()
                && (b[end].is_ascii_alphanumeric() || b[end] == b'.' || b[end] == b'_')
            {
                end += 1;
            }
            other(end)
        }
        c if op_char(c) => Ok(Next {
            kind: Token::Operator,
            end: at + operator_len(&b[at..]),
        }),
        _ => {
            // One byte of anything else: whitespace, `self` characters such as
            // `(` or `,`, or a byte of a character that isn't ASCII.
            other(at + 1)
        }
    }
}

/// The length of the operator at the start of `b`, which starts with an
/// operator character, as `scan.l` splits it: the run of operator characters,
/// cut where a `--` or `/*` starts a comment, then, when it's longer than one
/// character and ends in `+` or `-`, with those trailing characters taken off
/// unless it holds one of `~ ! @ # ^ & | \` ? %`, so `=-` is `=` then `-`, and
/// `@-` stays whole.
fn operator_len(b: &[u8]) -> usize {
    let mut n = b.iter().take_while(|&&c| op_char(c)).count();
    for i in 0..n.saturating_sub(1) {
        if (b[i] == b'-' && b[i + 1] == b'-') || (b[i] == b'/' && b[i + 1] == b'*') {
            n = i;
            break;
        }
    }
    // A run cut to nothing starts with a comment, which the caller reads
    // first; this keeps the length at least one regardless.
    let n = n.max(1);
    let mut n = n;
    if n > 1 && matches!(b[n - 1], b'+' | b'-') {
        let special = b[..n].iter().any(|c| {
            matches!(
                c,
                b'~' | b'!' | b'@' | b'#' | b'^' | b'&' | b'|' | b'`' | b'?' | b'%'
            )
        });
        if !special {
            while n > 1 && matches!(b[n - 1], b'+' | b'-') {
                n -= 1;
            }
        }
    }
    n
}

/// The end of a `/* */` comment starting at `at`, nested ones included.
fn block_comment(b: &[u8], at: usize) -> Result<usize, ScanError> {
    let mut depth = 0_usize;
    let mut i = at;
    while i + 1 < b.len() {
        if b[i] == b'/' && b[i + 1] == b'*' {
            depth += 1;
            i += 2;
        } else if b[i] == b'*' && b[i + 1] == b'/' {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return Ok(i);
            }
        } else {
            i += 1;
        }
    }
    Err(ScanError::Unterminated)
}

/// The end of a quoted run starting at `from`, just after its opening `q`: a
/// doubled `q` is one `q`, and with `backslash`, as in `E'..'`, a backslash
/// escapes the next byte.
fn quoted(b: &[u8], from: usize, q: u8, backslash: bool) -> Result<usize, ScanError> {
    let mut i = from;
    while i < b.len() {
        let c = b[i];
        if backslash && c == b'\\' {
            i += 2;
            continue;
        }
        if c == q {
            if b.get(i + 1) == Some(&q) {
                i += 2;
                continue;
            }
            if q == b'\'' {
                if let Some(next) = continued(b, i + 1) {
                    // `scan.l`'s quotecontinue: the literal goes on, in the
                    // mode it started in.
                    i = next;
                    continue;
                }
            }
            return Ok(i + 1);
        }
        i += 1;
    }
    Err(ScanError::Unterminated)
}

/// Where a string literal closed just before `from` goes on, if it does:
/// `scan.l`'s `quotecontinue`, whitespace holding at least one newline, `--`
/// comments included, then a `'`. Returns the index just after that `'`.
/// `'a' 'b'` on one line doesn't continue; Postgres refuses it.
fn continued(b: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    let mut newline = false;
    loop {
        match *b.get(i)? {
            b'\n' | b'\r' => {
                newline = true;
                i += 1;
            }
            b' ' | b'\t' | 0x0b | 0x0c => i += 1,
            b'-' if b.get(i + 1) == Some(&b'-') => {
                while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                    i += 1;
                }
            }
            b'\'' if newline => return Some(i + 1),
            _ => return None,
        }
    }
}

/// A token starting with `$`: a parameter `$n`, a dollar-quoted body
/// `$tag$..$tag$` or `$$..$$`, or a lone `$`.
fn dollar(b: &[u8], at: usize) -> Result<Next, ScanError> {
    let after = at + 1;
    if b.get(after).is_some_and(u8::is_ascii_digit) {
        let mut end = after;
        while end < b.len() && b[end].is_ascii_digit() {
            end += 1;
        }
        if b.get(end).copied().is_some_and(ident_start) {
            // `scan.l`'s param_junk, `$1a`: Postgres refuses it, so it's left
            // as written for Postgres to report.
            let mut junk = end;
            while junk < b.len() && ident_cont(b[junk]) {
                junk += 1;
            }
            return Ok(Next {
                kind: Token::Other,
                end: junk,
            });
        }
        let digits = std::str::from_utf8(&b[after..end]).expect("ASCII digits");
        let number = digits.parse::<u32>().unwrap_or(u32::MAX);
        return Ok(Next {
            kind: Token::Param(number),
            end,
        });
    }
    // A dollar quote's tag: `scan.l`'s dolq_start then dolq_cont, which
    // holds no `$`.
    let mut tag_end = after;
    if b.get(after).copied().is_some_and(ident_start) {
        tag_end += 1;
        while tag_end < b.len() && (ident_start(b[tag_end]) || b[tag_end].is_ascii_digit()) {
            tag_end += 1;
        }
    }
    if b.get(tag_end) != Some(&b'$') {
        // A lone `$`, or `$abc` with no closing `$`: no dollar quote.
        return Ok(Next {
            kind: Token::Other,
            end: after,
        });
    }
    let delim = &b[at..=tag_end];
    let body = tag_end + 1;
    let close = b[body..]
        .windows(delim.len())
        .position(|w| w == delim)
        .ok_or(ScanError::Unterminated)?;
    Ok(Next {
        kind: Token::Other,
        end: body + close + delim.len(),
    })
}

/// The operators in `sql`, as Postgres splits them: for tests.
#[cfg(test)]
fn operators(sql: &str) -> Result<Vec<&str>, ScanError> {
    let b = sql.as_bytes();
    let mut at = 0;
    let mut found = Vec::new();
    while at < b.len() {
        let t = next_token(b, at)?;
        if t.kind == Token::Operator {
            found.push(&sql[at..t.end]);
        }
        at = t.end;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(fragment: &str, first: u32, casts: &[&str]) -> Result<(String, u32), ScanError> {
        let mut out = String::new();
        let next = scan_fragment(fragment, first, casts, &mut out)?;
        Ok((out, next))
    }

    // covers: R-1221, R-0433, T-0281, T-0002
    #[test]
    fn the_plans_example_is_renumbered_from_3_with_each_slots_cast() {
        let (out, next) = scan(
            "price < $1 AND tag = '$1' AND x = ANY($2) -- $1",
            3,
            &["numeric", "text[]"],
        )
        .unwrap();
        assert_eq!(
            out,
            "price < ($3::numeric) AND tag = '$1' AND x = ANY(($4::text[])) -- $1"
        );
        assert_eq!(next, 5);
    }

    // covers: R-1221, R-0433, T-0281
    #[test]
    fn every_way_a_dollar_n_can_hide_stays_untouched() {
        // The 16 ways R-1221 lists, each holding $1 that must stay text, and a
        // real $1 after it that's renumbered.
        let hidden = [
            ("standard string", "'a $1 b'"),
            ("standard string with ''", "'it''s $1'"),
            ("escape string", r"E'a \' $1 '"),
            ("escape string, lower case", r"e'\\$1'"),
            ("bit string", "B'$1'"),
            ("hex string", "X'$1'"),
            ("national string", "N'$1'"),
            ("Unicode string", "U&'$1'"),
            ("quoted identifier", "\"col $1\""),
            ("quoted identifier with \"\"", "\"a\"\"$1\""),
            ("Unicode identifier", "U&\"$1\""),
            ("line comment", "-- $1\n"),
            ("nested block comment", "/* a /* $1 */ $1 */"),
            ("dollar quote", "$$ $1 $$"),
            ("tagged dollar quote", "$tag$ $1 $x$ $tag$"),
            ("identifier holding $", "a$1"),
        ];
        assert_eq!(hidden.len(), 16);
        for (what, text) in hidden {
            let (out, next) = scan(&format!("{text} = $1"), 7, &["int8"]).unwrap();
            assert_eq!(out, format!("{text} = ($7::int8)"), "{what}");
            assert_eq!(next, 8, "{what}");
        }
        // A backslash in a standard string is an ordinary character, so the
        // quote after it closes the string.
        let (out, _) = scan(r"'a\' = $1", 1, &["text"]).unwrap();
        assert_eq!(out, r"'a\' = ($1::text)");
        // An E string's backslash escapes its quote.
        let (out, _) = scan(r"E'a\'' = $1", 1, &["text"]).unwrap();
        assert_eq!(out, r"E'a\'' = ($1::text)");
        // A prefix letter that ends an identifier isn't a prefix.
        let (out, _) = scan("name'$1' || $1", 1, &["text"]).unwrap();
        assert_eq!(out, "name'$1' || ($1::text)");
    }

    // covers: R-1221, R-0433, T-0281
    #[test]
    fn a_string_continued_on_the_next_line_keeps_its_mode() {
        // Review 1's case: Postgres reads the second part as an escape string
        // too, so `\'` escapes the quote and `$1` is text.
        for between in ["\n", " -- c\n", "\r\n  ", "\n-- c\n\t", " \t\n\n"] {
            let text = format!(r"E'x'{between}'\' $1 \''");
            let (out, _) = scan(&format!("{text} = $1"), 3, &["text"]).unwrap();
            assert_eq!(out, format!("{text} = ($3::text)"), "{between:?}");
        }
        // Each mode, continued: `$1` in the second part stays text, and a
        // real `$1` after it is renumbered.
        for start in [
            "'a'", "E'a'", "e'a'", "B'0'", "X'f'", "N'a'", "U&'a'", "'it''s'",
        ] {
            let text = format!("{start}\n'$1 '' $1'");
            let (out, _) = scan(&format!("{text} || $1"), 2, &["text"]).unwrap();
            assert_eq!(out, format!("{text} || ($2::text)"), "{start}");
        }
        // A standard string continued is read standard: the backslash is
        // ordinary and the quote after it closes the string.
        let (out, _) = scan("'x'\n'\\' || $1 || ''", 1, &["text"]).unwrap();
        assert_eq!(out, "'x'\n'\\' || ($1::text) || ''");
        // An escape string's continued part holds an escaped quote and then
        // a third part.
        let text = "E'a'\n'\\' $1'\n'$1'";
        let (out, _) = scan(&format!("{text} $1"), 1, &["int4"]).unwrap();
        assert_eq!(out, format!("{text} ($1::int4)"));
        // A continued U& string's UESCAPE follows the last part.
        let text = "U&'a'\n'!0041 $1' UESCAPE '!'";
        let (out, _) = scan(&format!("{text} = $1"), 1, &["text"]).unwrap();
        assert_eq!(out, format!("{text} = ($1::text)"));
        // No newline: not a continuation (Postgres refuses `'a' 'b'`), and a
        // block comment isn't the whitespace `scan.l` allows.
        let (out, _) = scan(r"E'a' '\' $1 ''", 1, &["int4"]).unwrap();
        assert_eq!(out, r"E'a' '\' ($1::int4) ''");
        let (out, _) = scan("E'a' /*\n*/ '\\' $1 ''", 1, &["int4"]).unwrap();
        assert_eq!(out, "E'a' /*\n*/ '\\' ($1::int4) ''");
        // A quoted name doesn't continue.
        let (out, _) = scan("\"a\"\n\"b\" $1", 1, &["int4"]).unwrap();
        assert_eq!(out, "\"a\"\n\"b\" ($1::int4)");
        // A continued part left open is unterminated.
        assert_eq!(
            scan("E'a'\n'\\' $1", 1, &["int4"]),
            Err(ScanError::Unterminated)
        );
    }

    // covers: R-1221, T-0281
    #[test]
    fn operators_split_as_postgres_splits_them() {
        // A comment starts inside a run of operator characters.
        assert_eq!(operators("a +--$1\n- b").unwrap(), ["+", "-"]);
        assert_eq!(operators("a */* $1 */ b").unwrap(), ["*"]);
        let (out, _) = scan("a +--$1\n- $1", 1, &["int4"]).unwrap();
        assert_eq!(out, "a +--$1\n- ($1::int4)");
        let (out, _) = scan("a */* $1 */ $1", 1, &["int4"]).unwrap();
        assert_eq!(out, "a */* $1 */ ($1::int4)");
        // A trailing + or - comes off a longer operator unless it holds one of
        // ~ ! @ # ^ & | ` ? %.
        assert_eq!(operators("a=-$1").unwrap(), ["=", "-"]);
        assert_eq!(operators("a<=+-$1").unwrap(), ["<=", "+", "-"]);
        assert_eq!(operators("a@-$1").unwrap(), ["@-"]);
        assert_eq!(operators("a!=-1").unwrap(), ["!=-"]);
        assert_eq!(operators("a ?- b").unwrap(), ["?-"]);
        assert_eq!(operators("a - b").unwrap(), ["-"]);
        assert_eq!(operators("a<>b").unwrap(), ["<>"]);
        let (out, _) = scan("a=-$1", 1, &["int4"]).unwrap();
        assert_eq!(out, "a=-($1::int4)");
    }

    // covers: R-1221, T-0281
    #[test]
    fn an_unterminated_quote_or_comment_is_refused() {
        for text in [
            "a = 'open",
            "a = E'open\\'",
            "a = \"open",
            "a = U&\"open",
            "/* open",
            "/* a /* b */ still open",
            "$$ open",
            "$t$ open $u$",
            "X'open",
        ] {
            let mut out = String::from("kept");
            assert_eq!(
                scan_fragment(&format!("{text} $1"), 1, &["int4"], &mut out),
                Err(ScanError::Unterminated),
                "{text}"
            );
            assert_eq!(out, "kept", "left as it was");
        }
        // A line comment needs no end.
        assert_eq!(
            scan("$1 -- to the end", 1, &["int4"]).unwrap().0,
            "($1::int4) -- to the end"
        );
    }

    // covers: R-0433, T-0281, T-0084
    #[test]
    fn a_fragment_is_renumbered_from_any_start() {
        for first in [1, 2, 9, 10, 99, 65_535] {
            let (out, next) = scan("a = $2 OR b = $1 OR c = $2", first, &["int4", "text"]).unwrap();
            assert_eq!(
                out,
                format!(
                    "a = (${}::text) OR b = (${}::int4) OR c = (${}::text)",
                    first + 1,
                    first,
                    first + 1
                )
            );
            assert_eq!(next, first + 2);
        }
        // Two fragments joined: each counts from $1.
        let mut out = String::new();
        let next = scan_fragment("x = $1", 1, &["int8"], &mut out).unwrap();
        out.push_str(" AND ");
        let next = scan_fragment("y < $1 AND z > $1", next, &["numeric"], &mut out).unwrap();
        assert_eq!(
            out,
            "x = ($1::int8) AND y < ($2::numeric) AND z > ($2::numeric)"
        );
        assert_eq!(next, 3);
        // Multi-digit numbers, subscripts and field selections.
        let casts: Vec<&str> = (0..12).map(|_| "int8[]").collect();
        let (out, _) = scan("$12[1] + ($11).n", 1, &casts).unwrap();
        assert_eq!(out, "($12::int8[])[1] + (($11::int8[])).n");
        // No parameters: the fragment as it is.
        assert_eq!(
            scan("SELECT 1", 4, &[]).unwrap(),
            ("SELECT 1".to_owned(), 4)
        );
        // An empty cast leaves the parameter uncast.
        assert_eq!(scan("a = $1", 3, &[""]).unwrap().0, "a = $3");
    }

    // covers: R-1221, T-0281
    #[test]
    fn a_parameter_the_fragment_lacks_is_refused() {
        for (text, number) in [("a = $2", 2), ("a = $0", 0), ("a = $99999999999", u32::MAX)] {
            let mut out = String::new();
            assert_eq!(
                scan_fragment(text, 1, &["int4"], &mut out),
                Err(ScanError::UnknownParameter { number, given: 1 }),
                "{text}"
            );
            assert!(out.is_empty());
        }
        // `$1a` is junk Postgres refuses: left as written.
        assert_eq!(scan("$1a", 1, &["int4"]).unwrap().0, "$1a");
        // A lone `$`, and `$` after a number.
        assert_eq!(scan("a $ b", 1, &[]).unwrap().0, "a $ b");
        assert_eq!(scan("1$1", 1, &["int4"]).unwrap().0, "1($1::int4)");
    }
}
