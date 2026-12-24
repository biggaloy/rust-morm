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
//! in (`integer` and `int4` alike are `int4`), and [`is_known`] says whether
//! a type is one morm maps a Rust type to, which every field type's `SqlType` either
//! carries or refuses; a type that isn't a Postgres built-in, such as `ltree`
//! or a domain, is carried only by a type with a text form (R-1208), and
//! [`is_refused_built_in`] names the built-ins no text form sits on (S13-4);
//! [`is_one_type`] says whether a field's `sql` is one column type.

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
/// `float(p)` to `float8`; `serial` and `serial4`, `bigserial` and `serial8`,
/// and `smallserial` and `serial2`, bare or quoted in lower case, to `int4`,
/// `int8` and `int2`. Any other
/// name keeps its spelling, quoted parts and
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
        } else if at == 0 && rest.len() == 1 && (named(0, "serial") || named(0, "serial4")) {
            // `serial` and its kin name an integer type with a sequence, in
            // a table's column only; no cast can name them (step 06's
            // R-0137 writes `sql = "serial"` to match an existing table).
            // Quoted in lower case they're the same, as Postgres reads
            // them (S13-24); after `pg_catalog.` they're no type.
            Some("int4")
        } else if at == 0 && rest.len() == 1 && (named(0, "bigserial") || named(0, "serial8")) {
            Some("int8")
        } else if at == 0 && rest.len() == 1 && (named(0, "smallserial") || named(0, "serial2")) {
            Some("int2")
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
/// as `bool`), `citext` in any schema as `citext`, a built-in's array by
/// its `_` name as the element's (`_int4` as `int4[]`, [`array_element`]),
/// and an unquoted name in lowercase, so `Vec<i16>` carrying `int4[]` sits
/// on `integer[]`.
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
    } else if rest.len() == 3
        && rest[1].0 == Tok::Punct('.')
        && name_of(&rest[2].0).as_deref() == Some("_citext")
    {
        Some("_citext".to_owned())
    } else {
        None
    };
    finish(key, dims, trimmed)
}

fn finish(key: Option<String>, dims: usize, trimmed: &str) -> Cow<'_, str> {
    match key {
        Some(mut k) => {
            // A built-in's array by its `_` name is the element's array
            // (`_int4` is `int4[]`); Postgres has no array of one (`_int4[]`
            // is no type), so that is left as written.
            if dims == 0
                && let Some(e) = array_element(&k)
            {
                k = format!("{e}[]");
            }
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

/// The column types morm knows, by [`type_key`]: those its own `SqlType`
/// impls list in `CARRIES`. A field type's `SqlType` either carries one of
/// them or refuses it. A type that isn't a Postgres built-in ([`BUILT_IN`]),
/// such as `ltree`, `hstore`, pgvector's `vector` or a domain, is one morm
/// doesn't know, which only a type with a text form sits on, sent as `text`
/// cast to it (R-1208); so are the built-ins in [`TEXT_INPUT_EXACT`], such as
/// `xml`. Any other built-in, such as `name` or the one-byte `"char"`, sits
/// only on a type whose `CARRIES` lists it (S13-4). `citext` is known: the
/// string types carry it, and nothing else does.
const KNOWN: &[&str] = &[
    "bool",
    "int2",
    "int4",
    "int8",
    "numeric",
    "float4",
    "float8",
    "text",
    "varchar",
    "bpchar",
    "citext",
    "json",
    "jsonb",
    "bytea",
    "uuid",
    "date",
    "time",
    "timestamp",
    "timestamptz",
    "inet",
    "cidr",
    "int4range",
    "int8range",
    "numrange",
    "tsrange",
    "tstzrange",
    "daterange",
];

/// Whether `key`, from [`type_key`], is a column type morm knows ([`KNOWN`])
/// or an array of one.
pub fn is_known(key: &str) -> bool {
    KNOWN.contains(&element(key))
}

/// Postgres's own types, by [`type_key`]: every base, range, multirange and
/// pseudo-type in `pg_catalog` on Postgres 15 to 18 (a test on each checks
/// the server's list against this one, with [`CATALOG_ROW`]). Each one's
/// array, by Postgres's own name `_` and the element (`_tstzrange`), is
/// read as the element's array (S13-15).
const BUILT_IN: &[&str] = &[
    "aclitem",
    "any",
    "anyarray",
    "anycompatible",
    "anycompatiblearray",
    "anycompatiblemultirange",
    "anycompatiblenonarray",
    "anycompatiblerange",
    "anyelement",
    "anyenum",
    "anymultirange",
    "anynonarray",
    "anyrange",
    "bit",
    "bool",
    "box",
    "bpchar",
    "bytea",
    "char",
    "cid",
    "cidr",
    "circle",
    "cstring",
    "date",
    "datemultirange",
    "daterange",
    "event_trigger",
    "fdw_handler",
    "float4",
    "float8",
    "gtsvector",
    "index_am_handler",
    "inet",
    "int2",
    "int2vector",
    "int4",
    "int4multirange",
    "int4range",
    "int8",
    "int8multirange",
    "int8range",
    "internal",
    "interval",
    "json",
    "jsonb",
    "jsonpath",
    "language_handler",
    "line",
    "lseg",
    "macaddr",
    "macaddr8",
    "money",
    "name",
    "numeric",
    "nummultirange",
    "numrange",
    "oid",
    "oidvector",
    "path",
    "pg_brin_bloom_summary",
    "pg_brin_minmax_multi_summary",
    "pg_ddl_command",
    "pg_dependencies",
    "pg_lsn",
    "pg_mcv_list",
    "pg_ndistinct",
    "pg_node_tree",
    "pg_snapshot",
    "point",
    "polygon",
    "record",
    "refcursor",
    "regclass",
    "regcollation",
    "regconfig",
    "regdictionary",
    "regnamespace",
    "regoper",
    "regoperator",
    "regproc",
    "regprocedure",
    "regrole",
    "regtype",
    "table_am_handler",
    "text",
    "tid",
    "time",
    "timestamp",
    "timestamptz",
    "timetz",
    "trigger",
    "tsm_handler",
    "tsmultirange",
    "tsquery",
    "tsrange",
    "tstzmultirange",
    "tstzrange",
    "tsvector",
    "txid_snapshot",
    "unknown",
    "uuid",
    "varbit",
    "varchar",
    "void",
    "xid",
    "xid8",
    "xml",
];

/// The row types in `pg_catalog`, by [`type_key`]: one per system catalog
/// and system view on Postgres 15 to 18, such as `pg_class` and
/// `pg_roles`. Each is a column type (`CREATE TABLE t (c pg_namespace)`
/// works) whose text input coerces each attribute, cutting a `name` to 63
/// bytes with no error, so each is a built-in morm maps nothing to, refused
/// as the rest are (R-1208, S13-15).
const CATALOG_ROW: &[&str] = &[
    "pg_aggregate",
    "pg_aios",
    "pg_am",
    "pg_amop",
    "pg_amproc",
    "pg_attrdef",
    "pg_attribute",
    "pg_auth_members",
    "pg_authid",
    "pg_available_extension_versions",
    "pg_available_extensions",
    "pg_backend_memory_contexts",
    "pg_cast",
    "pg_class",
    "pg_collation",
    "pg_config",
    "pg_constraint",
    "pg_conversion",
    "pg_cursors",
    "pg_database",
    "pg_db_role_setting",
    "pg_default_acl",
    "pg_depend",
    "pg_description",
    "pg_enum",
    "pg_event_trigger",
    "pg_extension",
    "pg_file_settings",
    "pg_foreign_data_wrapper",
    "pg_foreign_server",
    "pg_foreign_table",
    "pg_group",
    "pg_hba_file_rules",
    "pg_ident_file_mappings",
    "pg_index",
    "pg_indexes",
    "pg_inherits",
    "pg_init_privs",
    "pg_language",
    "pg_largeobject",
    "pg_largeobject_metadata",
    "pg_locks",
    "pg_matviews",
    "pg_namespace",
    "pg_opclass",
    "pg_operator",
    "pg_opfamily",
    "pg_parameter_acl",
    "pg_partitioned_table",
    "pg_policies",
    "pg_policy",
    "pg_prepared_statements",
    "pg_prepared_xacts",
    "pg_proc",
    "pg_publication",
    "pg_publication_namespace",
    "pg_publication_rel",
    "pg_publication_tables",
    "pg_range",
    "pg_replication_origin",
    "pg_replication_origin_status",
    "pg_replication_slots",
    "pg_rewrite",
    "pg_roles",
    "pg_rules",
    "pg_seclabel",
    "pg_seclabels",
    "pg_sequence",
    "pg_sequences",
    "pg_settings",
    "pg_shadow",
    "pg_shdepend",
    "pg_shdescription",
    "pg_shmem_allocations",
    "pg_shmem_allocations_numa",
    "pg_shseclabel",
    "pg_stat_activity",
    "pg_stat_all_indexes",
    "pg_stat_all_tables",
    "pg_stat_archiver",
    "pg_stat_bgwriter",
    "pg_stat_checkpointer",
    "pg_stat_database",
    "pg_stat_database_conflicts",
    "pg_stat_gssapi",
    "pg_stat_io",
    "pg_stat_progress_analyze",
    "pg_stat_progress_basebackup",
    "pg_stat_progress_cluster",
    "pg_stat_progress_copy",
    "pg_stat_progress_create_index",
    "pg_stat_progress_vacuum",
    "pg_stat_recovery_prefetch",
    "pg_stat_replication",
    "pg_stat_replication_slots",
    "pg_stat_slru",
    "pg_stat_ssl",
    "pg_stat_subscription",
    "pg_stat_subscription_stats",
    "pg_stat_sys_indexes",
    "pg_stat_sys_tables",
    "pg_stat_user_functions",
    "pg_stat_user_indexes",
    "pg_stat_user_tables",
    "pg_stat_wal",
    "pg_stat_wal_receiver",
    "pg_stat_xact_all_tables",
    "pg_stat_xact_sys_tables",
    "pg_stat_xact_user_functions",
    "pg_stat_xact_user_tables",
    "pg_statio_all_indexes",
    "pg_statio_all_sequences",
    "pg_statio_all_tables",
    "pg_statio_sys_indexes",
    "pg_statio_sys_sequences",
    "pg_statio_sys_tables",
    "pg_statio_user_indexes",
    "pg_statio_user_sequences",
    "pg_statio_user_tables",
    "pg_statistic",
    "pg_statistic_ext",
    "pg_statistic_ext_data",
    "pg_stats",
    "pg_stats_ext",
    "pg_stats_ext_exprs",
    "pg_subscription",
    "pg_subscription_rel",
    "pg_tables",
    "pg_tablespace",
    "pg_timezone_abbrevs",
    "pg_timezone_names",
    "pg_transform",
    "pg_trigger",
    "pg_ts_config",
    "pg_ts_config_map",
    "pg_ts_dict",
    "pg_ts_parser",
    "pg_ts_template",
    "pg_type",
    "pg_user",
    "pg_user_mapping",
    "pg_user_mappings",
    "pg_views",
    "pg_wait_events",
];

/// The built-in types morm maps nothing to whose text input is proven, on
/// Postgres 15 to 18, to refuse a value it can't hold with an error, never
/// cutting or rounding it, so a type with a text form may sit on them as on
/// a type morm doesn't know (R-1208, S13-4): `xml` (malformed XML is
/// `2200N`, and the text is kept as given), `bit` and `varbit` (a bad digit
/// is `22P02`, a length that doesn't fit `22026` or `22001`), `macaddr` (too many or too
/// few digits is `22P02`) and `pg_lsn` (a half past 32 bits is `22P02`).
const TEXT_INPUT_EXACT: &[&str] = &["xml", "bit", "varbit", "macaddr", "pg_lsn"];

/// Whether `a` and `b` are the same text, in a `const fn`.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether `list` holds `name`, in a `const fn`.
const fn listed(list: &[&str], name: &str) -> bool {
    let mut i = 0;
    while i < list.len() {
        if same(list[i], name) {
            return true;
        }
        i += 1;
    }
    false
}

/// Whether `name`, a bare type name, is one of Postgres's own types
/// (`BUILT_IN` or `CATALOG_ROW`).
const fn built_in_name(name: &str) -> bool {
    listed(BUILT_IN, name) || listed(CATALOG_ROW, name)
}

/// The element of the array Postgres names `name`, `_` and the element's
/// `pg_catalog` name, for any of its own types (`_tstzrange` is
/// `tstzrange`'s, `_pg_class` `pg_class`'s) and for `citext` (`_citext`);
/// `None` for any other name, which is a type of its own (S9-16, S13-15).
/// `#[model]` reads a field's `sql` through it, so both places use one
/// list.
pub fn array_element(name: &str) -> Option<&str> {
    name.strip_prefix('_')
        .filter(|n| built_in_name(n) || *n == "citext")
}

/// The element of `key`, its array suffixes left out, with a built-in's
/// array by its `_` name read as that element ([`array_element`]), in a
/// `const fn`. It cuts only at ASCII bytes, so each part is UTF-8.
const fn element(key: &str) -> &str {
    let mut base = key.as_bytes();
    while base.len() >= 2 && base[base.len() - 2] == b'[' && base[base.len() - 1] == b']' {
        base = base.split_at(base.len() - 2).0;
    }
    let Ok(whole) = core::str::from_utf8(base) else {
        return key;
    };
    if !base.is_empty()
        && base[0] == b'_'
        && let Ok(rest) = core::str::from_utf8(base.split_at(1).1)
        && (built_in_name(rest) || same(rest, "citext"))
    {
        return rest;
    }
    whole
}

/// Whether `key`, from [`type_key`], is one of Postgres's own types
/// (`BUILT_IN`, or a system catalog's or view's row type, `CATALOG_ROW`) or
/// an array of one, by `[]` or by its `_` name. A schema-qualified name in
/// another schema, a quoted name in another case, and an extension's type
/// aren't. A `const fn`, so `#[derive(PgDomain)]` checks its base type with
/// it at compile time.
pub const fn is_built_in(key: &str) -> bool {
    built_in_name(element(key))
}

/// Whether `key` is a built-in type morm maps nothing to whose text input is
/// proven to refuse what it can't hold (`TEXT_INPUT_EXACT`), or an array of
/// one.
pub fn text_input_exact(key: &str) -> bool {
    TEXT_INPUT_EXACT.contains(&element(key))
}

/// Whether `key` is a built-in type morm maps nothing to and no type with a
/// text form may sit on, because its text input cuts or rounds some values
/// with no error, or isn't proven not to: `"char"`, `name`, `money`,
/// `interval`, `timetz` and the rest (R-1208, S13-4).
pub fn is_refused_built_in(key: &str) -> bool {
    !is_known(key) && is_built_in(key) && !text_input_exact(key)
}

/// Whether `sql` is one column type and nothing else, as `#[model]` takes a
/// field's `sql`: a name, schema-qualified or quoted, with an optional
/// parenthesised modifier, or one of the SQL standard's spellings
/// (`double precision`, `character varying(n)`, `timestamp(p) with time
/// zone`, `interval day to second`, ...), then any array suffix. A
/// constraint, a default or a collation after it (`text not null`, `text
/// collate "C"`) isn't part of a type, so it isn't one (S13-4).
pub fn is_one_type(sql: &str) -> bool {
    let Some(toks) = tokens(sql) else {
        return false;
    };
    let (end, _) = array_suffix(&toks);
    let b = &toks[..end];
    if b.is_empty() {
        return false;
    }
    // At `i`: nothing more, or one parenthesised modifier that ends it.
    let rest_ok =
        |i: usize| i == b.len() || (b[i].0 == Tok::Punct('(') && skip_parens(b, i) == b.len());
    // The unquoted keywords from `i`, in lowercase.
    let word = |i: usize| match b.get(i) {
        Some((Tok::Word(w), _, _)) => Some(w.to_ascii_lowercase()),
        _ => None,
    };
    let words_at = |i: usize, ws: &[&str]| {
        ws.iter()
            .enumerate()
            .all(|(k, w)| word(i + k).as_deref() == Some(*w))
    };
    // The SQL standard's spellings of several words.
    if words_at(0, &["double", "precision"]) {
        return b.len() == 2;
    }
    for form in [
        &["national", "character", "varying"][..],
        &["national", "char", "varying"],
        &["national", "character"],
        &["national", "char"],
        &["character", "varying"],
        &["char", "varying"],
        &["nchar", "varying"],
        &["bit", "varying"],
    ] {
        if words_at(0, form) {
            return rest_ok(form.len());
        }
    }
    if words_at(0, &["timestamp"]) || words_at(0, &["time"]) {
        let mut i = skip_parens(b, 1);
        if words_at(i, &["with", "time", "zone"]) || words_at(i, &["without", "time", "zone"]) {
            i += 3;
        }
        return i == b.len();
    }
    if words_at(0, &["interval"]) {
        let mut i = 1;
        for fields in [
            &["year", "to", "month"][..],
            &["day", "to", "hour"],
            &["day", "to", "minute"],
            &["day", "to", "second"],
            &["hour", "to", "minute"],
            &["hour", "to", "second"],
            &["minute", "to", "second"],
            &["year"],
            &["month"],
            &["day"],
            &["hour"],
            &["minute"],
            &["second"],
        ] {
            if words_at(1, fields) {
                i += fields.len();
                break;
            }
        }
        return rest_ok(i);
    }
    // A name, with up to two qualifiers before it, then a modifier.
    let name = |i: usize| matches!(b.get(i), Some((Tok::Word(_) | Tok::Quoted(_), _, _)));
    if !name(0) {
        return false;
    }
    let mut i = 1;
    for _ in 0..2 {
        if b.get(i).map(|t| &t.0) == Some(&Tok::Punct('.')) && name(i + 1) {
            i += 2;
        }
    }
    rest_ok(i)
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
            ("serial", "int4"),
            ("SERIAL4", "int4"),
            ("bigserial", "int8"),
            ("serial8", "int8"),
            ("smallserial", "int2"),
            ("serial2", "int2"),
            // S13-24: quoted in lower case, as Postgres reads them; in
            // capitals or after a schema they're no serial.
            ("\"serial\"", "int4"),
            ("\"serial4\"", "int4"),
            ("\"bigserial\"", "int8"),
            ("\"serial8\"", "int8"),
            ("\"smallserial\"", "int2"),
            ("\"serial2\"", "int2"),
            ("\"SERIAL\"", "\"SERIAL\""),
            ("pg_catalog.serial", "pg_catalog.serial"),
            ("public.serial", "public.serial"),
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
            // And each is one column type (S13-4).
            assert!(is_one_type(sql), "{sql}");
        }
    }

    // covers: R-1208, R-1212
    #[test]
    fn an_sql_is_one_type_and_a_built_in_morm_doesnt_map_is_refused() {
        // S13-4: anything after the type isn't part of it.
        for sql in [
            "text not null",
            "text collate \"C\"",
            "numeric(12,2) not null",
            "varchar(5) default 'a'",
            "int4 primary key",
            "vector(3) not null",
            "foo(1) bar",
            "a.b.c.d",
            "text,",
            "",
            "(3)",
            "\"unclosed",
            "timestamp with zone",
            "interval fortnight",
            "double precision(3)",
            "text[] not null",
        ] {
            assert!(!is_one_type(sql), "{sql}");
        }
        for sql in [
            "interval minute to second(2)",
            "TIME(3) WITH TIME ZONE",
            "db.public.ltree",
            "national char varying(3)[]",
            "nchar varying",
            "\"char\"[]",
        ] {
            assert!(is_one_type(sql), "{sql}");
        }
        // A built-in morm maps nothing to, whose text input cuts or rounds,
        // is refused; the proven ones and every non-built-in type aren't.
        let key = |sql: &str| type_key(&cast_name(sql)).into_owned();
        for sql in [
            "\"char\"",
            "pg_catalog.\"char\"",
            "name",
            "money",
            "interval",
            "interval day to second",
            "timetz",
            "time with time zone",
            "\"char\"[]",
            "point",
            "tsvector",
            "oid",
            "macaddr8",
            // S13-15: a built-in's array by its `_` name, and a system
            // catalog's or view's row type. (`_tstzrange` is `tstzrange[]`,
            // a type morm knows, which a field carries or refuses.)
            "_cid",
            "_xid",
            "_xid8",
            "_tsvector",
            "_point",
            "pg_catalog._money",
            "\"_name\"",
            "_record",
            "pg_class",
            "pg_namespace",
            "pg_roles",
            "pg_catalog.pg_class",
            "_pg_class",
            "pg_class[]",
        ] {
            assert!(is_refused_built_in(&key(sql)), "{sql}");
        }
        for sql in [
            "xml",
            "bit(8)",
            "varbit",
            "macaddr",
            "pg_lsn",
            "xml[]",
            "ltree",
            "public.name",
            "vector(3)",
            "\"Name\"",
            "citext",
            "text",
            "int4",
            "my_domain",
            "_xml",
            "_text",
            "_tstzrange_x",
            "_my_type",
            "public._cid",
            "\"_CID\"",
            "public.pg_class",
        ] {
            assert!(!is_refused_built_in(&key(sql)), "{sql}");
        }
        // The lists don't overlap: the proven ones are built in and unmapped.
        for t in TEXT_INPUT_EXACT {
            assert!(is_built_in(t) && !is_known(t), "{t}");
        }
        for t in KNOWN {
            assert!(is_built_in(t) || *t == "citext", "{t}");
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
            ("_int4", "int4[]"),
            ("pg_catalog._tstzrange", "tstzrange[]"),
            ("\"_cid\"", "cid[]"),
            ("_pg_class", "pg_class[]"),
            ("public._citext", "citext[]"),
            ("_my_type", "_my_type"),
            ("public._cid", "public._cid"),
            ("_int4[]", "_int4[]"),
        ] {
            assert_eq!(type_key(cast), key, "{cast}");
        }
        assert!(is_known("int4[]"));
        assert!(is_known("jsonb"));
        assert!(is_known("citext"));
        assert!(!is_known("xml"));
        assert!(!is_known("name"));
        assert!(!is_known("char"));
        assert!(is_known("_tstzrange"));
        assert!(!is_known("_cid"));

        assert!(!is_known("ltree[]"));
        assert!(!is_known("vector"));
        assert!(!is_known("public.int4"));
    }
}
