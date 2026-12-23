//! A column's `sql` type, read as Postgres's parser reads it, far enough to
//! know how Postgres changes a literal default on the way in (R-0775):
//! `numeric(p, s)` rounds a number to its scale, `char(n)` pads or cuts a
//! string to `n` characters, `varchar(n)` cuts one past `n`, `real` and
//! `double precision` round a number to their own float, and every type but
//! a few keeps a string only after reading it as a value of its own (`jsonb`
//! normalizes it, the one-byte `"char"` keeps its first byte, a domain
//! applies its base type's rules).
//!
//! Every spelling Postgres takes for these types is read, as Postgres 17.11
//! and 18.6 took them: the keywords (`numeric`, `decimal`, `dec`, `char`,
//! `character`, `nchar`, `national character`, `varchar`, `char varying`,
//! `real`, `float`, `double precision` and the rest), the names in
//! `pg_catalog` (`"numeric"`, `bpchar`, `varchar`, `text`, `json`, `float4`,
//! `float8`), quoted or not, with or without `pg_catalog.`, also quoted, and
//! in `U&"..."` form; `citext` in any schema; comments and any spacing
//! between the tokens; and each type modifier as an integer in any form
//! Postgres 16 and later take (`0x10`, `1_000`), negated with `-`, or as a
//! string constant (`'2'`, `E'2'`, `$$2$$`), which Postgres reads as an
//! integer (`float(p)` takes only an integer). A spelling of one of these
//! types whose modifiers, or what follows them, morm can't read is
//! [`Stores::Unread`], so the macro refuses a literal default on it rather
//! than miss a change.

/// What Postgres does to a literal default on its way into the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stores {
    /// `numeric(p, s)`, or `numeric(p)` with scale 0: a number is rounded to
    /// `s` digits after the point, or under a negative scale to a multiple of
    /// `10^-s`.
    Numeric(i64),
    /// `numeric` with no precision: a number is kept as written.
    NumericAny,
    /// `char(n)`, `n` 1 when bare: a string is padded with spaces to `n`
    /// characters, or cut to `n` when only spaces are past it.
    Char(i64),
    /// `varchar(n)`: a string is cut to `n` characters when only spaces are
    /// past it.
    Varchar(i64),
    /// `text`, `citext`, `json`, and `varchar` and `bpchar` with no length:
    /// a string is kept exactly as written.
    KeepsText,
    /// `real`, `float4`, or `float(1)` to `float(24)`: a number is rounded
    /// to the nearest `f32`.
    Float4,
    /// `double precision`, `float8`, `float`, or `float(25)` to
    /// `float(53)`: a number is rounded to the nearest `f64`.
    Float8,
    /// A spelling of one of the types above whose type modifiers, or what
    /// follows them, morm can't read.
    Unread(Family),
    /// Anything else: another type, such as `jsonb`, the one-byte `"char"`,
    /// `hstore` or a domain, or an array of any type.
    Other,
}

/// Which family a type of [`Stores::Unread`] is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    /// `numeric`.
    Numeric,
    /// `char`, `varchar`, `bpchar`, `text`, `citext` and `json`.
    Text,
    /// `real` and `double precision`.
    Float,
}

impl Stores {
    /// A column Postgres keeps a quoted literal in as written, once the
    /// `char(n)` and `varchar(n)` length check passes (S4-16).
    pub(crate) fn keeps_text(self) -> bool {
        matches!(
            self,
            Stores::KeepsText | Stores::Char(_) | Stores::Varchar(_)
        )
    }

    /// A text column, where a number must be written quoted (question 6).
    pub(crate) fn is_text(self) -> bool {
        self.keeps_text() || self == Stores::Unread(Family::Text)
    }

    /// A `numeric` column, where a number must be written bare (question
    /// 6).
    pub(crate) fn is_numeric(self) -> bool {
        matches!(
            self,
            Stores::Numeric(_) | Stores::NumericAny | Stores::Unread(Family::Numeric)
        )
    }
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
    match tokens(sql) {
        Some(toks) => stores_of(&toks),
        None => Stores::Other,
    }
}

/// [`stores`] of a type's tokens.
fn stores_of(toks: &[Tok]) -> Stores {
    let mut p = 0;
    let at = |i: usize| toks.get(i);
    let name = |i: usize| match at(i) {
        Some(Tok::Word(n) | Tok::Quoted(n)) => Some(n.as_str()),
        _ => None,
    };
    // What the name is, and whether it's a keyword spelling of char, whose
    // bare form is char(1).
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Numeric,
        Char {
            bare_is_one: bool,
        },
        Varchar,
        Keeps,
        Float4,
        Float8,
        /// The keyword `float`, whose precision picks the float.
        FloatP,
    }
    // A name Postgres finds in `pg_catalog`, quoted or not.
    let catalog = |n: &str| match n {
        "numeric" => Some(Kind::Numeric),
        "bpchar" => Some(Kind::Char { bare_is_one: false }),
        "varchar" => Some(Kind::Varchar),
        "text" | "json" => Some(Kind::Keeps),
        "float4" => Some(Kind::Float4),
        "float8" => Some(Kind::Float8),
        _ => None,
    };
    let kind = if name(0).is_some() && at(1) == Some(&Tok::Punct('.')) {
        p = 3;
        let found = match (name(0), name(2)) {
            // `citext` is an extension's, in whatever schema it was made in.
            (_, Some("citext")) => Some(Kind::Keeps),
            (Some("pg_catalog"), Some(n)) => catalog(n),
            _ => None,
        };
        let Some(kind) = found else {
            return Stores::Other;
        };
        kind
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
        let found = match at(0) {
            Some(Tok::Quoted(n)) => {
                p = 1;
                if n == "citext" {
                    Some(Kind::Keeps)
                } else {
                    catalog(n)
                }
            }
            Some(Tok::Word(w)) => {
                p = 1;
                match w.as_str() {
                    "decimal" | "dec" => Some(Kind::Numeric),
                    "citext" => Some(Kind::Keeps),
                    "real" => Some(Kind::Float4),
                    "float" => Some(Kind::FloatP),
                    "double" if word(1) == Some("precision") => {
                        p = 2;
                        Some(Kind::Float8)
                    }
                    "char" | "character" | "nchar" => Some(varying(1, &mut p)),
                    "national" if matches!(word(1), Some("char" | "character")) => {
                        Some(varying(2, &mut p))
                    }
                    n => catalog(n),
                }
            }
            _ => None,
        };
        let Some(kind) = found else {
            return Stores::Other;
        };
        kind
    };
    let family = match kind {
        Kind::Numeric => Family::Numeric,
        Kind::Float4 | Kind::Float8 | Kind::FloatP => Family::Float,
        _ => Family::Text,
    };
    // `float(p)` takes one integer, with no sign and not as a string: 1 to
    // 24 is `real`, 25 to 53 `double precision`, and Postgres refuses the
    // rest.
    let kind = if kind == Kind::FloatP {
        if at(p) == Some(&Tok::Punct('(')) {
            let bits = match (at(p + 1), at(p + 2)) {
                (Some(Tok::Int(bits)), Some(Tok::Punct(')'))) => *bits,
                _ => return Stores::Unread(family),
            };
            p += 3;
            match bits {
                1..=24 => Kind::Float4,
                25..=53 => Kind::Float8,
                _ => return Stores::Unread(family),
            }
        } else {
            Kind::Float8
        }
    } else {
        kind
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
        Some(Tok::Punct('[')) => return Stores::Other,
        Some(Tok::Word(w)) if w == "array" => return Stores::Other,
        Some(_) => return Stores::Unread(family),
    }
    match (kind, mods.as_slice()) {
        (Kind::Numeric, []) => Stores::NumericAny,
        (Kind::Numeric, [_]) => Stores::Numeric(0),
        (Kind::Numeric, [_, scale]) => Stores::Numeric(*scale),
        (Kind::Char { bare_is_one: true }, []) => Stores::Char(1),
        (Kind::Char { bare_is_one: false } | Kind::Varchar | Kind::Keeps, []) => Stores::KeepsText,
        (Kind::Char { .. }, [n]) => Stores::Char(*n),
        (Kind::Varchar, [n]) => Stores::Varchar(*n),
        (Kind::Float4, []) => Stores::Float4,
        (Kind::Float8, []) => Stores::Float8,
        _ => Stores::Unread(family),
    }
}

/// An integer column, as a field's `sql` names it (step 05): what R-0201's
/// check, the range CHECK (R-0190, R-0202) and the decoder read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntCol {
    /// `smallint`, `int2`.
    Int2,
    /// `integer`, `int`, `int4`.
    Int4,
    /// `bigint`, `int8`.
    Int8,
    /// `numeric(p)` or `numeric(p, 0)`: `whole` is `p`, the digits it holds.
    Numeric { whole: u32 },
    /// `numeric` with no precision.
    NumericAny,
    /// `numeric(p, s)` with `s > 0`, which stores fractions (S5-1).
    NumericScaled,
    /// `numeric(p, s)` with `s < 0`, which rounds an integer, or a `numeric`
    /// whose modifiers morm can't read.
    NumericRounds,
    /// `uuid`.
    Uuid,
    /// Any other type.
    Other,
}

impl IntCol {
    /// The tokens of the same column in `morm::__private::IntColumn`.
    pub(crate) fn tokens(self) -> proc_macro2::TokenStream {
        let path = quote::quote!(::morm::__private::IntColumn);
        match self {
            IntCol::Int2 => quote::quote!(#path::Int2),
            IntCol::Int4 => quote::quote!(#path::Int4),
            IntCol::Int8 => quote::quote!(#path::Int8),
            IntCol::Numeric { whole } => quote::quote!(#path::Numeric { whole: #whole }),
            IntCol::NumericAny => quote::quote!(#path::NumericAny),
            IntCol::NumericScaled => quote::quote!(#path::NumericScaled),
            IntCol::NumericRounds => quote::quote!(#path::NumericRounds),
            IntCol::Uuid => quote::quote!(#path::Uuid),
            IntCol::Other => quote::quote!(#path::Other),
        }
    }

    /// The decoder's column, `morm::__private::col`'s constant.
    pub(crate) fn code(self) -> proc_macro2::TokenStream {
        let name = match self {
            IntCol::Int2 => "INT2",
            IntCol::Int4 => "INT4",
            IntCol::Int8 => "INT8",
            IntCol::Numeric { .. }
            | IntCol::NumericAny
            | IntCol::NumericScaled
            | IntCol::NumericRounds => "NUMERIC",
            IntCol::Uuid => "UUID",
            IntCol::Other => "OWN",
        };
        let name = proc_macro2::Ident::new(name, proc_macro2::Span::call_site());
        quote::quote!(::morm::__private::col::#name)
    }

    /// One of the three types Postgres allows identity on (R-1131).
    pub(crate) fn takes_identity(self) -> bool {
        matches!(self, IntCol::Int2 | IntCol::Int4 | IntCol::Int8)
    }
}

/// The integer column `sql` names, and whether it's a list of it (`[]`, in
/// any of Postgres's spellings, or `array`). Every spelling Postgres 17.11
/// and 18.6 take: the keywords (`smallint`, `integer`, `int`, `bigint`,
/// `numeric`, `decimal`, `dec`), the names in `pg_catalog` (`int2`, `int4`,
/// `int8`, `numeric`, `uuid`), quoted or not, with or without
/// `pg_catalog.`, their arrays' own names (`_int2`, `_int4`, `_int8`,
/// `_numeric`, `_uuid`) as lists of them, and comments and spacing between
/// the tokens.
pub(crate) fn int_column(sql: &str) -> (IntCol, bool) {
    let Some(toks) = tokens(sql) else {
        return (IntCol::Other, false);
    };
    let at = |i: usize| toks.get(i);
    let catalog = |n: &str| match n {
        "int2" => Some(IntCol::Int2),
        "int4" => Some(IntCol::Int4),
        "int8" => Some(IntCol::Int8),
        "numeric" => Some(IntCol::NumericAny),
        "uuid" => Some(IntCol::Uuid),
        _ => None,
    };
    // A name in `pg_catalog`, or Postgres's own name for an array of one,
    // `_` and the element's name (`_int4` is `int4[]`), read through
    // morm-core's one list of built-ins as step 13's type check reads it
    // (S13-15, S13-18).
    let mut underscore = false;
    let mut named = |n: &str| {
        catalog(n).or_else(|| {
            let element = catalog(morm_core::cast::array_element(n)?)?;
            underscore = true;
            Some(element)
        })
    };
    let (found, mut p) = match (at(0), at(1), at(2)) {
        (
            Some(Tok::Word(s) | Tok::Quoted(s)),
            Some(Tok::Punct('.')),
            Some(Tok::Word(n) | Tok::Quoted(n)),
        ) if s == "pg_catalog" => (named(n), 3),
        (Some(Tok::Quoted(n)), _, _) => (
            match quoted_serial(n) {
                Some("int2") => Some(IntCol::Int2),
                Some("int4") => Some(IntCol::Int4),
                Some(_) => Some(IntCol::Int8),
                None => named(n),
            },
            1,
        ),
        (Some(Tok::Word(w)), _, _) => (
            match w.as_str() {
                "smallint" => Some(IntCol::Int2),
                "integer" | "int" => Some(IntCol::Int4),
                "bigint" => Some(IntCol::Int8),
                // The serial pseudo-types, for matching an existing table
                // (R-0136, R-0137): their columns are int2, int4 and int8.
                "smallserial" | "serial2" => Some(IntCol::Int2),
                "serial" | "serial4" => Some(IntCol::Int4),
                "bigserial" | "serial8" => Some(IntCol::Int8),
                "decimal" | "dec" => Some(IntCol::NumericAny),
                n => named(n),
            },
            1,
        ),
        _ => (None, 0),
    };
    let Some(mut col) = found else {
        return (IntCol::Other, false);
    };
    // A numeric's precision and scale.
    if col == IntCol::NumericAny && at(p) == Some(&Tok::Punct('(')) {
        let mut mods = Vec::new();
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
                return (IntCol::NumericRounds, false);
            };
            mods.push(value);
            p += 1;
            match at(p) {
                Some(Tok::Punct(',')) => p += 1,
                Some(Tok::Punct(')')) => {
                    p += 1;
                    break;
                }
                _ => return (IntCol::NumericRounds, false),
            }
        }
        col = match mods.as_slice() {
            [precision] => whole(*precision, 0),
            [precision, scale] => whole(*precision, *scale),
            _ => IntCol::NumericRounds,
        };
    }
    // `[]`, `[n]`, each as often as written, or `array` and `array[n]`.
    let mut list = underscore;
    loop {
        match (at(p), at(p + 1), at(p + 2)) {
            (Some(Tok::Punct('[')), Some(Tok::Punct(']')), _) => p += 2,
            (Some(Tok::Punct('[')), Some(Tok::Int(_)), Some(Tok::Punct(']'))) => p += 3,
            (Some(Tok::Word(w)), _, _) if w == "array" && !list => p += 1,
            _ => break,
        }
        list = true;
    }
    if p != toks.len() {
        return (IntCol::Other, false);
    }
    (col, list)
}

/// `numeric(precision, scale)` as an integer column: a scale above 0 stores
/// fractions (S5-1).
fn whole(precision: i64, scale: i64) -> IntCol {
    if scale < 0 || precision < 1 || scale > precision {
        return IntCol::NumericRounds;
    }
    if scale > 0 {
        return IntCol::NumericScaled;
    }
    u32::try_from(precision).map_or(IntCol::NumericRounds, |whole| IntCol::Numeric { whole })
}

/// A text column a `char` field may sit on (R-0199, S5-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextCol {
    /// `text`, or `varchar` with any length or none.
    Text,
    /// A one-character `bpchar`: `char`, `character`, `nchar` and `national
    /// character` bare or with length 1, and `bpchar(1)`.
    Bpchar1,
    /// Any other type: `bpchar` of another length or none, `citext`, the
    /// one-byte `"char"`, `json` and the rest.
    Other,
}

/// A type modifier list from `toks[*p]`, `(` integers or strings `,` `)`,
/// each as Postgres reads it into an integer; `Some(empty)` when there is
/// none, `None` when morm can't read it.
fn modifiers(toks: &[Tok], p: &mut usize) -> Option<Vec<i64>> {
    let at = |i: usize| toks.get(i);
    let mut mods = Vec::new();
    if at(*p) != Some(&Tok::Punct('(')) {
        return Some(mods);
    }
    *p += 1;
    loop {
        let mut negative = false;
        while at(*p) == Some(&Tok::Punct('-')) {
            negative = !negative;
            *p += 1;
        }
        let value = match at(*p) {
            Some(Tok::Int(v)) => Some(if negative { -v } else { *v }),
            Some(Tok::Str(s)) if !negative => string_int(s),
            _ => None,
        }?;
        mods.push(value);
        *p += 1;
        match at(*p) {
            Some(Tok::Punct(',')) => *p += 1,
            Some(Tok::Punct(')')) => {
                *p += 1;
                return Some(mods);
            }
            _ => return None,
        }
    }
}

/// Whether `toks[*p..]` is an array suffix, `[]`, `[n]` as often as written,
/// or `array` and `array[n]`, moving `*p` past it.
fn array_suffix(toks: &[Tok], p: &mut usize) -> bool {
    let at = |i: usize| toks.get(i);
    let mut list = false;
    loop {
        match (at(*p), at(*p + 1), at(*p + 2)) {
            (Some(Tok::Punct('[')), Some(Tok::Punct(']')), _) => *p += 2,
            (Some(Tok::Punct('[')), Some(Tok::Int(_)), Some(Tok::Punct(']'))) => *p += 3,
            (Some(Tok::Word(w)), _, _) if w == "array" && !list => *p += 1,
            _ => return list,
        }
        list = true;
    }
}

/// The text column `sql` names, for a `char` field, and whether it's a list
/// of it: every spelling of `text`, `varchar` and `bpchar` Postgres 17.11
/// and 18.6 take, as [`stores`] reads them, and an array of any.
pub(crate) fn text_column(sql: &str) -> (TextCol, bool) {
    let Some(toks) = tokens(sql) else {
        return (TextCol::Other, false);
    };
    let at = |i: usize| toks.get(i);
    let word = |i: usize| match at(i) {
        Some(Tok::Word(w)) => Some(w.as_str()),
        _ => None,
    };
    // What the name is: text or varchar, or bpchar, whose bare form is
    // unbounded, or a keyword spelling of char, whose bare form is char(1).
    #[derive(Clone, Copy, PartialEq)]
    enum Name {
        Text,
        Bpchar { bare_is_one: bool },
    }
    let catalog = |n: &str| match n {
        "text" | "varchar" => Some(Name::Text),
        "bpchar" => Some(Name::Bpchar { bare_is_one: false }),
        _ => None,
    };
    let keyword_char = |i: usize| -> (Option<Name>, usize) {
        if word(i) == Some("varying") {
            (Some(Name::Text), i + 1)
        } else {
            (Some(Name::Bpchar { bare_is_one: true }), i)
        }
    };
    let (found, mut p) = match (at(0), at(1), at(2)) {
        (
            Some(Tok::Word(s) | Tok::Quoted(s)),
            Some(Tok::Punct('.')),
            Some(Tok::Word(n) | Tok::Quoted(n)),
        ) if s == "pg_catalog" => (catalog(n), 3),
        (Some(Tok::Quoted(n)), _, _) => (catalog(n), 1),
        (Some(Tok::Word(w)), _, _) => match w.as_str() {
            "char" | "character" | "nchar" => keyword_char(1),
            "national" if matches!(word(1), Some("char" | "character")) => keyword_char(2),
            n => (catalog(n), 1),
        },
        _ => (None, 0),
    };
    let Some(name) = found else {
        return (TextCol::Other, false);
    };
    let Some(mods) = modifiers(&toks, &mut p) else {
        return (TextCol::Other, false);
    };
    let col = match (name, mods.as_slice()) {
        (Name::Text, []) => TextCol::Text,
        (Name::Text, [n]) if *n >= 1 => TextCol::Text,
        (Name::Bpchar { bare_is_one: true }, []) | (Name::Bpchar { .. }, [1]) => TextCol::Bpchar1,
        _ => TextCol::Other,
    };
    let list = array_suffix(&toks, &mut p);
    if p != toks.len() {
        return (TextCol::Other, false);
    }
    (col, list)
}

/// How a column `sql` names measures and compares text, for step 09's `len`
/// and `choices` on a text field (S9-2, S9-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextRules {
    /// `text`, or `varchar` with any length or none, in any spelling
    /// [`text_column`] reads: `char_length` and `=` read the text as the app
    /// does.
    Exact,
    /// `bpchar` in any spelling, any length or none: Postgres ignores
    /// trailing spaces in its length and comparisons, and pads the value.
    Pads,
    /// `citext`, in any schema: Postgres ignores case in its comparisons.
    Citext,
    /// Anything else: `json`, `jsonb`, a domain, a type morm doesn't know,
    /// a collation, or a spelling morm can't read.
    Other,
}

/// What `sql` is for a text rule: any spelling of `bpchar` or `citext` is
/// one whatever follows its name, an array of it included.
pub(crate) fn text_rules(sql: &str) -> TextRules {
    if text_column(sql) == (TextCol::Text, false) {
        return TextRules::Exact;
    }
    let Some(toks) = tokens(sql) else {
        return TextRules::Other;
    };
    let at = |i: usize| toks.get(i);
    let word = |i: usize| match at(i) {
        Some(Tok::Word(w)) => Some(w.as_str()),
        _ => None,
    };
    let keyword_char = |i: usize| {
        if word(i) == Some("varying") {
            TextRules::Other
        } else {
            TextRules::Pads
        }
    };
    match (at(0), at(1), at(2)) {
        (
            Some(Tok::Word(s) | Tok::Quoted(s)),
            Some(Tok::Punct('.')),
            Some(Tok::Word(n) | Tok::Quoted(n)),
        ) => match n.as_str() {
            "citext" => TextRules::Citext,
            "bpchar" if s == "pg_catalog" => TextRules::Pads,
            _ => TextRules::Other,
        },
        (Some(Tok::Quoted(n)), _, _) => match n.as_str() {
            "citext" => TextRules::Citext,
            "bpchar" => TextRules::Pads,
            _ => TextRules::Other,
        },
        (Some(Tok::Word(w)), _, _) => match w.as_str() {
            "citext" => TextRules::Citext,
            "bpchar" => TextRules::Pads,
            "char" | "character" | "nchar" => keyword_char(1),
            "national" if matches!(word(1), Some("char" | "character")) => keyword_char(2),
            _ => TextRules::Other,
        },
        _ => TextRules::Other,
    }
}

/// Whether `sql` is a number column a `db_check` `min` or `max` compares a
/// quoted bound with: an integer type, `numeric` or a float, in any spelling
/// [`int_column`] and [`stores`] read, and not a list (S9-3).
pub(crate) fn compares_numbers(sql: &str) -> bool {
    match int_column(sql) {
        (IntCol::Other | IntCol::Uuid, _) => {}
        (_, list) => return !list,
    }
    matches!(stores(sql), Stores::Float4 | Stores::Float8)
}

/// Whether `sql` is `bytea`, with or without `pg_catalog.`, quoted or not:
/// the column `ProductRef<'r>` borrows a `Vec<u8>` from as `&'r [u8]`, the
/// one column a `Vec<u8>` field gets no shape CHECK on (S5-16), and, with
/// an integer array, the only one it compiles on (S5-20, S5-21).
pub(crate) fn is_bytea(sql: &str) -> bool {
    let Some(toks) = tokens(sql) else {
        return false;
    };
    let bytea = |t: &Tok| matches!(t, Tok::Word(n) | Tok::Quoted(n) if n == "bytea");
    match toks.as_slice() {
        [name] => bytea(name),
        [Tok::Word(s) | Tok::Quoted(s), Tok::Punct('.'), name] => s == "pg_catalog" && bytea(name),
        _ => false,
    }
}

/// The name `sql` starts with, unquoted, and the token after it: a name
/// in `pg_catalog` qualified or not, quoted or not; `None` for one in
/// another schema or a spelling of more than one word.
fn catalog_name(toks: &[Tok]) -> Option<(&str, usize)> {
    match toks {
        [
            Tok::Word(s) | Tok::Quoted(s),
            Tok::Punct('.'),
            Tok::Word(n) | Tok::Quoted(n),
            ..,
        ] if s == "pg_catalog" => Some((n, 3)),
        [Tok::Quoted(n), ..] => Some((n, 1)),
        // An unquoted `char` is `bpchar`'s keyword, not the one-byte type.
        [Tok::Word(n), ..] if n != "char" => Some((n, 1)),
        _ => None,
    }
}

/// Why `sql` stores text otherwise than the app sends it, for a text's
/// `len` and `choices` (the open question of step 09's review 2): `jsonb`
/// normalizes it, the one-byte `"char"` keeps its first byte, `name` cuts
/// it to 63 bytes. `None` for any other type, and for a list of these.
pub(crate) fn rewrites_text(sql: &str) -> Option<&'static str> {
    let toks = tokens(sql)?;
    let (name, mut p) = catalog_name(&toks)?;
    let why = match name {
        "jsonb" => {
            "`jsonb` stores the text as JSON it rewrites (spacing, key order, repeated keys)"
        }
        "char" => "the one-byte `\"char\"` keeps only the text's first byte",
        "name" => "`name` cuts the text to 63 bytes",
        _ => return None,
    };
    (!array_suffix(&toks, &mut p)).then_some(why)
}

/// Whether a list default on `sql` is one the macro counts the elements of
/// for certain: an array of a built-in type that separates its elements
/// with commas (every one but `box`, which uses `;`), or no `sql`, where
/// the field's type picks one. A type morm doesn't know may pick its own
/// separator.
pub(crate) fn counts_list(sql: Option<&str>) -> bool {
    let Some(sql) = sql else {
        return true;
    };
    let Some(toks) = tokens(sql) else {
        return false;
    };
    let known = |n: &str| {
        matches!(
            n,
            "text"
                | "varchar"
                | "bpchar"
                | "char"
                | "character"
                | "nchar"
                | "national"
                | "citext"
                | "name"
                | "int2"
                | "int4"
                | "int8"
                | "smallint"
                | "integer"
                | "int"
                | "bigint"
                | "numeric"
                | "decimal"
                | "dec"
                | "real"
                | "float4"
                | "float8"
                | "float"
                | "double"
                | "bool"
                | "boolean"
                | "uuid"
                | "date"
                | "time"
                | "timetz"
                | "timestamp"
                | "timestamptz"
                | "interval"
                | "json"
                | "jsonb"
                | "bytea"
                | "inet"
                | "cidr"
                | "macaddr"
                | "macaddr8"
                | "money"
                | "oid"
                | "bit"
                | "varbit"
                | "xml"
        )
    };
    // `citext` in any schema; an unquoted `char` too, as `bpchar`.
    let name = match toks.as_slice() {
        [_, Tok::Punct('.'), Tok::Word(n) | Tok::Quoted(n), ..] if n == "citext" => Some("citext"),
        [Tok::Word(n), ..] if n == "char" => Some("char"),
        _ => catalog_name(&toks).map(|(n, _)| n),
    };
    // A list: `[]`, `[n]` or `array` after the name.
    let list = toks
        .iter()
        .any(|t| matches!(t, Tok::Word(w) if w == "array") || *t == Tok::Punct('['));
    list && name.is_some_and(known)
}

/// `toks` without a `COLLATE` clause at the end, `collate` and a name,
/// with its schema or not; `toks` as they are when there is none, or when
/// what follows `collate` isn't a name.
fn without_collate(toks: &[Tok]) -> &[Tok] {
    let Some(at) = toks
        .iter()
        .position(|t| matches!(t, Tok::Word(w) if w == "collate"))
    else {
        return toks;
    };
    let name = |t: &Tok| matches!(t, Tok::Word(_) | Tok::Quoted(_));
    match &toks[at + 1..] {
        [n] if name(n) => &toks[..at],
        [s, Tok::Punct('.'), n] if name(s) && name(n) => &toks[..at],
        _ => toks,
    }
}

/// The `n` of a `varchar(n)` column, in any spelling [`stores`] reads, with
/// a `COLLATE` clause after it or not (S9-11, S9-13).
pub(crate) fn varchar_length(sql: &str) -> Option<i64> {
    match stores_of(without_collate(&tokens(sql)?)) {
        Stores::Varchar(n) => Some(n),
        _ => None,
    }
}

/// A type as Postgres resolves it, whatever spelling names it: its name in
/// `pg_catalog` for a keyword spelling (`integer` is `int4`, `character
/// varying` is `varchar`, `double precision` and `float(53)` are `float8`,
/// a bare `char` is `bpchar(1)`), its type modifiers as Postgres reads them
/// (`numeric(5)` is `numeric(5,0)`), and whether it's a list (`[]`, `[n]`
/// or `array`, any number of times). A `COLLATE` clause after it is left
/// out: it changes how text compares, not what the column stores. Two
/// spellings are the same type when their `Canon`s are equal (S9-12).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Canon {
    /// The name, `schema.name` outside `pg_catalog` (`citext` in any
    /// schema).
    name: String,
    mods: Vec<i64>,
    list: bool,
}

impl Canon {
    /// As a field type's own column names it when there's no `sql`
    /// (`morm::__private::Probe`'s `COLUMN`): `int4`, `numeric(20,0)`,
    /// `text[]`.
    pub(crate) fn render(&self) -> String {
        let mut out = self.name.clone();
        if !self.mods.is_empty() {
            let mods: Vec<String> = self.mods.iter().map(i64::to_string).collect();
            out.push_str(&format!("({})", mods.join(",")));
        }
        if self.list {
            out.push_str("[]");
        }
        out
    }
}

/// The type `sql` names, as [`Canon`]; `None` for anything that isn't a
/// type name morm reads, with its modifiers and list suffix.
pub(crate) fn canonical(sql: &str) -> Option<Canon> {
    let all = tokens(sql)?;
    let toks = without_collate(&all);
    let at = |i: usize| toks.get(i);
    let word = |i: usize| match at(i) {
        Some(Tok::Word(w)) => Some(w.as_str()),
        _ => None,
    };
    // The name, where its modifiers start, and the modifiers a bare
    // keyword spelling stands for.
    let (mut name, mut p, bare): (String, usize, Vec<i64>) = match (at(0), at(1), at(2)) {
        (
            Some(Tok::Word(s) | Tok::Quoted(s)),
            Some(Tok::Punct('.')),
            Some(Tok::Word(n) | Tok::Quoted(n)),
        ) => {
            let name = if n == "citext" || s == "pg_catalog" {
                n.clone()
            } else {
                format!("{s}.{n}")
            };
            (name, 3, Vec::new())
        }
        (Some(Tok::Quoted(n)), _, _) => (
            quoted_serial(n).map_or_else(|| n.clone(), str::to_owned),
            1,
            Vec::new(),
        ),
        (Some(Tok::Word(w)), _, _) => {
            // `char` and its other spellings: `varchar` with `varying`
            // after them, else `bpchar`, which is `bpchar(1)` bare.
            let chars = |i: usize| {
                if word(i) == Some("varying") {
                    ("varchar".to_owned(), i + 1, Vec::new())
                } else {
                    ("bpchar".to_owned(), i, vec![1])
                }
            };
            let named = |n: &str| (n.to_owned(), 1, Vec::new());
            match w.as_str() {
                "smallint" => named("int2"),
                "integer" | "int" => named("int4"),
                "bigint" => named("int8"),
                // The serial pseudo-types, for matching an existing table
                // (R-0136, R-0137): their columns are int2, int4 and int8.
                "smallserial" | "serial2" => named("int2"),
                "serial" | "serial4" => named("int4"),
                "bigserial" | "serial8" => named("int8"),
                "decimal" | "dec" => named("numeric"),
                "real" => named("float4"),
                "boolean" => named("bool"),
                "double" if word(1) == Some("precision") => ("float8".to_owned(), 2, Vec::new()),
                "char" | "character" | "nchar" => chars(1),
                "national" if matches!(word(1), Some("char" | "character")) => chars(2),
                "bit" if word(1) == Some("varying") => ("varbit".to_owned(), 2, Vec::new()),
                "bit" => ("bit".to_owned(), 1, vec![1]),
                n => named(n),
            }
        }
        _ => return None,
    };
    // Postgres's own name for a list of a built-in type: `_` and the
    // element's `pg_catalog` name (`_text` is `text[]`, `_int4` is `int4[]`,
    // `_char` a list of the one-byte `"char"`, `_tstzrange` `tstzrange[]`,
    // `_pg_class` `pg_class[]`), modifiers after it being the element's
    // (`_varchar(3)` is `varchar(3)[]`), and `citext`'s `_citext` in any
    // schema (S9-16). morm-core's one list of built-ins says which
    // (`array_element`, S13-15). Any other `_` name is a type of its own.
    let element = match name.rsplit_once('.') {
        Some((_, "_citext")) => Some("citext"),
        Some(_) => None,
        None => morm_core::cast::array_element(&name),
    };
    let underscore = element.is_some();
    if let Some(element) = element {
        name = element.to_owned();
    }
    let mut mods = modifiers(toks, &mut p)?;
    if mods.is_empty() {
        mods = bare;
    }
    // `float(p)`: 1 to 24 bits is `float4`, 25 to 53 `float8`.
    if name == "float" && matches!(at(0), Some(Tok::Word(_))) {
        name = match mods.as_slice() {
            [] => "float8",
            [1..=24] => "float4",
            [25..=53] => "float8",
            _ => return None,
        }
        .to_owned();
        mods.clear();
    }
    if name == "numeric"
        && let [precision] = mods.as_slice()
    {
        mods = vec![*precision, 0];
    }
    // `time` and `timestamp` `with` or `without time zone`.
    if matches!(name.as_str(), "time" | "timestamp")
        && !underscore
        && matches!(at(0), Some(Tok::Word(_)))
        && word(p + 1) == Some("time")
        && word(p + 2) == Some("zone")
    {
        match word(p) {
            Some("with") => name.push_str("tz"),
            Some("without") => {}
            _ => return None,
        }
        p += 3;
    }
    // Postgres has no list of `_text`: `_text[]` is no type.
    let list = match (array_suffix(toks, &mut p), underscore) {
        (true, true) => return None,
        (list, _) => list || underscore,
    };
    (p == toks.len()).then_some(Canon { name, mods, list })
}

/// The column `sql` names, as `morm::__private::SqlColumn`'s tokens: as an
/// integer column and as a text column, whether it's a list, and whether
/// it's `bytea`.
pub(crate) fn column_tokens(sql: &str) -> proc_macro2::TokenStream {
    let bytea = is_bytea(sql);
    let (int, int_list) = int_column(sql);
    let (text, text_list) = text_column(sql);
    let list = int_list || text_list;
    let int = int.tokens();
    let text = match text {
        TextCol::Text => quote::quote!(Text),
        TextCol::Bpchar1 => quote::quote!(Bpchar1),
        TextCol::Other => quote::quote!(Other),
    };
    quote::quote!(::morm::__private::SqlColumn {
        int: #int,
        text: ::morm::__private::TextColumn::#text,
        list: #list,
        bytea: #bytea,
    })
}

/// What step 13 reads from a field's explicit `sql` (R-1207, R-1208,
/// R-1212, R-1302): the cast a parameter bound through the field is written
/// with, from `morm_core::cast::cast_name`; the column's type as `SqlType`'s
/// `CARRIES` spells it; and what the decoder and the built-in carrier need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ColumnType {
    /// The cast, with no length, precision or scale (`varchar`, `bpchar[]`).
    pub(crate) cast: String,
    /// The element's type as `CARRIES` spells it (`int4`, `citext`).
    pub(crate) element: String,
    /// The element's type modifiers (`char(3)`'s `3`, `numeric(12,2)`'s
    /// `12, 2`), as Postgres reads them.
    pub(crate) mods: Vec<i64>,
    /// An array of it.
    pub(crate) list: bool,
}

impl ColumnType {
    /// The column's type as `CARRIES` spells it: the element's, with `[]`
    /// for an array.
    pub(crate) fn key(&self) -> String {
        if self.list {
            format!("{}[]", self.element)
        } else {
            self.element.clone()
        }
    }

    /// Whether it's a type morm knows, one a `SqlType` of morm's carries,
    /// which a field's type either carries or refuses; any other, such as
    /// `ltree` or a domain, is carried only by a type with a text form
    /// (R-1208).
    pub(crate) fn known(&self) -> bool {
        morm_core::cast::is_known(&self.element)
    }

    /// Whether it's one of Postgres's own types that morm maps nothing to and
    /// whose text input cuts or rounds some values with no error (or isn't
    /// proven not to), such as `"char"`, `name`, `money`, `interval` or
    /// `timetz`: only a type whose `SqlType` lists it sits on it (R-1208,
    /// S13-4).
    pub(crate) fn refused_built_in(&self) -> bool {
        morm_core::cast::is_refused_built_in(&self.element)
    }

    /// The decoder's column, `morm::__private::col`'s code (R-1302, R-1103).
    pub(crate) fn read_code(&self) -> proc_macro2::TokenStream {
        let path = quote::quote!(::morm::__private::col);
        let name = match self.element.as_str() {
            "int2" => "INT2",
            "int4" => "INT4",
            "int8" => "INT8",
            "numeric" => "NUMERIC",
            "uuid" => "UUID",
            "timestamp" => "TIMESTAMP",
            "timestamptz" => "TIMESTAMPTZ",
            "float8" => "FLOAT8",
            "text" | "varchar" | "citext" => "TEXT",
            "json" => "JSON",
            "jsonb" => "JSONB",
            "cidr" => "CIDR",
            "bpchar" => {
                // `char(n)`'s length, which a longer value's trailing spaces
                // are trimmed back to; a bare `bpchar` has none.
                let n = self
                    .mods
                    .first()
                    .and_then(|n| u32::try_from(*n).ok())
                    .unwrap_or(0);
                return quote::quote!(#path::bpchar(#n));
            }
            _ => "OWN",
        };
        let name = proc_macro2::Ident::new(name, proc_macro2::Span::call_site());
        quote::quote!(#path::#name)
    }

    /// The built-in carrier of the column's type, as a
    /// `tokio_postgres::types::Type` constant's name, or `None` for a type
    /// with no fixed OID, whose field's own carrier is used.
    pub(crate) fn carrier(&self, list: bool) -> Option<String> {
        let name = match self.element.as_str() {
            "int2" => "INT2",
            "int4" => "INT4",
            "int8" => "INT8",
            "numeric" => "NUMERIC",
            "float4" => "FLOAT4",
            "float8" => "FLOAT8",
            "bool" => "BOOL",
            "text" => "TEXT",
            "varchar" => "VARCHAR",
            "bpchar" => "BPCHAR",
            "bytea" => "BYTEA",
            "uuid" => "UUID",
            "date" => "DATE",
            "time" => "TIME",
            "timetz" => "TIMETZ",
            "timestamp" => "TIMESTAMP",
            "timestamptz" => "TIMESTAMPTZ",
            "interval" => "INTERVAL",
            "json" => "JSON",
            "jsonb" => "JSONB",
            "inet" => "INET",
            "cidr" => "CIDR",
            "int4range" => "INT4_RANGE",
            "int8range" => "INT8_RANGE",
            "numrange" => "NUM_RANGE",
            "tsrange" => "TS_RANGE",
            "tstzrange" => "TSTZ_RANGE",
            "daterange" => "DATE_RANGE",
            _ => return None,
        };
        Some(if list {
            format!("{name}_ARRAY")
        } else {
            name.to_owned()
        })
    }
}

/// [`ColumnType`] of a field's `sql`.
pub(crate) fn column_type(sql: &str) -> ColumnType {
    let cast = morm_core::cast::cast_name(sql).into_owned();
    if let Some(c) = canonical(sql) {
        return ColumnType {
            cast,
            element: c.name,
            mods: c.mods,
            list: c.list,
        };
    }
    // A spelling `canonical` doesn't read, such as `interval day to
    // second`: the cast's key.
    let key = morm_core::cast::type_key(&cast).into_owned();
    let mut element = key.as_str();
    let mut list = false;
    while let Some(e) = element.strip_suffix("[]") {
        element = e;
        list = true;
    }
    ColumnType {
        cast,
        element: element.to_owned(),
        mods: Vec::new(),
        list,
    }
}

/// The type `sql` names, as Postgres's catalog names it, for comparing two
/// columns' types (R-0167, R-0224): `bigint`, `int8`, `bigserial` and
/// `pg_catalog."int8"` are all `int8`, `character varying(20)` is `varchar`,
/// `timestamp(3) with time zone` is `timestamptz`, `float(10)` is `float4`,
/// and an array is its element's name with `[]` per dimension (`integer
/// array`, `_int4` and `int4[3]` are `int4[]`). Type modifiers are left
/// out, since a foreign key's types don't depend on them. A type it doesn't
/// know, such as an extension's type or a domain, is its name as Postgres
/// folds it, `"email_d"` and `EMAIL_D` alike, and [`is_known_type`] says
/// it isn't known.
pub(crate) fn canonical_type(sql: &str) -> String {
    let fallback = || {
        sql.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let Some(toks) = tokens(sql) else {
        return fallback();
    };
    let mut words: Vec<String> = Vec::new();
    let mut quoted = false;
    let mut float_p: Option<i64> = None;
    let mut dims = 0usize;
    // A quoted `"serial"` or one of its kin (S13-24).
    if let [Tok::Quoted(n)] = toks.as_slice()
        && let Some(int) = quoted_serial(n)
    {
        return int.to_owned();
    }
    let mut i = 0;
    // `pg_catalog.` before the name.
    if let (Some(Tok::Word(s) | Tok::Quoted(s)), Some(Tok::Punct('.'))) =
        (toks.first(), toks.get(1))
        && s == "pg_catalog"
    {
        i = 2;
    }
    while i < toks.len() {
        match &toks[i] {
            Tok::Word(w) if w == "array" => {
                dims += 1;
                i += 1;
                if let Some(Tok::Punct('[')) = toks.get(i) {
                    while i < toks.len() && toks[i] != Tok::Punct(']') {
                        i += 1;
                    }
                    i += 1;
                }
            }
            Tok::Word(w) if dims == 0 => {
                words.push(w.clone());
                i += 1;
            }
            Tok::Quoted(w) if dims == 0 && words.is_empty() => {
                quoted = true;
                words.push(w.clone());
                i += 1;
            }
            Tok::Punct('(') if dims == 0 => {
                let mut depth = 0usize;
                let start = i;
                while i < toks.len() {
                    match toks[i] {
                        Tok::Punct('(') => depth += 1,
                        Tok::Punct(')') => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                if i == toks.len() {
                    return fallback();
                }
                if let (Some(Tok::Int(p)), Some(Tok::Punct(')'))) =
                    (toks.get(start + 1), toks.get(start + 2))
                {
                    float_p = Some(*p);
                }
                i += 1;
            }
            Tok::Punct('[') => {
                dims += 1;
                while i < toks.len() && toks[i] != Tok::Punct(']') {
                    i += 1;
                }
                if i == toks.len() {
                    return fallback();
                }
                i += 1;
            }
            _ => return fallback(),
        }
    }
    let mut name = words.join(" ");
    if dims == 0
        && words.len() == 1
        && let Some(element) = name.strip_prefix('_')
        && known_type(element).is_some()
    {
        dims = 1;
        name = element.to_owned();
    }
    // A quoted name is a catalog name, never a keyword: `"char"` is the
    // one-byte type, not `bpchar`. One Postgres would give unquoted, such
    // as `"email_d"`, is that name (S6-12), unless unquoted it spells a
    // built-in type, as `"integer"` or `"char"` would.
    if quoted {
        let catalog = known_type(&name).is_some_and(|k| k == name);
        let plain = known_type(&name).is_none() && plain_identifier(&name);
        let base = if catalog || plain {
            name
        } else {
            format!("\"{}\"", name.replace('"', "\"\""))
        };
        return format!("{base}{}", "[]".repeat(dims));
    }
    let base = match name.as_str() {
        "float" => match float_p {
            Some(p) if p <= 24 => "float4".to_owned(),
            _ => "float8".to_owned(),
        },
        n => known_type(n).map_or_else(|| n.to_owned(), str::to_owned),
    };
    format!("{base}{}", "[]".repeat(dims))
}

/// Whether `canonical`, as [`canonical_type`] gives it, is a type morm
/// knows: a built-in type (or the one-byte `"char"`), or a list of one. The
/// foreign key check compares only these, or a column's `sql_base` (S6-11).
pub(crate) fn is_known_type(canonical: &str) -> bool {
    let mut base = canonical;
    while let Some(b) = base.strip_suffix("[]") {
        base = b;
    }
    base == "\"char\"" || known_type(base) == Some(base)
}

/// Whether Postgres would give `name` as an unquoted identifier: it reads
/// the same unquoted, with no ASCII capital to fold (S6-12).
fn plain_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| ident_start(c) && !c.is_ascii_uppercase())
        && chars.all(|c| ident_char(c) && !c.is_ascii_uppercase())
}

/// The integer type a quoted `"serial"` or one of its kin names, without
/// its quotes: Postgres reads it, in lower case, as the bare name in a
/// table's column, and has no such type in capitals or after
/// `pg_catalog.` (S13-24).
pub(crate) fn quoted_serial(name: &str) -> Option<&'static str> {
    match name {
        "smallserial" | "serial2" => Some("int2"),
        "serial" | "serial4" => Some("int4"),
        "bigserial" | "serial8" => Some("int8"),
        _ => None,
    }
}

/// A built-in type's catalog name, from any of its spellings.
fn known_type(name: &str) -> Option<&'static str> {
    Some(match name {
        "int8" | "bigint" | "bigserial" | "serial8" => "int8",
        "int4" | "integer" | "int" | "serial" | "serial4" => "int4",
        "int2" | "smallint" | "smallserial" | "serial2" => "int2",
        "float4" | "real" => "float4",
        "float8" | "double precision" => "float8",
        "numeric" | "decimal" | "dec" => "numeric",
        "bool" | "boolean" => "bool",
        "varchar"
        | "character varying"
        | "char varying"
        | "nchar varying"
        | "national character varying"
        | "national char varying" => "varchar",
        "bpchar" | "character" | "char" | "nchar" | "national character" | "national char" => {
            "bpchar"
        }
        "timestamp" | "timestamp without time zone" => "timestamp",
        "timestamptz" | "timestamp with time zone" => "timestamptz",
        "time" | "time without time zone" => "time",
        "timetz" | "time with time zone" => "timetz",
        "varbit" | "bit varying" => "varbit",
        "text" => "text",
        "uuid" => "uuid",
        "bytea" => "bytea",
        "date" => "date",
        "interval" => "interval",
        "json" => "json",
        "jsonb" => "jsonb",
        "bit" => "bit",
        "inet" => "inet",
        "cidr" => "cidr",
        "macaddr" => "macaddr",
        "money" => "money",
        "oid" => "oid",
        _ => return None,
    })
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
