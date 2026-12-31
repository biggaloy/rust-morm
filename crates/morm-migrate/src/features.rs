//! What a model may use that `[migrations] min_postgres` can't run (R-0602):
//! a table of the functions and syntax Postgres 16, 17 and 18 added, each
//! found in a model's SQL text by its tokens, outside strings, quoted names
//! and comments.
//!
//! The table was made from the three releases' notes and by comparing each
//! version's `pg_proc`, `pg_operator`, `pg_cast`, `pg_collation`,
//! `pg_opclass` and keywords with the one before. What no text can tell,
//! such as a cast whose types only the server knows, or what a string
//! holds, is named in the README's notice on `min_postgres`.

use morm_core::manifest::Manifest;
use morm_core::meta::ConstraintKind;

/// How a [`Feature`] shows in a model's SQL text. A call is a name followed
/// by `(`, unqualified or qualified with `pg_catalog`: one qualified with
/// another schema is a function of the user's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matcher {
    /// A call of this function.
    Call(&'static str),
    /// A call of this function with this many arguments, for a function
    /// whose other forms are older, such as `random()`.
    CallArgs(&'static str, usize),
    /// [`Matcher::CallArgs`] where Postgres stores what it gives, an index,
    /// a generated column or an exclusion constraint, which takes only an
    /// `IMMUTABLE` function, as this one became.
    StoredCallArgs(&'static str, usize),
    /// A call of this function that holds one of these keywords between
    /// its own parentheses.
    CallHolds(&'static str, &'static [&'static str]),
    /// A call of this function whose last word is this keyword.
    CallEnds(&'static str, &'static str),
    /// A call of one of these functions with an argument given by name.
    NamedArgs(&'static [&'static str]),
    /// SQL/JSON's `json_object()`: with nothing, `RETURNING`, or a pair
    /// written `key : value` or `key VALUE value`. The older function takes
    /// one or two arrays.
    JsonObject,
    /// These keywords one after another.
    Words(&'static [&'static str]),
    /// This keyword, not followed by `(`.
    Bare(&'static str),
    /// `COLLATE` and this name.
    Collation(&'static str),
    /// `ENFORCED` after a `CHECK` or `FOREIGN KEY` constraint's own parts.
    Enforced,
    /// A number written with `_` between digits, or in hex, octal or
    /// binary (`0x`, `0o`, `0b`).
    NumberSyntax,
    /// `PERIOD` before a column inside a `FOREIGN KEY`'s column lists.
    ForeignKeyPeriod,
}

/// A function or syntax a model can use in a column's type or default, a
/// generated column, an index, a constraint or its storage settings, that
/// needs Postgres `needs` or later (R-0602), with a statement that runs on
/// that version and is refused on the one before, which a test runs on each
/// server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    /// What it is, as a refusal names it.
    pub name: &'static str,
    /// The oldest major version that runs it.
    pub needs: u32,
    /// How it's found.
    pub matcher: Matcher,
    /// A statement that uses it.
    pub probe: &'static str,
}

const fn f(name: &'static str, needs: u32, matcher: Matcher, probe: &'static str) -> Feature {
    Feature {
        name,
        needs,
        matcher,
        probe,
    }
}

/// The functions and syntax Postgres 16, 17 and 18 added that a model's
/// text can show (R-0602). A model with `min_postgres` below an entry's
/// version that uses it is refused.
pub const FEATURES: &[Feature] = &[
    // Postgres 16.
    f(
        "any_value()",
        16,
        Matcher::Call("any_value"),
        "SELECT any_value(x) FROM (VALUES (1)) v(x)",
    ),
    f(
        "IS JSON",
        16,
        Matcher::Words(&["is", "json"]),
        "SELECT '{}' IS JSON",
    ),
    f(
        "IS NOT JSON",
        16,
        Matcher::Words(&["is", "not", "json"]),
        "SELECT 'x' IS NOT JSON",
    ),
    f(
        "json_array()",
        16,
        Matcher::Call("json_array"),
        "SELECT json_array(1, 2)",
    ),
    f(
        "json_arrayagg()",
        16,
        Matcher::Call("json_arrayagg"),
        "SELECT json_arrayagg(x) FROM (VALUES (1)) v(x)",
    ),
    f(
        "json_objectagg()",
        16,
        Matcher::Call("json_objectagg"),
        "SELECT json_objectagg('k' VALUE x) FROM (VALUES (1)) v(x)",
    ),
    f(
        "random_normal()",
        16,
        Matcher::Call("random_normal"),
        "SELECT random_normal()",
    ),
    f(
        "array_sample()",
        16,
        Matcher::Call("array_sample"),
        "SELECT array_sample(ARRAY[1, 2, 3], 2)",
    ),
    f(
        "array_shuffle()",
        16,
        Matcher::Call("array_shuffle"),
        "SELECT array_shuffle(ARRAY[1, 2])",
    ),
    f(
        "date_add()",
        16,
        Matcher::Call("date_add"),
        "SELECT date_add('2024-01-01 00:00+00'::timestamptz, '1 day'::interval)",
    ),
    f(
        "date_subtract()",
        16,
        Matcher::Call("date_subtract"),
        "SELECT date_subtract('2024-01-01 00:00+00'::timestamptz, '1 day'::interval)",
    ),
    f(
        "pg_input_is_valid()",
        16,
        Matcher::Call("pg_input_is_valid"),
        "SELECT pg_input_is_valid('1', 'integer')",
    ),
    f(
        "pg_input_error_info()",
        16,
        Matcher::Call("pg_input_error_info"),
        "SELECT * FROM pg_input_error_info('x', 'integer')",
    ),
    f("erf()", 16, Matcher::Call("erf"), "SELECT erf(0.5)"),
    f("erfc()", 16, Matcher::Call("erfc"), "SELECT erfc(0.5)"),
    f(
        "SYSTEM_USER",
        16,
        Matcher::Bare("system_user"),
        "SELECT system_user",
    ),
    f(
        "numbers with _ or in hex, octal or binary",
        16,
        Matcher::NumberSyntax,
        "SELECT 1_000 + 0x1F",
    ),
    f(
        "json_agg_strict()",
        16,
        Matcher::Call("json_agg_strict"),
        "SELECT json_agg_strict(1)",
    ),
    f(
        "jsonb_agg_strict()",
        16,
        Matcher::Call("jsonb_agg_strict"),
        "SELECT jsonb_agg_strict(1)",
    ),
    f(
        "json_object_agg_strict()",
        16,
        Matcher::Call("json_object_agg_strict"),
        "SELECT json_object_agg_strict(1, 2)",
    ),
    f(
        "json_object_agg_unique()",
        16,
        Matcher::Call("json_object_agg_unique"),
        "SELECT json_object_agg_unique(1, 2)",
    ),
    f(
        "json_object_agg_unique_strict()",
        16,
        Matcher::Call("json_object_agg_unique_strict"),
        "SELECT json_object_agg_unique_strict(1, 2)",
    ),
    f(
        "jsonb_object_agg_strict()",
        16,
        Matcher::Call("jsonb_object_agg_strict"),
        "SELECT jsonb_object_agg_strict(1, 2)",
    ),
    f(
        "jsonb_object_agg_unique()",
        16,
        Matcher::Call("jsonb_object_agg_unique"),
        "SELECT jsonb_object_agg_unique(1, 2)",
    ),
    f(
        "jsonb_object_agg_unique_strict()",
        16,
        Matcher::Call("jsonb_object_agg_unique_strict"),
        "SELECT jsonb_object_agg_unique_strict(1, 2)",
    ),
    f(
        "json_object() with no arguments, or with KEY : VALUE pairs",
        16,
        Matcher::JsonObject,
        "SELECT json_object('a': 1, 'b' VALUE 2)",
    ),
    f(
        "XMLSERIALIZE(... INDENT)",
        16,
        Matcher::CallEnds("xmlserialize", "indent"),
        "SELECT xmlserialize(CONTENT '<a/>' AS text INDENT)",
    ),
    f(
        "date_trunc() with a time zone, in an index or a generated column",
        16,
        Matcher::StoredCallArgs("date_trunc", 3),
        "CREATE TEMP TABLE morm_f16_dt (a timestamptz); \
         CREATE INDEX ON morm_f16_dt (date_trunc('day', a, 'UTC'))",
    ),
    f(
        "the collation unicode",
        16,
        Matcher::Collation("unicode"),
        "CREATE TEMP TABLE morm_f16_cu (a text COLLATE \"unicode\")",
    ),
    // Postgres 17.
    f(
        "json_value()",
        17,
        Matcher::Call("json_value"),
        "SELECT json_value('{\"a\": 1}', '$.a')",
    ),
    f(
        "json_query()",
        17,
        Matcher::Call("json_query"),
        "SELECT json_query('{\"a\": [1]}', '$.a')",
    ),
    f(
        "json_exists()",
        17,
        Matcher::Call("json_exists"),
        "SELECT json_exists('{\"a\": 1}', '$.a')",
    ),
    f(
        "json_table()",
        17,
        Matcher::Call("json_table"),
        "SELECT * FROM json_table('[1]', '$[*]' COLUMNS (x int PATH '$'))",
    ),
    f(
        "json_scalar()",
        17,
        Matcher::Call("json_scalar"),
        "SELECT json_scalar(1)",
    ),
    f(
        "json_serialize()",
        17,
        Matcher::Call("json_serialize"),
        "SELECT json_serialize('{\"a\": 1}')",
    ),
    f(
        "uuid_extract_timestamp()",
        17,
        Matcher::Call("uuid_extract_timestamp"),
        "SELECT uuid_extract_timestamp('017f22e2-79b0-7cc3-98c4-dc0c0c07398f')",
    ),
    f(
        "uuid_extract_version()",
        17,
        Matcher::Call("uuid_extract_version"),
        "SELECT uuid_extract_version('017f22e2-79b0-7cc3-98c4-dc0c0c07398f')",
    ),
    f("to_bin()", 17, Matcher::Call("to_bin"), "SELECT to_bin(5)"),
    f("to_oct()", 17, Matcher::Call("to_oct"), "SELECT to_oct(8)"),
    f(
        "random(min, max)",
        17,
        Matcher::CallArgs("random", 2),
        "SELECT random(1, 10)",
    ),
    f(
        "unicode_assigned()",
        17,
        Matcher::Call("unicode_assigned"),
        "SELECT unicode_assigned('a')",
    ),
    f(
        "to_regtypemod()",
        17,
        Matcher::Call("to_regtypemod"),
        "SELECT to_regtypemod('varchar(3)')",
    ),
    f(
        "pg_basetype()",
        17,
        Matcher::Call("pg_basetype"),
        "SELECT pg_basetype('int4'::regtype)",
    ),
    f(
        "AT LOCAL",
        17,
        Matcher::Words(&["at", "local"]),
        "SELECT now() AT LOCAL",
    ),
    f(
        "json() with WITH UNIQUE or FORMAT JSON",
        17,
        Matcher::CallHolds("json", &["unique", "format"]),
        "SELECT json('{}' WITH UNIQUE KEYS)",
    ),
    f(
        "jsonb_populate_record_valid()",
        17,
        Matcher::Call("jsonb_populate_record_valid"),
        "SELECT jsonb_populate_record_valid(NULL::pg_catalog.pg_class, '{}')",
    ),
    f(
        "xmltext()",
        17,
        Matcher::Call("xmltext"),
        "SELECT xmltext('a')",
    ),
    f(
        "timezone() with one argument",
        17,
        Matcher::CallArgs("timezone", 1),
        "SELECT timezone(now())",
    ),
    f(
        "unicode_version()",
        17,
        Matcher::Call("unicode_version"),
        "SELECT unicode_version()",
    ),
    f(
        "icu_unicode_version()",
        17,
        Matcher::Call("icu_unicode_version"),
        "SELECT icu_unicode_version()",
    ),
    f(
        "pg_column_toast_chunk_id()",
        17,
        Matcher::Call("pg_column_toast_chunk_id"),
        "SELECT pg_column_toast_chunk_id('a'::text)",
    ),
    f(
        "the collation pg_c_utf8",
        17,
        Matcher::Collation("pg_c_utf8"),
        "CREATE TEMP TABLE morm_f17_cc (a text COLLATE pg_c_utf8)",
    ),
    // Postgres 18.
    f("uuidv7()", 18, Matcher::Call("uuidv7"), "SELECT uuidv7()"),
    f("uuidv4()", 18, Matcher::Call("uuidv4"), "SELECT uuidv4()"),
    f(
        "casefold()",
        18,
        Matcher::Call("casefold"),
        "SELECT casefold('A')",
    ),
    f(
        "array_sort()",
        18,
        Matcher::Call("array_sort"),
        "SELECT array_sort(ARRAY[2, 1])",
    ),
    f(
        "array_reverse()",
        18,
        Matcher::Call("array_reverse"),
        "SELECT array_reverse(ARRAY[1, 2])",
    ),
    f(
        "crc32()",
        18,
        Matcher::Call("crc32"),
        "SELECT crc32('a'::bytea)",
    ),
    f(
        "crc32c()",
        18,
        Matcher::Call("crc32c"),
        "SELECT crc32c('a'::bytea)",
    ),
    f("gamma()", 18, Matcher::Call("gamma"), "SELECT gamma(0.5)"),
    f(
        "lgamma()",
        18,
        Matcher::Call("lgamma"),
        "SELECT lgamma(0.5)",
    ),
    f(
        "NOT ENFORCED",
        18,
        Matcher::Words(&["not", "enforced"]),
        "CREATE TEMP TABLE morm_f18_ne (a int, CHECK (a > 0) NOT ENFORCED)",
    ),
    f(
        "WITHOUT OVERLAPS",
        18,
        Matcher::Words(&["without", "overlaps"]),
        "CREATE TEMP TABLE morm_f18_wo (k int4range, r int4range, UNIQUE (k, r WITHOUT OVERLAPS))",
    ),
    f(
        "PERIOD in a foreign key",
        18,
        Matcher::ForeignKeyPeriod,
        "CREATE TEMP TABLE morm_f18_p (k int4range, r int4range, PRIMARY KEY (k, r WITHOUT OVERLAPS)); \
         CREATE TEMP TABLE morm_f18_c (k int4range, r int4range, \
         FOREIGN KEY (k, PERIOD r) REFERENCES morm_f18_p (k, PERIOD r))",
    ),
    f(
        "json_strip_nulls() with two arguments",
        18,
        Matcher::CallArgs("json_strip_nulls", 2),
        "SELECT json_strip_nulls('[null]', true)",
    ),
    f(
        "jsonb_strip_nulls() with two arguments",
        18,
        Matcher::CallArgs("jsonb_strip_nulls", 2),
        "SELECT jsonb_strip_nulls('[null]', true)",
    ),
    f(
        "a regexp function's named arguments",
        18,
        Matcher::NamedArgs(&[
            "regexp_count",
            "regexp_instr",
            "regexp_like",
            "regexp_match",
            "regexp_matches",
            "regexp_replace",
            "regexp_split_to_array",
            "regexp_split_to_table",
            "regexp_substr",
        ]),
        "SELECT regexp_like(string => 'a', pattern => 'a')",
    ),
    f(
        "the collation pg_unicode_fast",
        18,
        Matcher::Collation("pg_unicode_fast"),
        "CREATE TEMP TABLE morm_f18_cf (a text COLLATE pg_unicode_fast)",
    ),
    f(
        "ENFORCED",
        18,
        Matcher::Enforced,
        "CREATE TEMP TABLE morm_f18_en (a int, CHECK (a > 0) ENFORCED)",
    ),
    f(
        "the storage setting autovacuum_vacuum_max_threshold",
        18,
        Matcher::Bare("autovacuum_vacuum_max_threshold"),
        "CREATE TEMP TABLE morm_f18_mt (a int) WITH (autovacuum_vacuum_max_threshold = 5)",
    ),
    f(
        "the storage setting vacuum_max_eager_freeze_failure_rate",
        18,
        Matcher::Bare("vacuum_max_eager_freeze_failure_rate"),
        "CREATE TEMP TABLE morm_f18_ef (a int) WITH (vacuum_max_eager_freeze_failure_rate = 0.1)",
    ),
];

/// What those releases added that a model's text can't show, since the same
/// text is right on an older version for another value or type: each named
/// in the README's notice on `min_postgres`, with the version it needs and
/// a statement that uses it, which the same test runs on each server.
pub const UNTOLD: &[(&str, u32, &str)] = &[
    (
        "a number with `_`, or in hex, octal or binary, in a string cast to a number",
        16,
        "SELECT '1_000'::integer + '0x1F'::integer",
    ),
    (
        "such a number inside a `jsonpath`",
        16,
        "SELECT '$ ? (@ > 0x1F)'::jsonpath",
    ),
    (
        "`'+infinity'` as a date or timestamp",
        16,
        "SELECT '+infinity'::date",
    ),
    (
        "the unit `B` in `pg_size_bytes()`",
        16,
        "SELECT pg_size_bytes('1 B')",
    ),
    (
        "an OID given to a `to_reg...()` function",
        16,
        "SELECT to_regtype('23')",
    ),
    (
        "`jsonpath` methods such as `.bigint()`, `.date()` and `.string()`",
        17,
        "SELECT '$.a.bigint()'::jsonpath",
    ),
    (
        "`'infinity'` as an `interval`",
        17,
        "SELECT 'infinity'::interval",
    ),
    (
        "`TZ` and `OF` in `to_timestamp()`'s format",
        17,
        "SELECT to_timestamp('2024 +01', 'YYYY OF')",
    ),
    ("`json()` of a `bytea`", 17, "SELECT json('{}'::bytea)"),
    (
        "casts between `bytea` and the integer types",
        18,
        "SELECT 1::integer::bytea",
    ),
    ("`reverse()` of a `bytea`", 18, "SELECT reverse('a'::bytea)"),
    (
        "`RN` in `to_number()`'s format",
        18,
        "SELECT to_number('XIV', 'RN')",
    ),
    (
        "`extract(week from ..)` of an `interval`",
        18,
        "SELECT extract(week FROM '20 days'::interval)",
    ),
    (
        "a `jsonb` null cast to a number or `boolean`",
        18,
        "SELECT 'null'::jsonb::integer",
    ),
    (
        "`LIKE` and `position()` with a nondeterministic collation",
        18,
        "CREATE COLLATION morm_nd (provider = icu, locale = 'und', deterministic = false); \
         SELECT 'a'::text COLLATE morm_nd LIKE 'a'",
    ),
];

/// A token of SQL text, as [`tokens`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    /// A name or keyword, lower-cased.
    Word(String),
    /// A quoted name, as it reads.
    Quoted(String),
    /// A number, as written.
    Number(String),
    /// `(`.
    Open,
    /// `)`.
    Close,
    /// `[`.
    OpenBracket,
    /// `]`.
    CloseBracket,
    /// `,`.
    Comma,
    /// `.`.
    Dot,
    /// `:` on its own.
    Colon,
    /// `=>` or `:=`, which names a call's argument.
    Named,
    /// `;`.
    Semi,
    /// Anything else, a string or a sign.
    Other,
}

/// `sql`'s tokens, with each string (`E''` ones too) and dollar quote one
/// [`Token::Other`], and each comment nothing.
pub fn tokens(sql: &str) -> Vec<Token> {
    let b = sql.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80;
    while i < b.len() {
        match b[i] {
            b'\'' | b'"' => {
                let q = b[i];
                // An `E'...'` string takes backslash escapes.
                let escapes = q == b'\''
                    && matches!(out.last(), Some(Token::Word(w)) if w == "e")
                    && i > 0
                    && (b[i - 1] == b'e' || b[i - 1] == b'E');
                if escapes {
                    out.pop();
                }
                i += 1;
                let start = i;
                while i < b.len() {
                    if escapes && b[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if b[i] == q {
                        if b.get(i + 1) == Some(&q) {
                            i += 2;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
                out.push(if q == b'"' {
                    let name = sql.get(start..i.min(b.len())).unwrap_or_default();
                    Token::Quoted(name.replace("\"\"", "\""))
                } else {
                    Token::Other
                });
                i += 1;
            }
            b'$' => {
                // `$tag$ ... $tag$`, or `$n`.
                let mut j = i + 1;
                while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                    j += 1;
                }
                if b.get(j) == Some(&b'$') && !b[i + 1..j].first().is_some_and(u8::is_ascii_digit) {
                    let tag = &sql[i..=j];
                    match sql[j + 1..].find(tag) {
                        Some(end) => i = j + 1 + end + tag.len(),
                        None => i = b.len(),
                    }
                } else {
                    i = j;
                }
                out.push(Token::Other);
            }
            b'-' if b.get(i + 1) == Some(&b'-') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let mut depth = 0;
                while i < b.len() {
                    if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                        depth += 1;
                        i += 2;
                    } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            c if c.is_ascii_digit()
                || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) =>
            {
                let start = i;
                while i < b.len()
                    && (b[i].is_ascii_alphanumeric()
                        || b[i] == b'_'
                        || b[i] == b'.'
                        || ((b[i] == b'+' || b[i] == b'-')
                            && matches!(b[i - 1], b'e' | b'E')
                            && !sql[start..i].starts_with("0x")))
                {
                    i += 1;
                }
                out.push(Token::Number(sql[start..i].to_owned()));
            }
            c if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 => {
                let start = i;
                while i < b.len() && word(b[i]) {
                    i += 1;
                }
                out.push(Token::Word(sql[start..i].to_ascii_lowercase()));
            }
            b'(' => {
                out.push(Token::Open);
                i += 1;
            }
            b';' => {
                out.push(Token::Semi);
                i += 1;
            }
            b')' | b'[' | b']' | b',' | b'.' => {
                out.push(match b[i] {
                    b')' => Token::Close,
                    b'[' => Token::OpenBracket,
                    b']' => Token::CloseBracket,
                    b',' => Token::Comma,
                    _ => Token::Dot,
                });
                i += 1;
            }
            b':' | b'=' => {
                let (token, len) = match (b[i], b.get(i + 1)) {
                    (b':', Some(b'=')) | (b'=', Some(b'>')) => (Token::Named, 2),
                    (b':', Some(b':')) => (Token::Other, 2),
                    (b':', _) => (Token::Colon, 1),
                    _ => (Token::Other, 1),
                };
                out.push(token);
                i += len;
            }
            c if c.is_ascii_whitespace() => i += 1,
            _ => {
                out.push(Token::Other);
                i += 1;
            }
        }
    }
    out
}

/// The calls Postgres's grammar has of its own, by keyword: never a quoted
/// or a qualified name.
const GRAMMAR_CALLS: [&str; 12] = [
    "json",
    "json_array",
    "json_arrayagg",
    "json_exists",
    "json_object",
    "json_objectagg",
    "json_query",
    "json_scalar",
    "json_serialize",
    "json_table",
    "json_value",
    "xmlserialize",
];

/// `sql`'s tokens, with what a [`Matcher`] asks of them.
struct Text(Vec<Token>);

impl Text {
    fn word(&self, i: usize) -> Option<&str> {
        match self.0.get(i) {
            Some(Token::Word(w)) => Some(w),
            _ => None,
        }
    }

    fn name(&self, i: usize) -> Option<&str> {
        match self.0.get(i) {
            Some(Token::Word(w) | Token::Quoted(w)) => Some(w),
            _ => None,
        }
    }

    /// Whether the name at `i` is Postgres's own by how it's qualified: not
    /// at all, or with `pg_catalog`.
    fn postgres_own(&self, i: usize) -> bool {
        match i.checked_sub(1).and_then(|p| self.0.get(p)) {
            Some(Token::Dot) => {
                i >= 2
                    && self.name(i - 2) == Some("pg_catalog")
                    && (i < 3 || self.0[i - 3] != Token::Dot)
            }
            _ => true,
        }
    }

    /// Whether `name` is called at `i`.
    fn call(&self, i: usize, name: &str) -> bool {
        self.0.get(i + 1) == Some(&Token::Open)
            && if GRAMMAR_CALLS.contains(&name) {
                self.word(i) == Some(name)
                    && !matches!(i.checked_sub(1).map(|p| &self.0[p]), Some(Token::Dot))
            } else {
                self.name(i) == Some(name) && self.postgres_own(i)
            }
    }

    /// What the call at `i` holds between its own parentheses, outside any
    /// inside them.
    fn inside(&self, i: usize) -> Vec<&Token> {
        let mut depth = 0usize;
        let mut out = Vec::new();
        for t in self.0.iter().skip(i + 1) {
            if matches!(t, Token::Close | Token::CloseBracket) {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            if depth == 1 {
                out.push(t);
            }
            if matches!(t, Token::Open | Token::OpenBracket) {
                depth += 1;
            }
        }
        out
    }

    /// How many arguments the call at `i` has.
    fn args(&self, i: usize) -> usize {
        let inside = self.inside(i);
        if inside.is_empty() {
            return 0;
        }
        1 + inside.iter().filter(|t| ***t == Token::Comma).count()
    }

    fn holds(&self, i: usize, words: &[&str]) -> bool {
        self.inside(i)
            .iter()
            .any(|t| matches!(t, Token::Word(w) if words.contains(&w.as_str())))
    }

    /// How many parentheses are open before `i`.
    fn depth(&self, i: usize) -> i32 {
        self.0[..i].iter().fold(0, |d, t| match t {
            Token::Open => d + 1,
            Token::Close => d - 1,
            _ => d,
        })
    }

    /// Whether `i` is the `ENFORCED` of a constraint: beside its `CHECK` or
    /// `REFERENCES`, not inside its parentheses, and no table's name.
    fn enforced(&self, i: usize) -> bool {
        self.word(i) == Some("enforced")
            && i > 0
            && self.0.get(i + 1) != Some(&Token::Open)
            && self.0[i - 1] != Token::Dot
            && !matches!(self.word(i - 1), Some("references" | "not"))
            && (0..i).any(|k| {
                let starts = match self.word(k) {
                    Some("check") => self.0[k + 1] == Token::Open,
                    Some("references") => true,
                    _ => false,
                };
                starts && self.depth(k) == self.depth(i)
            })
    }

    fn matches(&self, i: usize, matcher: Matcher, stored: bool) -> bool {
        match matcher {
            Matcher::Call(name) => self.call(i, name),
            Matcher::CallArgs(name, n) => self.call(i, name) && self.args(i) == n,
            Matcher::StoredCallArgs(name, n) => stored && self.call(i, name) && self.args(i) == n,
            Matcher::CallHolds(name, words) => self.call(i, name) && self.holds(i, words),
            Matcher::CallEnds(name, word) => {
                self.call(i, name)
                    && matches!(self.inside(i).as_slice(),
                        [.., before, Token::Word(w)] if w == word
                            && !matches!(before, Token::Word(b) if b == "content" || b == "document" || b == "as"))
            }
            Matcher::NamedArgs(names) => {
                names.iter().any(|n| self.call(i, n)) && self.inside(i).contains(&&Token::Named)
            }
            Matcher::JsonObject => {
                self.call(i, "json_object")
                    && (self.args(i) == 0
                        || self.holds(i, &["value", "returning"])
                        || self.inside(i).contains(&&Token::Colon))
            }
            Matcher::Words(ws) => ws
                .iter()
                .enumerate()
                .all(|(k, w)| self.word(i + k) == Some(w)),
            Matcher::Bare(name) => {
                self.word(i) == Some(name) && self.0.get(i + 1) != Some(&Token::Open)
            }
            Matcher::Collation(name) => {
                self.word(i) == Some("collate")
                    && match self.0.get(i + 2) {
                        Some(Token::Dot) => {
                            self.name(i + 1) == Some("pg_catalog") && self.name(i + 3) == Some(name)
                        }
                        _ => self.name(i + 1) == Some(name),
                    }
            }
            Matcher::Enforced => self.enforced(i),
            Matcher::NumberSyntax => matches!(&self.0[i], Token::Number(n)
                if n.contains('_')
                    || ["0x", "0o", "0b", "0X", "0O", "0B"].iter().any(|p| n.starts_with(p))),
            Matcher::ForeignKeyPeriod => {
                let foreign = (0..self.0.len()).any(|k| {
                    self.word(k) == Some("references")
                        || self.word(k) == Some("foreign") && self.word(k + 1) == Some("key")
                });
                foreign
                    && self.word(i) == Some("period")
                    && self.name(i + 1).is_some()
                    && matches!(
                        i.checked_sub(1).map(|p| &self.0[p]),
                        Some(Token::Open | Token::Comma)
                    )
            }
        }
    }
}

/// The entries of [`FEATURES`] `sql` uses; `stored` where Postgres stores
/// what it gives, an index, a generated column or an exclusion constraint.
pub fn features(sql: &str, stored: bool) -> Vec<&'static Feature> {
    let text = Text(tokens(sql));
    FEATURES
        .iter()
        .filter(|f| (0..text.0.len()).any(|i| text.matches(i, f.matcher, stored)))
        .collect()
}

/// R-0602's refusals for `manifest` under `min_postgres`, each naming the
/// model, the field or object, the function or syntax and the version it
/// needs.
pub fn feature_refusals(manifest: &Manifest, min_postgres: u32) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |model: &str, what: &str, sql: &str, stored: bool| {
        for f in features(sql, stored) {
            if min_postgres < f.needs {
                let own = if matches!(f.matcher, Matcher::Call(n) if !GRAMMAR_CALLS.contains(&n)) {
                    "; if it's a function of your own, write its schema before its name"
                } else {
                    ""
                };
                out.push(format!(
                    "{model}.{what} uses {}, which needs Postgres {}, and [migrations] \
                     min_postgres is {min_postgres}: raise min_postgres, or don't use it{own}",
                    f.name, f.needs
                ));
            }
        }
    };
    for m in &manifest.models {
        let name = &m.rust_name;
        for c in &m.columns {
            check(name, &c.field, &c.sql_type, false);
            if let Some(d) = &c.default {
                check(name, &c.field, d, false);
            }
            if let Some(g) = &c.generated {
                check(name, &c.field, g, true);
            }
        }
        for i in &m.indexes {
            let what = format!("index {}", i.name);
            check(name, &what, &i.key, true);
            if let Some(p) = &i.predicate {
                check(name, &what, p, true);
            }
        }
        for c in &m.constraints {
            let stored = c.kind == ConstraintKind::Exclude;
            check(
                name,
                &format!("constraint {}", c.name),
                &c.definition,
                stored,
            );
        }
        if let Some(s) = &m.storage {
            check(name, "storage", s, false);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use morm_core::meta::{ColumnMeta, IndexMeta, ModelMeta};

    fn needs(sql: &str) -> Vec<(&'static str, u32)> {
        features(sql, true)
            .iter()
            .map(|f| (f.name, f.needs))
            .collect()
    }

    // covers: R-0602
    #[test]
    fn a_feature_min_postgres_cant_run_is_refused() {
        const COLS: &[ColumnMeta] = &[ColumnMeta {
            name: "id",
            field: "id",
            sql_type: "uuid",
            nullable: false,
            default: Some("uuidv7()"),
            identity: false,
            generated: None,
            was: &[],
            comment: None,
            labels: &[],
            secret: false,
            decimal: false,
        }];
        const IDX: &[IndexMeta] = &[];
        let meta = ModelMeta {
            rust_name: "Thing",
            schema: None,
            table: "thing",
            columns: COLS,
            primary_key: &["id"],
            indexes: IDX,
            constraints: &[],
            was: &[],
            comment: None,
            extensions: &[],
            storage: None,
        };
        let manifest = Manifest::new("/m", &[&meta], &[]);
        let found = feature_refusals(&manifest, 15);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("Thing.id uses uuidv7()"), "{found:?}");
        assert!(found[0].contains("needs Postgres 18"), "{found:?}");
        assert!(feature_refusals(&manifest, 18).is_empty());
    }

    // S32-10: each entry of the table is found in its own probe, and not in
    // a string, a quoted name, a comment or an older form.
    // covers: R-0602
    #[test]
    fn every_feature_is_found_in_its_probe_and_nowhere_else() {
        for f in FEATURES {
            assert!(
                features(f.probe, true).contains(&f),
                "{} isn't found in {:?}",
                f.name,
                f.probe
            );
        }
        for sql in [
            "'casefold(x)' || \"uuidv7\"",
            "-- casefold(x)\n/* IS JSON */ 1",
            "$q$ casefold(x) $q$",
            "E'it\\'s casefold(x)'",
            "random()",
            "1.5e-3 + 10",
            "period > 0",
            "json_object('{a,1}')",
            "json_object('{a}'::text[], '{b}'::text[])",
            "json('{}'::text)",
            "json_strip_nulls(coalesce(a, b))",
            "timezone('UTC', a)",
            "date_trunc('day', a)",
            "xmlserialize(content a as text)",
            "xmlserialize(content indent as text)",
            "a COLLATE \"C\"",
            "regexp_like(a, b) AND c = 1",
            "CHECK (enforced)",
            "enforced AND a",
            "FOREIGN KEY (a) REFERENCES enforced",
            // S32-27: a function of the user's own.
            "app.uuidv7()",
            "\"app\".\"uuidv7\"()",
            "app . casefold(x)",
            "app.random(1, 10)",
            "a COLLATE app.unicode",
        ] {
            assert!(features(sql, true).is_empty(), "{sql}: {:?}", needs(sql));
        }
        // S32-26's misses, and each form beside its older one.
        for (sql, version) in [
            ("random(-1, 1)", 17),
            ("random(\"lo\", 10)", 17),
            ("random((1), f(2, 3))", 17),
            ("pg_catalog.random(1, 10)", 17),
            ("pg_catalog.uuidv7()", 18),
            ("\"uuidv7\"()", 18),
            ("xmlserialize(DOCUMENT a AS text NO INDENT)", 16),
            ("jsonb_strip_nulls(ARRAY[a, b]::text::jsonb, true)", 18),
            ("json_object()", 16),
            ("json_object(RETURNING jsonb)", 16),
            ("json_object('a' VALUE 1)", 16),
            ("json_object('a': 1)", 16),
            ("json('{}' FORMAT JSON)", 17),
            ("regexp_count(string := a, pattern := 'x')", 18),
            ("a COLLATE pg_catalog.\"pg_c_utf8\"", 17),
            ("CHECK (a > 0) ENFORCED", 18),
            (
                "FOREIGN KEY (a, PERIOD \"b\") REFERENCES t (a, PERIOD b)",
                18,
            ),
            ("date_trunc('day', a, 'UTC')", 16),
        ] {
            let found = needs(sql);
            assert!(
                found.len() == 1 && found[0].1 == version,
                "{sql}: {found:?}"
            );
        }
        // What the README says can't be told isn't.
        for (what, _, probe) in UNTOLD {
            assert!(features(probe, true).is_empty(), "{what}: {probe}");
        }
        // Only where Postgres stores it does it need to be immutable.
        assert!(features("date_trunc('day', now(), 'UTC')", false).is_empty());
        assert_eq!(
            features("CHECK (a IS JSON) NOT ENFORCED", false)
                .iter()
                .map(|f| f.needs)
                .collect::<Vec<_>>(),
            [16, 18]
        );
    }
}
