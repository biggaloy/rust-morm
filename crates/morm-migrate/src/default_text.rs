//! The check a model's `default` text passes before it goes into database
//! B's DDL as `DEFAULT (` + the text + a newline + `)` (R-0545).
//!
//! The text is read as Postgres's lexer reads it with
//! `standard_conforming_strings = on`, which database B's session sets
//! before it writes any DDL: outside strings (standard, escape `E'..'`,
//! Unicode `U&'..'`, bit and hex, and dollar-quoted), quoted names and
//! comments (`--` to the end of the line, and `/* */`, which nest), its
//! parentheses must balance, never closing one it didn't open, and it must
//! leave no string, quoted name or `/* */` comment open. Otherwise it's
//! refused, since it could reach past its column even when wrapped, adding
//! or dropping columns.
//!
//! A string continues as Postgres's lexer continues it (`{quotecontinue}` in
//! its `scan.l`): after a closing quote, whitespace that holds a newline,
//! with `--` comments in it, and then a quote carry on the same string in
//! the same mode, so after `E'..'` the next part reads with backslash
//! escapes too. Bit, hex, `N'..'` and `U&'..'` strings continue the same way;
//! dollar-quoted strings and quoted names never do.

/// Why a default's text is refused, or `Ok` when it's safe to wrap.
pub(crate) fn check(text: &str) -> Result<(), &'static str> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut depth: i64 = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'-' if b.get(i + 1) == Some(&b'-') => {
                // To the end of the line, which the wrapping newline ends.
                while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => i = block_comment(b, i)?,
            b'\'' => i = string(b, i, false)?,
            b'"' => i = quoted_name(b, i)?,
            b'$' => i = dollar(b, i)?,
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                if depth < 0 {
                    return Err("its parentheses don't balance: it closes one it didn't open");
                }
                i += 1;
            }
            c if ident_start(c) => {
                let start = i;
                while i < b.len() && ident_cont(b[i]) {
                    i += 1;
                }
                let word = &b[start..i];
                let next = b.get(i).copied();
                match (word, next) {
                    // E'..': backslash escapes.
                    ([b'e' | b'E'], Some(b'\'')) => i = string(b, i, true)?,
                    // B'..', X'..', N'..': standard strings.
                    ([b'b' | b'B' | b'x' | b'X' | b'n' | b'N'], Some(b'\'')) => {
                        i = string(b, i, false)?;
                    }
                    // U&'..' and U&"..": standard string and quoted name.
                    ([b'u' | b'U'], Some(b'&')) => match b.get(i + 1) {
                        Some(b'\'') => i = string(b, i + 1, false)?,
                        Some(b'"') => i = quoted_name(b, i + 1)?,
                        _ => {}
                    },
                    _ => {}
                }
            }
            _ => i += 1,
        }
    }
    if depth != 0 {
        return Err("its parentheses don't balance: it leaves one open");
    }
    Ok(())
}

fn ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

fn ident_cont(c: u8) -> bool {
    ident_start(c) || c.is_ascii_digit() || c == b'$'
}

/// A string starting at the quote at `i`, with every part that continues
/// it; the index just past it.
pub(crate) fn string(b: &[u8], i: usize, escapes: bool) -> Result<usize, &'static str> {
    let mut j = i + 1;
    loop {
        match b.get(j) {
            None => return Err("it leaves a string open"),
            Some(b'\\') if escapes => j += 2,
            Some(b'\'') if b.get(j + 1) == Some(&b'\'') => j += 2,
            Some(b'\'') => match continuation(b, j + 1) {
                // The next part, in the same mode.
                Some(quote) => j = quote + 1,
                None => return Ok(j + 1),
            },
            Some(_) => j += 1,
        }
    }
}

/// Where a string that closed just before `i` continues: the index of the
/// quote that opens its next part, when Postgres's `{quotecontinue}` matches
/// there. That is `{horiz_whitespace}* {newline} {special_whitespace}*` and
/// a quote, where horizontal whitespace is a space, tab, form feed or
/// vertical tab or a `--` comment, a newline is `\n` or `\r`, and special
/// whitespace is any whitespace, newlines included, or a `--` comment ended
/// by a newline.
fn continuation(b: &[u8], i: usize) -> Option<usize> {
    let mut k = i;
    let comment = |k: &mut usize| {
        while *k < b.len() && b[*k] != b'\n' && b[*k] != b'\r' {
            *k += 1;
        }
    };
    loop {
        match b.get(k) {
            Some(b' ' | b'\t' | 0x0b | 0x0c) => k += 1,
            Some(b'-') if b.get(k + 1) == Some(&b'-') => comment(&mut k),
            _ => break,
        }
    }
    if !matches!(b.get(k), Some(b'\n' | b'\r')) {
        return None;
    }
    k += 1;
    loop {
        match b.get(k) {
            Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) => k += 1,
            Some(b'-') if b.get(k + 1) == Some(&b'-') => {
                comment(&mut k);
                // A comment counts only when a newline ends it.
                b.get(k)?;
            }
            _ => break,
        }
    }
    (b.get(k) == Some(&b'\'')).then_some(k)
}

/// A quoted name starting at the quote at `i`.
fn quoted_name(b: &[u8], i: usize) -> Result<usize, &'static str> {
    let mut j = i + 1;
    loop {
        match b.get(j) {
            None => return Err("it leaves a quoted name open"),
            Some(b'"') if b.get(j + 1) == Some(&b'"') => j += 2,
            Some(b'"') => return Ok(j + 1),
            Some(_) => j += 1,
        }
    }
}

/// A `/* */` comment starting at `i`; they nest.
fn block_comment(b: &[u8], i: usize) -> Result<usize, &'static str> {
    let mut j = i + 2;
    let mut depth = 1;
    loop {
        match (b.get(j), b.get(j + 1)) {
            (None, _) => return Err("it leaves a /* */ comment open"),
            (Some(b'/'), Some(b'*')) => {
                depth += 1;
                j += 2;
            }
            (Some(b'*'), Some(b'/')) => {
                depth -= 1;
                j += 2;
                if depth == 0 {
                    return Ok(j);
                }
            }
            _ => j += 1,
        }
    }
}

/// A `$` at `i`: a parameter such as `$1`, a dollar-quoted string such as
/// `$$..$$` or `$tag$..$tag$`, or a lone `$`.
pub(crate) fn dollar(b: &[u8], i: usize) -> Result<usize, &'static str> {
    let mut j = i + 1;
    if b.get(j).is_some_and(u8::is_ascii_digit) {
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        return Ok(j);
    }
    if b.get(j).is_some_and(|&c| ident_start(c)) {
        while b.get(j).is_some_and(|&c| ident_cont(c) && c != b'$') {
            j += 1;
        }
    }
    if b.get(j) != Some(&b'$') {
        return Ok(i + 1);
    }
    let tag = &b[i..=j];
    let body = j + 1;
    match b[body..].windows(tag.len()).position(|w| w == tag) {
        Some(at) => Ok(body + at + tag.len()),
        None => Err("it leaves a dollar-quoted string open"),
    }
}

#[cfg(test)]
mod tests {
    use super::check;

    // covers: R-0545
    #[test]
    fn a_default_that_could_reach_past_its_column_is_refused() {
        for ok in [
            "5 -- five",
            "now()",
            "'a)b'",
            "'it''s'",
            "E'\\')'",
            "$$)$$",
            "$x$ ) $x$",
            "\"a)\"",
            "U&'d\\0061t)'",
            "U&\"a)\"",
            "/* ) /* ( */ */ 1",
            "'\\' -- '), y int DEFAULT (2 -- '",
            "B'101'",
            "x'1f'",
            "f($1)",
            "a$b$ + 1",
            "(1 + (2))",
            // A continued string keeps its first part's mode: escapes after
            // E'..'.
            "E'a'\n'\\')'",
            "E'a' -- c\n\t'\\')'",
            "'a'\r\n  -- c\n  'b)'",
            "B'1'\n'0)'",
            // No newline, no continuation: a standard string follows.
            "E'a' '\\' '), y int DEFAULT (2 -- '",
            "E'a' /* c */\n'\\' ')'",
        ] {
            assert_eq!(check(ok), Ok(()), "{ok}");
        }
        for (bad, why) in [
            ("1), y int DEFAULT (2", "parentheses"),
            ("/* /* */ ' */ 1), y int DEFAULT (2 -- '", "parentheses"),
            ("'open", "string open"),
            ("E'\\'", "string open"),
            ("1 /* open", "comment open"),
            ("/* /* */", "comment open"),
            ("\"open", "quoted name open"),
            ("$$ open", "dollar-quoted"),
            ("(1", "leaves one open"),
            ("U&'open", "string open"),
            // The second part of E'..' continued over a newline reads with
            // escapes, as Postgres reads it, so \' doesn't end it.
            ("E'a'\n'\\' '), y int DEFAULT (2 -- '", "parentheses"),
            ("E'a' -- c\n'\\' '), y int DEFAULT (2 -- '", "parentheses"),
            (
                "E'a'\n -- c\n\n '\\' '), y int DEFAULT (2 -- '",
                "parentheses",
            ),
            ("U&'a'\n')' ), y int DEFAULT (2", "parentheses"),
            ("E'a'\n'\\'", "string open"),
        ] {
            let e = check(bad).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
    }
}
