//! The cast-name function: a column's SQL type to the cast morm writes for a
//! parameter bound through it, with no length, precision or scale (`char(n)` to
//! `bpchar`, `bit(n)` to `varbit`, `varchar(5)` to `varchar`, `numeric(10,2)`
//! to `numeric`). `#[model]` and `sql!` call it while they expand, and
//! `check_schema` calls it at startup.
//!
//! An explicit cast with a length, precision or scale cuts or rounds silently
//! (`'abcdefg'::varchar(5)` is `abcde`, `1.005::numeric(12,2)` is `1.01`, a
//! bare `char` is `char(1)`), so the cast never carries one; the column's own
//! check still applies when the value is stored (R-1212).
//!
//! Beside it, [`type_key`] spells a cast the one way morm compares column types
//! in (`integer` and `int4` alike are `int4`), and [`is_builtin`] says whether
//! a type is one of Postgres's own, which every field type's `SqlType` either
//! carries or refuses; a type that isn't, such as `ltree` or a domain, is
//! carried only by a type with a text form (R-1208).

use std::borrow::Cow;

/// One token of a type's text.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok<'a> {
    /// An unquoted word, as written.
    Word(&'a str),
    /// A quoted identifier, quotes included, as written.
    Quoted(&'a str),
    /// One character of punctuation: `(`, `)`, `[`, `]`, `.` or `,`.
    Punct(char),
    /// Anything else between the punctuation: a number, an operator.
    Other(&'a str),
}

/// Splits `s` into tokens, or `None` for an unclosed quote.
fn tokens(s: &str) -> Option<Vec<(Tok<'_>, usize, usize)>> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'"' {
            let start = i;
            i += 1;
            loop {
                match b.get(i) {
                    None => return None,
                    Some(b'"') if b.get(i + 1) == Some(&b'"') => i += 2,
                    Some(b'"') => {
                        i += 1;
                        break;
                    }
                    Some(_) => i += 1,
                }
            }
            out.push((Tok::Quoted(&s[start..i]), start, i));
        } else if matches!(c, b'(' | b')' | b'[' | b']' | b'.' | b',') {
            out.push((Tok::Punct(char::from(c)), i, i + 1));
            i += 1;
        } else if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 {
            let start = i;
            while i < b.len()
                && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$' || b[i] >= 0x80)
            {
                i += 1;
            }
            out.push((Tok::Word(&s[start..i]), start, i));
        } else {
            let start = i;
            while i < b.len()
                && !b[i].is_ascii_whitespace()
                && !matches!(b[i], b'(' | b')' | b'[' | b']' | b'.' | b',' | b'"')
            {
                i += 1;
            }
            out.push((Tok::Other(&s[start..i]), start, i));
        }
    }
    Some(out)
}

/// Whether `t` is the unquoted keyword `k`, in any case.
fn is_word(t: Option<&(Tok<'_>, usize, usize)>, k: &str) -> bool {
    matches!(t, Some((Tok::Word(w), _, _)) if w.eq_ignore_ascii_case(k))
}

/// The name `t` names, folded as Postgres folds it: an unquoted word in
/// lowercase, a quoted identifier as written inside its quotes.
fn name_of(t: &Tok<'_>) -> Option<String> {
    match t {
        Tok::Word(w) => Some(w.to_ascii_lowercase()),
        Tok::Quoted(q) => Some(q[1..q.len() - 1].replace("\"\"", "\"")),
        _ => None,
    }
}

/// The index just past a parenthesised group starting at `at`, or `at` when
/// there's none there.
fn skip_parens(toks: &[(Tok<'_>, usize, usize)], at: usize) -> usize {
    if !matches!(toks.get(at), Some((Tok::Punct('('), _, _))) {
        return at;
    }
    let mut depth = 0usize;
    let mut i = at;
    while i < toks.len() {
        match toks[i].0 {
            Tok::Punct('(') => depth += 1,
            Tok::Punct(')') => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    toks.len()
}

/// The integer inside the parenthesised group at `at`, such as `24` in
/// `float(24)`, if that's all it holds.
fn paren_int(toks: &[(Tok<'_>, usize, usize)], at: usize) -> Option<i64> {
    match (toks.get(at), toks.get(at + 1), toks.get(at + 2)) {
        (
            Some((Tok::Punct('('), _, _)),
            Some((Tok::Other(n), _, _)),
            Some((Tok::Punct(')'), _, _)),
        ) => n.parse().ok(),
        _ => None,
    }
}

/// How many array dimensions trail the type: `[]` or `[n]` each, or the
/// keyword `array` with or without one `[n]`; and where the base type ends.
fn array_suffix(toks: &[(Tok<'_>, usize, usize)]) -> (usize, usize) {
    let mut end = toks.len();
    let mut dims = 0;
    loop {
        // `[]` or `[n]`.
        if end >= 2 && toks[end - 1].0 == Tok::Punct(']') {
            let open = if toks[end - 2].0 == Tok::Punct('[') {
                end - 2
            } else if end >= 3
                && toks[end - 3].0 == Tok::Punct('[')
                && matches!(toks[end - 2].0, Tok::Other(_))
            {
                end - 3
            } else {
                break;
            };
            // `array[n]` is one dimension, not two.
            if is_word(open.checked_sub(1).and_then(|i| toks.get(i)), "array") {
                end = open - 1;
            } else {
                end = open;
            }
            dims += 1;
        } else if is_word(end.checked_sub(1).and_then(|i| toks.get(i)), "array") && end > 1 {
            end -= 1;
            dims += 1;
        } else {
            break;
        }
    }
    (end, dims)
}

/// The cast for a value of SQL type `sql_type`, such as `"char(5)"` to
/// `"bpchar"`. A list's cast is this with `[]` after it, and an array type's
/// cast is its element's with `[]`, so `varchar(5)[]` casts to `varchar[]`.
///
/// `char(n)`, `character(n)`, `nchar` and a bare `char` or `character` go to
/// `bpchar`; `varchar(n)` and `character varying(n)` to `varchar`; `bit(n)`,
/// `bit varying(n)` and a bare `bit` to `varbit`; `numeric(p,s)` and `decimal`
/// to `numeric`; `timestamp(p)` to `timestamp` and `timestamp(p) with time
/// zone` to `timestamptz`; `time(p)` and `timetz(p)` to `time` and `timetz`;
/// any `interval ...` to `interval`; `float(1..24)` to `float4`, and other
/// `float(p)` to `float8`. Any other name keeps its spelling, quoted parts and
/// a schema included, with a parenthesised modifier dropped, so `vector(3)`
/// casts to `vector`.
pub fn cast_name(sql_type: &str) -> Cow<'_, str> {
    let Some(toks) = tokens(sql_type) else {
        return Cow::Borrowed(sql_type.trim());
    };
    let (end, dims) = array_suffix(&toks);
    let base = base_cast(sql_type, &toks[..end]);
    if dims == 0 {
        return base;
    }
    let mut out = base.into_owned();
    for _ in 0..dims {
        out.push_str("[]");
    }
    Cow::Owned(out)
}

/// [`cast_name`] of a type with no array suffix.
fn base_cast<'a>(sql: &'a str, toks: &[(Tok<'a>, usize, usize)]) -> Cow<'a, str> {
    if toks.is_empty() {
        return Cow::Borrowed("");
    }
    // A `pg_catalog.` before a built-in name is left out of what's matched.
    let mut at = 0;
    if toks.len() > 2
        && name_of(&toks[0].0).as_deref() == Some("pg_catalog")
        && toks[1].0 == Tok::Punct('.')
    {
        at = 2;
    }
    let rest = &toks[at..];
    let w = |i: usize, k: &str| is_word(rest.get(i), k);
    let quoted = |i: usize, k: &str| {
        matches!(rest.get(i), Some((Tok::Quoted(_), _, _)))
            && rest.get(i).and_then(|t| name_of(&t.0)).as_deref() == Some(k)
    };
    let named = |i: usize, k: &str| w(i, k) || quoted(i, k);
    // `national character [varying]`, `national char [varying]`.
    let national = usize::from(w(0, "national"));
    let after_char = |i: usize| -> Option<&'static str> {
        if w(i, "varying") {
            Some("varchar")
        } else {
            Some("bpchar")
        }
    };
    let fixed: Option<&'static str> =
        if at == 0 && (w(national, "char") || w(national, "character")) {
            after_char(national + 1)
        } else if at == 0 && national == 0 && w(0, "nchar") {
            after_char(1)
        } else if named(0, "bpchar") {
            Some("bpchar")
        } else if named(0, "varchar") {
            Some("varchar")
        } else if (at == 0 && w(0, "bit")) || named(0, "varbit") {
            Some("varbit")
        } else if (at == 0 && (w(0, "decimal") || w(0, "dec"))) || named(0, "numeric") {
            Some("numeric")
        } else if (at == 0 && w(0, "timestamp")) || named(0, "timestamp") {
            Some(zone(rest, "timestamp", "timestamptz"))
        } else if named(0, "timestamptz") {
            Some("timestamptz")
        } else if (at == 0 && w(0, "time")) || named(0, "time") {
            Some(zone(rest, "time", "timetz"))
        } else if named(0, "timetz") {
            Some("timetz")
        } else if (at == 0 && w(0, "interval")) || named(0, "interval") {
            Some("interval")
        } else if at == 0 && w(0, "float") {
            match paren_int(rest, 1) {
                Some(p) if (1..=24).contains(&p) => Some("float4"),
                _ => Some("float8"),
            }
        } else {
            None
        };
    if let Some(cast) = fixed {
        return Cow::Borrowed(cast);
    }
    // Any other name: as written, up to a parenthesised modifier.
    let mut end = toks.len();
    if let Some(open) = toks.iter().position(|t| t.0 == Tok::Punct('(')) {
        let close = skip_parens(toks, open);
        // Only a modifier that ends the type, such as `vector(3)`, is
        // dropped; words after it, as in `foo(1) bar`, are kept.
        if close == toks.len() {
            end = open;
        } else {
            return Cow::Owned(
                join(sql, toks, 0, open) + " " + &join(sql, toks, close, toks.len()),
            );
        }
    }
    let (from, to) = (toks[0].1, toks[end - 1].2);
    Cow::Borrowed(sql[from..to].trim())
}

/// `toks[from..to]` as written, with the spacing between words kept as one
/// space where there was any.
fn join(sql: &str, toks: &[(Tok<'_>, usize, usize)], from: usize, to: usize) -> String {
    let mut out = String::new();
    for i in from..to {
        if i > from && toks[i].1 > toks[i - 1].2 {
            out.push(' ');
        }
        out.push_str(&sql[toks[i].1..toks[i].2]);
    }
    out
}

/// `with_zone` when the type's words end `with time zone`, else `plain`.
fn zone(
    toks: &[(Tok<'_>, usize, usize)],
    plain: &'static str,
    with_zone: &'static str,
) -> &'static str {
    let n = toks.len();
    if n >= 3
        && is_word(toks.get(n - 3), "with")
        && is_word(toks.get(n - 2), "time")
        && is_word(toks.get(n - 1), "zone")
    {
        with_zone
    } else {
        plain
    }
}

/// A cast, from [`cast_name`], spelled the one way morm compares column types
/// in: `pg_catalog.` left out, a built-in type's other names as its own
/// (`integer` and `int` as `int4`, `double precision` as `float8`, `boolean`
/// as `bool`), `citext` in any schema as `citext`, and an unquoted name in
/// lowercase, so `Vec<i16>` carrying `int4[]` sits on `integer[]`.
pub fn type_key(cast: &str) -> Cow<'_, str> {
    let trimmed = cast.trim();
    let mut dims = 0;
    let mut base = trimmed;
    while let Some(b) = base.strip_suffix("[]") {
        base = b.trim_end();
        dims += 1;
    }
    let Some(toks) = tokens(base) else {
        return Cow::Borrowed(trimmed);
    };
    let mut at = 0;
    if toks.len() > 2
        && name_of(&toks[0].0).as_deref() == Some("pg_catalog")
        && toks[1].0 == Tok::Punct('.')
    {
        at = 2;
    }
    let rest = &toks[at..];
    let words: Vec<String> = rest.iter().filter_map(|t| name_of(&t.0)).collect();
    let all_words = words.len() == rest.len();
    let unquoted = rest.iter().all(|t| matches!(t.0, Tok::Word(_)));
    let key: Option<String> = if all_words && unquoted && at == 0 {
        let s = words.join(" ");
        Some(
            match s.as_str() {
                "int" | "integer" => "int4",
                "smallint" => "int2",
                "bigint" => "int8",
                "real" => "float4",
                "double precision" => "float8",
                "boolean" => "bool",
                other => other,
            }
            .to_owned(),
        )
    } else if all_words && words.len() == 1 {
        // A quoted name, or one after `pg_catalog.`: the name itself.
        Some(words[0].clone())
    } else if rest.len() == 3
        && rest[1].0 == Tok::Punct('.')
        && name_of(&rest[2].0).as_deref() == Some("citext")
    {
        Some("citext".to_owned())
    } else {
        None
    };
    finish(key, dims, trimmed)
}

fn finish(key: Option<String>, dims: usize, trimmed: &str) -> Cow<'_, str> {
    match key {
        Some(mut k) => {
            for _ in 0..dims {
                k.push_str("[]");
            }
            if k == trimmed {
                Cow::Borrowed(trimmed)
            } else {
                Cow::Owned(k)
            }
        }
        None => Cow::Borrowed(trimmed),
    }
}

/// Postgres's own types, by [`type_key`]: the base, range and multirange
/// types in `pg_catalog`, each with a fixed OID. A field type's `SqlType`
/// lists which of them it carries; any other type, such as `citext`, `ltree`,
/// pgvector's `vector` or a domain, is one morm doesn't know.
const BUILTIN: &[&str] = &[
    "bool",
    "bytea",
    "char",
    "name",
    "int8",
    "int2",
    "int2vector",
    "int4",
    "regproc",
    "text",
    "oid",
    "tid",
    "xid",
    "xid8",
    "cid",
    "oidvector",
    "json",
    "xml",
    "jsonb",
    "jsonpath",
    "point",
    "lseg",
    "path",
    "box",
    "polygon",
    "line",
    "float4",
    "float8",
    "circle",
    "money",
    "macaddr",
    "macaddr8",
    "inet",
    "cidr",
    "aclitem",
    "bpchar",
    "varchar",
    "date",
    "time",
    "timestamp",
    "timestamptz",
    "interval",
    "timetz",
    "bit",
    "varbit",
    "numeric",
    "refcursor",
    "regprocedure",
    "regoper",
    "regoperator",
    "regclass",
    "regcollation",
    "regtype",
    "regrole",
    "regnamespace",
    "regconfig",
    "regdictionary",
    "uuid",
    "pg_lsn",
    "tsvector",
    "gtsvector",
    "tsquery",
    "txid_snapshot",
    "pg_snapshot",
    "int4range",
    "numrange",
    "tsrange",
    "tstzrange",
    "daterange",
    "int8range",
    "int4multirange",
    "nummultirange",
    "tsmultirange",
    "tstzmultirange",
    "datemultirange",
    "int8multirange",
];

/// Whether `key`, from [`type_key`], is one of Postgres's own types or an
/// array of one.
pub fn is_builtin(key: &str) -> bool {
    let mut base = key;
    while let Some(b) = base.strip_suffix("[]") {
        base = b;
    }
    BUILTIN.contains(&base)
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-1212, T-0279
    #[test]
    fn each_form_casts_with_no_length_precision_or_scale() {
        let cases: &[(&str, &str)] = &[
            ("char(5)", "bpchar"),
            ("CHAR(5)", "bpchar"),
            ("character(10)", "bpchar"),
            ("nchar", "bpchar"),
            ("nchar(3)", "bpchar"),
            ("national character(4)", "bpchar"),
            ("char", "bpchar"),
            ("character", "bpchar"),
            ("bpchar(3)", "bpchar"),
            ("varchar(5)", "varchar"),
            ("varchar", "varchar"),
            ("character varying(20)", "varchar"),
            ("char varying(2)", "varchar"),
            ("national character varying(3)", "varchar"),
            ("bit(8)", "varbit"),
            ("bit", "varbit"),
            ("bit varying(8)", "varbit"),
            ("varbit(3)", "varbit"),
            ("numeric(12,2)", "numeric"),
            ("numeric(12, 2)", "numeric"),
            ("numeric", "numeric"),
            ("decimal", "numeric"),
            ("decimal(10,3)", "numeric"),
            ("dec(4)", "numeric"),
            ("timestamp(3)", "timestamp"),
            ("timestamp", "timestamp"),
            ("timestamp(3) without time zone", "timestamp"),
            ("timestamp(3) with time zone", "timestamptz"),
            ("timestamp with time zone", "timestamptz"),
            ("timestamptz(0)", "timestamptz"),
            ("time(2)", "time"),
            ("time with time zone", "timetz"),
            ("timetz(4)", "timetz"),
            ("interval", "interval"),
            ("interval day to second(3)", "interval"),
            ("interval(2)", "interval"),
            ("interval year", "interval"),
            ("float(1)", "float4"),
            ("float(24)", "float4"),
            ("float(25)", "float8"),
            ("float(53)", "float8"),
            ("float", "float8"),
            ("pg_catalog.varchar(5)", "varchar"),
            ("\"pg_catalog\".\"numeric\"(10,2)", "numeric"),
            ("\"varchar\"(5)", "varchar"),
            ("vector(3)", "vector"),
            ("public.vector(3)", "public.vector"),
            ("\"My Type\"", "\"My Type\""),
            ("\"Sch\".\"My Type\"(4)", "\"Sch\".\"My Type\""),
            ("\"char\"", "\"char\""),
            ("integer", "integer"),
            ("double precision", "double precision"),
            ("int4", "int4"),
            ("citext", "citext"),
            ("ltree", "ltree"),
            ("varchar(5)[]", "varchar[]"),
            ("char(5)[]", "bpchar[]"),
            ("numeric(6,2)[]", "numeric[]"),
            ("integer[3]", "integer[]"),
            ("int4[][]", "int4[][]"),
            ("text ARRAY", "text[]"),
            ("text array[4]", "text[]"),
            ("  timestamp(6)   with   time   zone ", "timestamptz"),
        ];
        assert!(cases.len() >= 28);
        for (sql, want) in cases {
            let got = cast_name(sql);
            assert_eq!(got, *want, "{sql}");
            // No cast carries a length, precision or scale.
            assert!(!got.contains('('), "{sql} gave {got}");
        }
    }

    // covers: R-1212, R-1208
    #[test]
    fn a_key_spells_each_type_one_way() {
        for (cast, key) in [
            ("integer", "int4"),
            ("int", "int4"),
            ("INTEGER[]", "int4[]"),
            ("smallint", "int2"),
            ("bigint", "int8"),
            ("real", "float4"),
            ("double precision", "float8"),
            ("boolean", "bool"),
            ("pg_catalog.int8", "int8"),
            ("\"int8\"", "int8"),
            ("Text", "text"),
            ("public.citext", "citext"),
            ("citext[]", "citext[]"),
            ("\"char\"", "char"),
            ("ltree", "ltree"),
            ("\"Sch\".\"T\"", "\"Sch\".\"T\""),
        ] {
            assert_eq!(type_key(cast), key, "{cast}");
        }
        assert!(is_builtin("int4[]"));
        assert!(is_builtin("jsonb"));
        assert!(is_builtin("xml"));
        assert!(!is_builtin("citext"));
        assert!(!is_builtin("ltree[]"));
        assert!(!is_builtin("vector"));
        assert!(!is_builtin("public.int4"));
    }
}
