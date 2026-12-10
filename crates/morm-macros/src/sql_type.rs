//! A column's `sql` type, read as Postgres's parser reads it, far enough to
//! know how Postgres changes a literal default on the way in (R-0775):
//! `numeric(p, s)` rounds a number to its scale, `char(n)` pads or cuts a
//! string to `n` characters, and `varchar(n)` cuts one past `n`.
//!
//! Every spelling Postgres takes for these types is read, as Postgres 17.11
//! and 18.6 took them: the keywords (`numeric`, `decimal`, `dec`, `char`,
//! `character`, `nchar`, `national character`, `varchar`, `char varying` and
//! the rest), the names in `pg_catalog` (`"numeric"`, `bpchar`, `varchar`),
//! quoted or not, with or without `pg_catalog.`, also quoted, and in
//! `U&"..."` form; comments and any spacing between the tokens; and each
//! type modifier as an integer in any form Postgres 16 and later take
//! (`0x10`, `1_000`), negated with `-`, or as a string constant (`'2'`,
//! `E'2'`, `$$2$$`), which Postgres reads as an integer. A spelling of one
//! of these types whose modifiers morm can't read is [`Stores::Unread`], so
//! the macro refuses a literal default on it rather than miss a change.

/// What Postgres does to a literal default on its way into the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stores {
    /// `numeric(p, s)`, or `numeric(p)` with scale 0: a number is rounded to
    /// `s` digits after the point, or under a negative scale to a multiple of
    /// `10^-s`.
    Numeric(i64),
    /// `char(n)`, `n` 1 when bare: a string is padded with spaces to `n`
    /// characters, or cut to `n` when only spaces are past it.
    Char(i64),
    /// `varchar(n)`: a string is cut to `n` characters when only spaces are
    /// past it.
    Varchar(i64),
    /// A spelling of `numeric`, `char` or `varchar` whose type modifiers
    /// morm can't read.
    Unread(Family),
    /// Anything else: another type, these types with no length or
    /// precision (`numeric`, `varchar`, `bpchar`), or an array of them.
    AsWritten,
}

/// Which literals a type of [`Stores::Unread`] changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    /// `numeric`: numbers.
    Numeric,
    /// `char` and `varchar`: quoted strings.
    Text,
}

/// One token of the type's text.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    /// An unquoted identifier or keyword, lowercased as Postgres folds it.
    Word(String),
    /// A quoted identifier, as Postgres reads it.
    Quoted(String),
    /// A `U&"..."` identifier, its escapes not yet undone (a `UESCAPE`
    /// after it may change the escape character).
    Unicode(String),
    /// An integer constant.
    Int(i64),
    /// A string constant, as Postgres reads it.
    Str(String),
    /// One character of punctuation or an operator.
    Punct(char),
    /// Anything else: a number that isn't an integer, a string form read
    /// as something other than a plain constant, an unclosed quote.
    Other,
}

/// What `sql` does to a literal default.
pub(crate) fn stores(sql: &str) -> Stores {
    let Some(toks) = tokens(sql) else {
        return Stores::AsWritten;
    };
    let mut p = 0;
    let at = |i: usize| toks.get(i);
    let name_is =
        |t: Option<&Tok>, n: &str| matches!(t, Some(Tok::Word(w) | Tok::Quoted(w)) if w == n);
    // What the name is, and whether it's a keyword spelling of char, whose
    // bare form is char(1).
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Numeric,
        Char { bare_is_one: bool },
        Varchar,
    }
    let kind = if name_is(at(0), "pg_catalog") && at(1) == Some(&Tok::Punct('.')) {
        p = 3;
        match at(2) {
            Some(Tok::Word(n) | Tok::Quoted(n)) => match n.as_str() {
                "numeric" => Kind::Numeric,
                "bpchar" => Kind::Char { bare_is_one: false },
                "varchar" => Kind::Varchar,
                _ => return Stores::AsWritten,
            },
            _ => return Stores::AsWritten,
        }
    } else {
        let word = |i: usize| match at(i) {
            Some(Tok::Word(w)) => Some(w.as_str()),
            _ => None,
        };
        let varying = |i: usize, p: &mut usize| {
            if word(i) == Some("varying") {
                *p = i + 1;
                Kind::Varchar
            } else {
                *p = i;
                Kind::Char { bare_is_one: true }
            }
        };
        match at(0) {
            Some(Tok::Quoted(n)) => {
                p = 1;
                match n.as_str() {
                    "numeric" => Kind::Numeric,
                    "bpchar" => Kind::Char { bare_is_one: false },
                    "varchar" => Kind::Varchar,
                    _ => return Stores::AsWritten,
                }
            }
            Some(Tok::Word(w)) => match w.as_str() {
                "numeric" | "decimal" | "dec" => {
                    p = 1;
                    Kind::Numeric
                }
                "bpchar" => {
                    p = 1;
                    Kind::Char { bare_is_one: false }
                }
                "varchar" => {
                    p = 1;
                    Kind::Varchar
                }
                "char" | "character" | "nchar" => varying(1, &mut p),
                "national" if matches!(word(1), Some("char" | "character")) => varying(2, &mut p),
                _ => return Stores::AsWritten,
            },
            _ => return Stores::AsWritten,
        }
    };
    let family = match kind {
        Kind::Numeric => Family::Numeric,
        _ => Family::Text,
    };
    // The type modifiers: `(` each an integer or a string, `,` between, `)`.
    let mut mods = Vec::new();
    if at(p) == Some(&Tok::Punct('(')) {
        p += 1;
        loop {
            let mut negative = false;
            while at(p) == Some(&Tok::Punct('-')) {
                negative = !negative;
                p += 1;
            }
            let value = match at(p) {
                Some(Tok::Int(v)) => Some(if negative { -v } else { *v }),
                Some(Tok::Str(s)) if !negative => string_int(s),
                _ => None,
            };
            let Some(value) = value else {
                return Stores::Unread(family);
            };
            mods.push(value);
            p += 1;
            match at(p) {
                Some(Tok::Punct(',')) => p += 1,
                Some(Tok::Punct(')')) => {
                    p += 1;
                    break;
                }
                _ => return Stores::Unread(family),
            }
        }
    }
    match at(p) {
        None => {}
        // An array: its default isn't one number or one string.
        Some(Tok::Punct('[')) => return Stores::AsWritten,
        Some(Tok::Word(w)) if w == "array" => return Stores::AsWritten,
        Some(_) => return Stores::Unread(family),
    }
    match (kind, mods.as_slice()) {
        (Kind::Numeric, []) => Stores::AsWritten,
        (Kind::Numeric, [_]) => Stores::Numeric(0),
        (Kind::Numeric, [_, scale]) => Stores::Numeric(*scale),
        (Kind::Char { bare_is_one: true }, []) => Stores::Char(1),
        (Kind::Char { bare_is_one: false } | Kind::Varchar, []) => Stores::AsWritten,
        (Kind::Char { .. }, [n]) => Stores::Char(*n),
        (Kind::Varchar, [n]) => Stores::Varchar(*n),
        _ => Stores::Unread(family),
    }
}

/// Postgres's whitespace between tokens.
fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// A character an unquoted identifier may start with.
fn ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || !c.is_ascii()
}

/// A character an unquoted identifier may go on with.
fn ident_char(c: char) -> bool {
    ident_start(c) || c.is_ascii_digit() || c == '$'
}

/// `sql`'s tokens, comments and spacing left out; `None` when a comment
/// isn't closed.
fn tokens(sql: &str) -> Option<Vec<Tok>> {
    let s: Vec<char> = sql.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let next = s.get(i + 1).copied();
        if space(c) {
            i += 1;
        } else if c == '-' && next == Some('-') {
            while i < s.len() && s[i] != '\n' && s[i] != '\r' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            // Comments nest.
            let mut depth = 0usize;
            loop {
                match (s.get(i), s.get(i + 1)) {
                    (Some('/'), Some('*')) => {
                        depth += 1;
                        i += 2;
                    }
                    (Some('*'), Some('/')) => {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    }
                    (Some(_), _) => i += 1,
                    (None, _) => return None,
                }
            }
        } else if c == '\'' {
            out.push(quoted(&s, &mut i, '\'').map_or(Tok::Other, Tok::Str));
        } else if c == '"' {
            out.push(match quoted(&s, &mut i, '"') {
                Some(name) if !name.is_empty() => Tok::Quoted(name),
                _ => Tok::Other,
            });
        } else if matches!(c, 'e' | 'E') && next == Some('\'') {
            i += 1;
            out.push(escaped(&s, &mut i).map_or(Tok::Other, Tok::Str));
        } else if matches!(c, 'u' | 'U')
            && next == Some('&')
            && matches!(s.get(i + 2), Some('"' | '\''))
        {
            i += 2;
            let quote = s[i];
            let raw = quoted(&s, &mut i, quote);
            out.push(match raw {
                Some(raw) if quote == '"' && !raw.is_empty() => Tok::Unicode(raw),
                _ => Tok::Other,
            });
        } else if matches!(c, 'n' | 'N' | 'b' | 'B' | 'x' | 'X') && next == Some('\'') {
            // A national or bit string: not a plain string constant.
            i += 1;
            let _ = quoted(&s, &mut i, '\'');
            out.push(Tok::Other);
        } else if c == '$' && next.is_some_and(|n| n == '$' || (ident_start(n))) {
            out.push(dollar(&s, &mut i).map_or(Tok::Other, Tok::Str));
        } else if c.is_ascii_digit() || (c == '.' && next.is_some_and(|n| n.is_ascii_digit())) {
            let start = i;
            while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == '_' || s[i] == '.') {
                i += 1;
            }
            let text: String = s[start..i].iter().collect();
            out.push(integer(&text).map_or(Tok::Other, Tok::Int));
        } else if ident_start(c) {
            let start = i;
            while i < s.len() && ident_char(s[i]) {
                i += 1;
            }
            let word: String = s[start..i].iter().collect();
            out.push(Tok::Word(word.to_ascii_lowercase()));
        } else {
            out.push(Tok::Punct(c));
            i += 1;
        }
    }
    unicode_names(&mut out);
    Some(out)
}

/// The text between `quote`s from `s[*i]`, a doubled quote read as one;
/// `None` when it isn't closed. Leaves `*i` past the closing quote.
fn quoted(s: &[char], i: &mut usize, quote: char) -> Option<String> {
    let mut out = String::new();
    *i += 1;
    loop {
        let c = *s.get(*i)?;
        *i += 1;
        if c == quote {
            if s.get(*i) == Some(&quote) {
                out.push(quote);
                *i += 1;
            } else {
                return Some(out);
            }
        } else {
            out.push(c);
        }
    }
}

/// An `E'...'` string from its opening quote at `s[*i]`, its backslash
/// escapes undone.
fn escaped(s: &[char], i: &mut usize) -> Option<String> {
    let mut out = String::new();
    *i += 1;
    loop {
        let c = *s.get(*i)?;
        *i += 1;
        match c {
            '\'' if s.get(*i) == Some(&'\'') => {
                out.push('\'');
                *i += 1;
            }
            '\'' => return Some(out),
            '\\' => {
                let e = *s.get(*i)?;
                *i += 1;
                let digits = |i: &mut usize, radix: u32, most: usize| {
                    let start = *i;
                    while *i < s.len() && *i - start < most && s[*i].is_digit(radix) {
                        *i += 1;
                    }
                    let text: String = s[start..*i].iter().collect();
                    u32::from_str_radix(&text, radix).ok()
                };
                let ch = match e {
                    'b' => '\x08',
                    'f' => '\x0c',
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '0'..='7' => {
                        *i -= 1;
                        char::from_u32(digits(i, 8, 3)?)?
                    }
                    'x' if s.get(*i).is_some_and(char::is_ascii_hexdigit) => {
                        char::from_u32(digits(i, 16, 2)?)?
                    }
                    'u' => {
                        let start = *i;
                        let v = digits(i, 16, 4)?;
                        (*i - start == 4).then_some(())?;
                        char::from_u32(v)?
                    }
                    'U' => {
                        let start = *i;
                        let v = digits(i, 16, 8)?;
                        (*i - start == 8).then_some(())?;
                        char::from_u32(v)?
                    }
                    other => other,
                };
                out.push(ch);
            }
            other => out.push(other),
        }
    }
}

/// A `$tag$...$tag$` string from its first `$` at `s[*i]`.
fn dollar(s: &[char], i: &mut usize) -> Option<String> {
    let start = *i;
    *i += 1;
    while *i < s.len() && s[*i] != '$' {
        if !ident_char(s[*i]) || s[*i] == '$' {
            return None;
        }
        *i += 1;
    }
    *i += 1;
    let tag: Vec<char> = s.get(start..*i)?.to_vec();
    let body = *i;
    while *i + tag.len() <= s.len() {
        if s[*i..*i + tag.len()] == tag[..] {
            let text: String = s[body..*i].iter().collect();
            *i += tag.len();
            return Some(text);
        }
        *i += 1;
    }
    *i = s.len();
    None
}

/// Undoes each `U&"..."` name's escapes, with the escape character a
/// `UESCAPE 'c'` after it gives, or `\`.
fn unicode_names(toks: &mut Vec<Tok>) {
    let mut i = 0;
    while i < toks.len() {
        if let Tok::Unicode(raw) = &toks[i] {
            let mut escape = '\\';
            let mut take = 1;
            if toks.get(i + 1) == Some(&Tok::Word("uescape".into())) {
                take = 3;
                escape = match toks.get(i + 2) {
                    Some(Tok::Str(e)) if e.chars().count() == 1 => e.chars().next().unwrap_or('\\'),
                    _ => '\0',
                };
                if escape.is_ascii_hexdigit()
                    || matches!(escape, '+' | '\'' | '"' | '\0')
                    || space(escape)
                {
                    escape = '\0';
                }
            }
            let name = (escape != '\0')
                .then(|| unescape(raw, escape))
                .flatten()
                .filter(|n| !n.is_empty());
            let tok = name.map_or(Tok::Other, Tok::Quoted);
            toks.splice(i..(i + take).min(toks.len()), [tok]);
        }
        i += 1;
    }
}

/// A `U&"..."` name's text with `escape` followed by 4 hex digits, `+` and
/// 6 hex digits, or itself, undone.
fn unescape(raw: &str, escape: char) -> Option<String> {
    let s: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] != escape {
            out.push(s[i]);
            i += 1;
            continue;
        }
        if s.get(i + 1) == Some(&escape) {
            out.push(escape);
            i += 2;
            continue;
        }
        let (start, len) = if s.get(i + 1) == Some(&'+') {
            (i + 2, 6)
        } else {
            (i + 1, 4)
        };
        let hex: String = s.get(start..start + len)?.iter().collect();
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
        i = start + len;
    }
    Some(out)
}

/// An unsigned integer constant as Postgres 16 and later read it: decimal
/// digits, or `0x`, `0o` or `0b` and digits of that base, with single `_`
/// between digits.
fn integer(text: &str) -> Option<i64> {
    let lower = text.to_ascii_lowercase();
    let (radix, digits, lead_ok) = match lower.get(..2) {
        Some("0x") => (16, &lower[2..], true),
        Some("0o") => (8, &lower[2..], true),
        Some("0b") => (2, &lower[2..], true),
        _ => (10, lower.as_str(), false),
    };
    let mut clean = String::with_capacity(digits.len());
    let mut prev_digit = lead_ok;
    let mut last_underscore = false;
    for c in digits.chars() {
        if c == '_' {
            if !prev_digit || last_underscore {
                return None;
            }
            last_underscore = true;
        } else if c.is_digit(radix) {
            clean.push(c);
            prev_digit = true;
            last_underscore = false;
        } else {
            return None;
        }
    }
    if clean.is_empty() || last_underscore {
        return None;
    }
    i64::from_str_radix(&clean, radix).ok()
}

/// A string type modifier as Postgres reads it into an integer: spacing
/// around it, a sign, then an integer in any form [`integer`] reads.
fn string_int(s: &str) -> Option<i64> {
    let t = s.trim_matches(space);
    let (negative, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let v = integer(t)?;
    Some(if negative { -v } else { v })
}
