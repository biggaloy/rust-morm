//! Step 56: what `#[derive(TextEnum)]`, `#[derive(PgEnum)]`,
//! `#[derive(PgDomain)]` and `#[derive(PgComposite)]` call. Hidden, not public
//! API.
//!
//! - An enum's label goes out as its bytes in a `text` carrier, and comes back
//!   from a column read as `::text`, matched as bytes in one `match` the derive
//!   writes, with no heap use (R-0978). A label the binary doesn't know is
//!   [`Error::UnknownEnumValue`], or the `unknown` variant when the enum has
//!   one, and writing that variant is [`Error::Validation`] (R-0979, R-1056).
//! - A composite goes out as Postgres's text form, `(a,b)`, in a `text`
//!   carrier, and comes back from a column read as `::text`, parsed with no
//!   lookup (R-1241): nothing between two delimiters is `NULL`, `""` an empty
//!   string, a backslash escapes the next character, `""` inside quotes is one
//!   `"`, and a nested composite or an array field goes to its own type's
//!   reader. Every position is checked against the input, and bad input is an
//!   error, never a panic.
//! - [`TextValue`] is a value's text form inside a composite: the derives write
//!   it for their types, and morm for the scalars below, `Option` and `Vec`.

use std::borrow::Cow;
use std::error::Error as StdError;
use std::fmt;

use bytes::{BufMut, BytesMut};
use tokio_postgres::types::{IsNull, Type};

use crate::error::{Error, FieldError, ValidationErrors};
use crate::numeric::Numeric;

type BoxError = Box<dyn StdError + Sync + Send>;
type EncodeResult = std::result::Result<IsNull, BoxError>;

// ---- Enums ----

/// What an enum derive writes: its labels as bytes, both ways.
pub trait EnumLabels: Sized {
    /// The name [`Error::UnknownEnumValue`] gives: the Postgres type's name
    /// for a `PgEnum`, the Rust type's for a `TextEnum`.
    const TYPE_NAME: &'static str;
    /// The Rust type's name, for the error writing the `unknown` variant.
    const RUST_NAME: &'static str;
    /// The value's label, or `None` for the `unknown` variant, which has
    /// none.
    fn label(&self) -> Option<&'static str>;
    /// The variant `raw` names, current label first, then a `was` label;
    /// the `unknown` variant for any other, or `None` with no such variant.
    fn from_label(raw: &[u8]) -> Option<Self>;
}

/// The error for writing an enum's `unknown` variant, which has no label.
#[cold]
pub fn unwritable(rust_name: &'static str) -> BoxError {
    let mut errors = ValidationErrors::new();
    errors.push(FieldError::new(
        None,
        "unknown_enum_value",
        format!(
            "`{rust_name}`'s `unknown` variant stands for a label this binary doesn't know, so \
             it has no label and can't be written"
        ),
    ));
    Box::new(Error::Validation(Box::new(errors)))
}

/// The error for a label the enum doesn't have.
#[cold]
pub fn unknown_label(type_name: &'static str, raw: &[u8]) -> BoxError {
    Box::new(Error::UnknownEnumValue {
        type_name,
        label: String::from_utf8_lossy(raw).into_owned(),
    })
}

/// The error for a carrier a value isn't written as, which morm never
/// chooses.
#[cold]
pub fn refused_carrier(what: &str, carrier: &Type) -> BoxError {
    format!("a {what} is sent only as text, not as {carrier}").into()
}

/// Writes `v`'s label: its bytes, for a `text` carrier (and for a `TextEnum`
/// a `varchar` one).
#[inline]
pub fn put_label<E: EnumLabels>(v: &E, out: &mut BytesMut) -> EncodeResult {
    match v.label() {
        Some(label) => {
            out.put_slice(label.as_bytes());
            Ok(IsNull::No)
        }
        None => Err(unwritable(E::RUST_NAME)),
    }
}

/// Reads a label.
#[inline]
pub fn get_label<E: EnumLabels>(raw: &[u8]) -> std::result::Result<E, BoxError> {
    match E::from_label(raw) {
        Some(v) => Ok(v),
        None => Err(unknown_label(E::TYPE_NAME, raw)),
    }
}

/// A `TextEnum`'s CHECK, `__CHK_{table}_{column}_enum__` (R-1055), as the
/// shape of the field that holds it: the derive writes it for its type, and
/// morm for an `Option` and a `Vec` of one.
pub trait TextEnumCheck {
    /// The labels as SQL literals, joined: `'Pending', 'AwaitingPayment'`.
    const IN_LIST: &'static str;
    /// The field is a list.
    const LIST: bool = false;
    /// The field is an `Option`, or a list of `Option`s: its CHECK lets
    /// `NULL` elements through.
    const OPTION: bool = false;
}

impl<T: TextEnumCheck> TextEnumCheck for Option<T> {
    const IN_LIST: &'static str = T::IN_LIST;
    const LIST: bool = T::LIST;
    const OPTION: bool = true;
}

impl<T: TextEnumCheck> TextEnumCheck for Vec<T> {
    const IN_LIST: &'static str = T::IN_LIST;
    const LIST: bool = true;
    const OPTION: bool = T::OPTION;
}

/// A domain's base type, as the column a foreign key compares it as
/// (R-0961): the derive writes it for its type, and morm for an `Option` of
/// one.
pub trait DomainBase {
    /// The base type's column, as its type maps it with no `sql`.
    const BASE: &'static str;
}

impl<T: DomainBase> DomainBase for Option<T> {
    const BASE: &'static str = T::BASE;
}

/// Whether `cast` is a list's: it ends in `[]`.
pub const fn is_list_cast(cast: &str) -> bool {
    let b = cast.as_bytes();
    b.len() >= 2 && b[b.len() - 2] == b'[' && b[b.len() - 1] == b']'
}

/// R-1241, question 1 (a): what a result column of a `PgDomain` over `T` is
/// read as. Postgres sends a scalar domain as its base type, so an inner
/// type with a text form is read as `text` (`text[]` for a list), since its
/// base may be a type morm doesn't map, such as `citext`, which the driver
/// would look up; any other inner type as it reads itself.
pub const fn domain_read_as<T: crate::SqlType + ?Sized>() -> &'static str {
    if T::TEXT_FORM {
        if is_list_cast(T::CAST) {
            "text[]"
        } else {
            "text"
        }
    } else {
        T::READ_AS
    }
}

/// The same for a list of the domain (S56-3): `text[]` for an inner type
/// with a text form, else the inner type's own list read cast, else its
/// list cast, its base type's array, never the inner domain's own array.
pub const fn domain_read_as_list<T: crate::SqlType + ?Sized>() -> &'static str {
    if T::TEXT_FORM && !is_list_cast(T::CAST) {
        "text[]"
    } else if T::READ_AS_LIST.is_empty() {
        T::CAST_LIST
    } else {
        T::READ_AS_LIST
    }
}

/// Whether a `PgDomain` over `T` would leave the driver a base type to look
/// up: `T` has no text form and no read cast, and its type isn't a Postgres
/// built-in. `#[derive(PgDomain)]` makes it a compile error naming the base.
pub const fn domain_base_unknown<T: crate::SqlType + ?Sized>() -> bool {
    !T::TEXT_FORM && T::READ_AS.is_empty() && !morm_core::cast::is_built_in(T::CAST)
}

/// [`domain_base_unknown`] for a type that isn't a `PgDomain`: a domain's
/// own derive checked its base, so `Probe`'s inherent const says `false` for
/// one, and this trait, which `#[derive(PgDomain)]` brings into scope,
/// answers for every other type.
pub trait NotPgDomain {
    /// Whether a `PgDomain` over the type would leave a base to look up.
    const DOMAIN_BASE_UNKNOWN: bool;
}

impl<T: crate::SqlType + ?Sized> NotPgDomain for crate::decode::Probe<T> {
    const DOMAIN_BASE_UNKNOWN: bool = domain_base_unknown::<T>();
}

impl<T: DomainBase + ?Sized> crate::decode::Probe<T> {
    /// A domain's base was checked by its own derive.
    pub const DOMAIN_BASE_UNKNOWN: bool = false;
}

/// R-1241: whether `cast_list`, a type's `SqlType::CAST_LIST`, is the
/// message refusing a list of it, which a `PgDomain` over a list type
/// writes there. No cast starts with a backtick, and the message does.
pub const fn list_refused(cast_list: &str) -> bool {
    matches!(cast_list.as_bytes().first(), Some(b'`'))
}

/// R-1241: what a `PgDomain` over `T` takes for its list constants. A list
/// of lists has none, and naming `Vec<E>`'s own would fail to compile even
/// in a branch not taken, so `Probe`'s inherent consts on a list answer
/// first, and this trait, which `#[derive(PgDomain)]` brings into scope,
/// answers for every other type from `T`'s own.
pub trait DomainList {
    /// `T` is a list, or a domain over one, so a list of the domain is
    /// refused.
    const DOMAIN_LISTED: bool;
    /// The carrier for a list of the domain: `T`'s list carrier.
    const DOMAIN_LIST_CARRIER: Type;
    /// The read cast for a list of the domain (S56-3).
    const DOMAIN_READ_AS_LIST: &'static str;
}

impl<T: crate::SqlType + ?Sized> DomainList for crate::decode::Probe<T> {
    const DOMAIN_LISTED: bool = list_refused(T::CAST_LIST);
    const DOMAIN_LIST_CARRIER: Type = T::LIST_CARRIER;
    const DOMAIN_READ_AS_LIST: &'static str = if list_refused(T::CAST_LIST) {
        ""
    } else {
        domain_read_as_list::<T>()
    };
}

impl<E: crate::SqlType> crate::decode::Probe<Vec<E>> {
    /// A domain over a list has no list of its own.
    pub const DOMAIN_LISTED: bool = true;
    /// No list carrier: `unknown`, which nothing binds.
    pub const DOMAIN_LIST_CARRIER: Type = Type::UNKNOWN;
    /// No list read cast.
    pub const DOMAIN_READ_AS_LIST: &'static str = "";
}

impl<E: crate::SqlType> crate::decode::Probe<Option<Vec<E>>> {
    /// As for `Vec<E>`.
    pub const DOMAIN_LISTED: bool = true;
    /// As for `Vec<E>`.
    pub const DOMAIN_LIST_CARRIER: Type = Type::UNKNOWN;
    /// As for `Vec<E>`.
    pub const DOMAIN_READ_AS_LIST: &'static str = "";
}

// ---- Text forms ----

/// A value's text form inside a composite, or an array inside one.
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be a field of a `#[derive(PgComposite)]` struct: it has no text form \
               inside a composite",
    label = "no text form inside a composite",
    note = "a composite field is an integer other than `u8`, a float, `bool`, `String`, \
            `Box<str>`, `Decimal`, `morm::Numeric`, `Uuid`, `Timestamp`, a `time` or `chrono` \
            date or time, a type with one of morm's four derives, or an `Option` or a `Vec` of one; \
            a byte list, which is `bytea`, isn't one"
)]
pub trait TextValue: Sized {
    /// Writes the value's text form, or nothing and `IsNull::Yes` for `NULL`.
    fn write_text(&self, out: &mut BytesMut) -> EncodeResult;
    /// Reads a value from its text form.
    fn read_text(text: &str) -> std::result::Result<Self, BoxError>;
    /// Reads a `NULL`: an error but for an `Option`.
    fn read_null() -> std::result::Result<Self, BoxError> {
        Err("a NULL in a field that isn't an Option".into())
    }
}

/// A text form that's malformed: an error, never a panic.
#[derive(Debug)]
pub struct BadText(&'static str);

impl fmt::Display for BadText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl StdError for BadText {}

fn bad(what: &'static str) -> BoxError {
    // A zero-sized message: boxing it allocates only the box.
    Box::new(BadText(what))
}

macro_rules! text_display {
    ($($ty:ty),* $(,)?) => {$(
        impl TextValue for $ty {
            fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
                use std::fmt::Write as _;
                write!(Writer(out), "{self}").map_err(|_| bad("a value that can't be written"))?;
                Ok(IsNull::No)
            }

            fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
                text.parse::<$ty>().map_err(|_| bad(concat!("not a ", stringify!($ty))))
            }
        }
    )*};
}

// Not `u8`: a list of it is `bytea` everywhere else in morm, which a
// composite can't hold (S56-2).
text_display!(i8, i16, i32, i64, i128, u16, u32, u64, u128, Numeric);
#[cfg(feature = "decimal")]
text_display!(rust_decimal::Decimal);
#[cfg(feature = "uuid")]
text_display!(uuid::Uuid);

/// `fmt::Write` into a `BytesMut`.
struct Writer<'a>(&'a mut BytesMut);

impl fmt::Write for Writer<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.put_slice(s.as_bytes());
        Ok(())
    }
}

macro_rules! text_float {
    ($($ty:ty),*) => {$(
        impl TextValue for $ty {
            fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
                // As Postgres writes them.
                if self.is_nan() {
                    out.put_slice(b"NaN");
                } else if self.is_infinite() {
                    out.put_slice(if *self > 0.0 { b"Infinity" } else { b"-Infinity" });
                } else {
                    use std::fmt::Write as _;
                    write!(Writer(out), "{self}").map_err(|_| bad("a float that can't be written"))?;
                }
                Ok(IsNull::No)
            }

            fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
                match text {
                    "NaN" => Ok(<$ty>::NAN),
                    "Infinity" => Ok(<$ty>::INFINITY),
                    "-Infinity" => Ok(<$ty>::NEG_INFINITY),
                    _ => text.parse::<$ty>().map_err(|_| bad(concat!("not a ", stringify!($ty)))),
                }
            }
        }
    )*};
}

text_float!(f32, f64);

impl TextValue for bool {
    fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
        out.put_u8(if *self { b't' } else { b'f' });
        Ok(IsNull::No)
    }

    fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
        match text {
            "t" | "true" => Ok(true),
            "f" | "false" => Ok(false),
            _ => Err(bad("not a bool")),
        }
    }
}

impl TextValue for String {
    fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
        out.put_slice(self.as_bytes());
        Ok(IsNull::No)
    }

    fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
        Ok(text.to_owned())
    }
}

impl TextValue for Box<str> {
    fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
        out.put_slice(self.as_bytes());
        Ok(IsNull::No)
    }

    fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
        Ok(text.into())
    }
}

impl<T: TextValue> TextValue for Option<T> {
    fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
        match self {
            Some(v) => v.write_text(out),
            None => Ok(IsNull::Yes),
        }
    }

    fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
        T::read_text(text).map(Some)
    }

    fn read_null() -> std::result::Result<Self, BoxError> {
        Ok(None)
    }
}

/// A one-dimensional array's text form, `{a,"b c",NULL}`, as Postgres's
/// `array_out` writes it and `array_in` reads it.
impl<T: TextValue> TextValue for Vec<T> {
    fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
        out.put_u8(b'{');
        for (i, item) in self.iter().enumerate() {
            if i > 0 {
                out.put_u8(b',');
            }
            let at = out.len();
            match item.write_text(out)? {
                IsNull::Yes => out.put_slice(b"NULL"),
                IsNull::No => quote_element(out, at),
            }
        }
        out.put_u8(b'}');
        Ok(IsNull::No)
    }

    fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
        let b = text.as_bytes();
        if b.first() != Some(&b'{') {
            return Err(bad("an array that doesn't start with {"));
        }
        if b.last() != Some(&b'}') || b.len() < 2 {
            return Err(bad("an array that doesn't end with }"));
        }
        let mut out = Vec::new();
        if b.len() == 2 {
            return Ok(out);
        }
        let mut at = 1;
        loop {
            let (item, quoted, end) = element(text, at)?;
            out.push(match item {
                Some(t) if !quoted && t.eq_ignore_ascii_case("NULL") => T::read_null()?,
                Some(t) => T::read_text(&t)?,
                None => return Err(bad("an empty array element")),
            });
            match b.get(end) {
                Some(b',') => at = end + 1,
                Some(b'}') if end + 1 == b.len() => return Ok(out),
                Some(b'}') => return Err(bad("text after an array's closing }")),
                _ => return Err(bad("an array element with no delimiter after it")),
            }
        }
    }
}

/// Whether `c` is a character Postgres's `array_isspace` takes as space.
fn array_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Quotes the element written at `out[at..]` as `array_out` does, when it
/// needs it: empty, `NULL` in any case, or holding a brace, a comma, a
/// quote, a backslash or a space.
fn quote_element(out: &mut BytesMut, at: usize) {
    let raw = &out[at..];
    let needs = raw.is_empty()
        || raw.eq_ignore_ascii_case(b"NULL")
        || raw
            .iter()
            .any(|&c| matches!(c, b'{' | b'}' | b',' | b'"' | b'\\') || array_space(c));
    if !needs {
        return;
    }
    let raw = raw.to_vec();
    out.truncate(at);
    out.put_u8(b'"');
    for c in raw {
        if c == b'"' || c == b'\\' {
            out.put_u8(b'\\');
        }
        out.put_u8(c);
    }
    out.put_u8(b'"');
}

/// One array element from `text[at..]`: its text (`None` for nothing at
/// all), whether it was quoted, and where it ends, at a `,` or `}`.
fn element(
    text: &str,
    mut at: usize,
) -> std::result::Result<(Option<Cow<'_, str>>, bool, usize), BoxError> {
    let b = text.as_bytes();
    while b.get(at).is_some_and(|&c| array_space(c)) {
        at += 1;
    }
    match b.get(at) {
        None => Err(bad("an array cut short")),
        Some(b'{') => Err(bad("an array of more than one dimension")),
        Some(b'"') => {
            let start = at + 1;
            let mut i = start;
            let mut owned: Option<Vec<u8>> = None;
            loop {
                match b.get(i) {
                    None => return Err(bad("an unclosed quote in an array")),
                    Some(b'\\') => {
                        let Some(&next) = b.get(i + 1) else {
                            return Err(bad("a backslash at the end of an array"));
                        };
                        owned.get_or_insert_with(|| b[start..i].to_vec()).push(next);
                        i += 2;
                    }
                    Some(b'"') => break,
                    Some(&c) => {
                        if let Some(o) = owned.as_mut() {
                            o.push(c);
                        }
                        i += 1;
                    }
                }
            }
            let item = match owned {
                Some(o) => Cow::Owned(
                    String::from_utf8(o).map_err(|_| bad("an array element that isn't UTF-8"))?,
                ),
                None => Cow::Borrowed(&text[start..i]),
            };
            let mut end = i + 1;
            while b.get(end).is_some_and(|&c| array_space(c)) {
                end += 1;
            }
            Ok((Some(item), true, end))
        }
        Some(_) => {
            let start = at;
            let mut i = at;
            let mut owned: Option<Vec<u8>> = None;
            loop {
                match b.get(i) {
                    None => return Err(bad("an array cut short")),
                    Some(b',' | b'}') => break,
                    Some(b'"' | b'{') => {
                        return Err(bad("a quote or brace inside an array element"));
                    }
                    Some(b'\\') => {
                        let Some(&next) = b.get(i + 1) else {
                            return Err(bad("a backslash at the end of an array"));
                        };
                        owned.get_or_insert_with(|| b[start..i].to_vec()).push(next);
                        i += 2;
                    }
                    Some(&c) => {
                        if let Some(o) = owned.as_mut() {
                            o.push(c);
                        }
                        i += 1;
                    }
                }
            }
            // Trailing space isn't part of an unquoted element.
            let item = match owned {
                Some(o) => Cow::Owned(
                    String::from_utf8(o).map_err(|_| bad("an array element that isn't UTF-8"))?,
                ),
                None => {
                    let mut e = i;
                    while e > start && array_space(b[e - 1]) {
                        e -= 1;
                    }
                    Cow::Borrowed(&text[start..e])
                }
            };
            if item.is_empty() {
                return Ok((None, false, i));
            }
            Ok((Some(item), false, i))
        }
    }
}

// ---- Composites ----

/// Writes a composite's text form, `(a,b)`, a field at a time.
pub struct RecordWriter<'a> {
    out: &'a mut BytesMut,
    first: bool,
}

impl<'a> RecordWriter<'a> {
    /// Starts a composite.
    #[inline]
    pub fn new(out: &'a mut BytesMut) -> Self {
        out.put_u8(b'(');
        RecordWriter { out, first: true }
    }

    /// Writes the next field: nothing for `NULL`, `""` for an empty string,
    /// and quoted, with `"` and `\` doubled, where `record_out` quotes.
    pub fn field<T: TextValue>(&mut self, v: &T) -> std::result::Result<(), BoxError> {
        if !self.first {
            self.out.put_u8(b',');
        }
        self.first = false;
        let at = self.out.len();
        if let IsNull::No = v.write_text(self.out)? {
            quote_field(self.out, at);
        }
        Ok(())
    }

    /// Ends the composite.
    #[inline]
    pub fn finish(self) -> EncodeResult {
        self.out.put_u8(b')');
        Ok(IsNull::No)
    }
}

/// Quotes the field written at `out[at..]` as `record_out` does, when it
/// needs it: empty, or holding a quote, a backslash, a parenthesis, a comma
/// or a space.
fn quote_field(out: &mut BytesMut, at: usize) {
    let raw = &out[at..];
    let needs = raw.is_empty()
        || raw
            .iter()
            .any(|&c| matches!(c, b'"' | b'\\' | b'(' | b')' | b',') || c.is_ascii_whitespace());
    if !needs {
        return;
    }
    let raw = raw.to_vec();
    out.truncate(at);
    out.put_u8(b'"');
    for c in raw {
        if c == b'"' || c == b'\\' {
            out.put_u8(c);
        }
        out.put_u8(c);
    }
    out.put_u8(b'"');
}

/// Reads a composite's text form a field at a time: [`RecordReader::field`]
/// once per field, in order, then [`RecordReader::finish`].
pub struct RecordReader<'a> {
    text: &'a str,
    at: usize,
    /// The last field ended at the closing `)`.
    closed: bool,
}

impl<'a> RecordReader<'a> {
    /// Starts reading `text`, which must open with `(`.
    pub fn new(text: &'a str) -> std::result::Result<Self, BoxError> {
        if text.as_bytes().first() != Some(&b'(') {
            return Err(bad("a composite that doesn't start with ("));
        }
        Ok(RecordReader {
            text,
            at: 1,
            closed: false,
        })
    }

    /// Reads the next field as `T`.
    pub fn field<T: TextValue>(&mut self) -> std::result::Result<T, BoxError> {
        match self.next()? {
            Some(text) => T::read_text(&text),
            None => T::read_null(),
        }
    }

    /// The next field's text, or `None` for `NULL`.
    fn next(&mut self) -> std::result::Result<Option<Cow<'a, str>>, BoxError> {
        if self.closed {
            return Err(bad("a composite with fewer fields than its type"));
        }
        let b = self.text.as_bytes();
        let start = self.at;
        let mut i = start;
        let mut in_quotes = false;
        // Built only when a quote or a backslash means the field's text
        // isn't a slice of the input.
        let mut owned: Option<Vec<u8>> = None;
        loop {
            let Some(&c) = b.get(i) else {
                return Err(if in_quotes {
                    bad("an unclosed quote in a composite")
                } else {
                    bad("a composite with no closing )")
                });
            };
            match c {
                b'\\' => {
                    let Some(&next) = b.get(i + 1) else {
                        return Err(bad("a backslash at the end of a composite"));
                    };
                    owned.get_or_insert_with(|| b[start..i].to_vec()).push(next);
                    i += 2;
                }
                b'"' if in_quotes && b.get(i + 1) == Some(&b'"') => {
                    owned.get_or_insert_with(|| b[start..i].to_vec()).push(b'"');
                    i += 2;
                }
                b'"' => {
                    owned.get_or_insert_with(|| b[start..i].to_vec());
                    in_quotes = !in_quotes;
                    i += 1;
                }
                b',' | b')' if !in_quotes => break,
                _ => {
                    if let Some(o) = owned.as_mut() {
                        o.push(c);
                    }
                    i += 1;
                }
            }
        }
        self.closed = b[i] == b')';
        self.at = i + 1;
        if i == start {
            return Ok(None);
        }
        Ok(Some(match owned {
            Some(o) => Cow::Owned(
                String::from_utf8(o).map_err(|_| bad("a composite field that isn't UTF-8"))?,
            ),
            None => Cow::Borrowed(&self.text[start..i]),
        }))
    }

    /// Checks the composite ended with its last field: no field left and
    /// nothing after the `)`.
    pub fn finish(self) -> std::result::Result<(), BoxError> {
        if !self.closed {
            return Err(bad("a composite with more fields than its type"));
        }
        if self.at != self.text.len() {
            return Err(bad("text after a composite's closing )"));
        }
        Ok(())
    }
}

/// Nothing: `#[derive(PgComposite)]` calls it once per field, at the
/// field's type, so a type with no text form is a compile error there.
#[inline(always)]
pub const fn text_value<T: TextValue>() {}

/// A composite's or enum's text from a `text` column, as UTF-8.
#[inline]
pub fn utf8(raw: &[u8]) -> std::result::Result<&str, BoxError> {
    std::str::from_utf8(raw).map_err(|_| bad("text that isn't UTF-8"))
}

/// Reads a whole composite from its text form: `read` calls
/// [`RecordReader::field`] once per field.
pub fn read_record<'a, T>(
    text: &'a str,
    read: impl FnOnce(&mut RecordReader<'a>) -> std::result::Result<T, BoxError>,
) -> std::result::Result<T, BoxError> {
    let mut r = RecordReader::new(text)?;
    let v = read(&mut r)?;
    r.finish()?;
    Ok(v)
}

/// A driver error whose cause is one of morm's own, which an encoder or a
/// decoder returned: that error, so a label the enum doesn't have is
/// [`Error::UnknownEnumValue`] and writing an `unknown` variant is
/// [`Error::Validation`], as R-0979 and R-1056 say.
pub(crate) fn own_error(e: &tokio_postgres::Error) -> Option<Error> {
    let source = e.source()?;
    match source.downcast_ref::<Error>()? {
        Error::UnknownEnumValue { type_name, label } => Some(Error::UnknownEnumValue {
            type_name,
            label: label.clone(),
        }),
        Error::Validation(errors) => Some(Error::Validation(errors.clone())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A composite of a string, an optional string and an integer.
    #[derive(Debug, PartialEq)]
    struct Pair {
        a: String,
        b: Option<String>,
        n: i32,
    }

    impl TextValue for Pair {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            let mut w = RecordWriter::new(out);
            w.field(&self.a)?;
            w.field(&self.b)?;
            w.field(&self.n)?;
            w.finish()
        }

        fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
            read_record(text, |r| {
                Ok(Pair {
                    a: r.field()?,
                    b: r.field()?,
                    n: r.field()?,
                })
            })
        }
    }

    /// A composite holding a nested one and an array.
    #[derive(Debug, PartialEq)]
    struct Outer {
        inner: Pair,
        tags: Vec<Option<String>>,
    }

    impl TextValue for Outer {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            let mut w = RecordWriter::new(out);
            w.field(&self.inner)?;
            w.field(&self.tags)?;
            w.finish()
        }

        fn read_text(text: &str) -> std::result::Result<Self, BoxError> {
            read_record(text, |r| {
                Ok(Outer {
                    inner: r.field()?,
                    tags: r.field()?,
                })
            })
        }
    }

    fn text<T: TextValue>(v: &T) -> String {
        let mut out = BytesMut::new();
        assert!(matches!(v.write_text(&mut out).unwrap(), IsNull::No));
        String::from_utf8(out.to_vec()).unwrap()
    }

    // covers: R-1241, T-0301
    #[test]
    fn a_composite_reads_postgres_text_forms() {
        // As Postgres 15 to 18 print them (proofs.md 13, and the integration
        // test reads each from a real server).
        let read = |s: &str| Pair::read_text(s).unwrap();
        assert_eq!(
            read("(\"a,b\",,1)"),
            Pair {
                a: "a,b".into(),
                b: None,
                n: 1
            }
        );
        assert_eq!(
            read("(\"\",\"\",2)"),
            Pair {
                a: String::new(),
                b: Some(String::new()),
                n: 2
            }
        );
        assert_eq!(
            read("(\"a\\\\b\"\"c\",x,3)"),
            Pair {
                a: "a\\b\"c".into(),
                b: Some("x".into()),
                n: 3
            }
        );
        assert_eq!(
            read("(\" x\",\"(y)\",4)"),
            Pair {
                a: " x".into(),
                b: Some("(y)".into()),
                n: 4
            }
        );
        // A backslash outside quotes escapes too.
        assert_eq!(
            read("(a\\,b,,5)"),
            Pair {
                a: "a,b".into(),
                b: None,
                n: 5
            }
        );
        // A nested composite and an array field.
        let outer = Outer {
            inner: Pair {
                a: "p,q".into(),
                b: None,
                n: -7,
            },
            tags: vec![
                Some("a b".into()),
                None,
                Some(String::new()),
                Some("NULL".into()),
                Some("x\"y".into()),
            ],
        };
        let t = text(&outer);
        assert_eq!(
            t,
            "(\"(\"\"p,q\"\",,-7)\",\"{\"\"a b\"\",NULL,\"\"\"\",\"\"NULL\"\",\"\"x\\\\\"\"y\"\"}\")"
        );
        assert_eq!(Outer::read_text(&t).unwrap(), outer);
    }

    // covers: R-1241, T-0301
    #[test]
    fn a_composite_writes_what_it_reads() {
        for v in [
            Pair {
                a: "a,b".into(),
                b: None,
                n: 1,
            },
            Pair {
                a: String::new(),
                b: Some(String::new()),
                n: 0,
            },
            Pair {
                a: "a\\b\"c".into(),
                b: Some("(".into()),
                n: i32::MIN,
            },
            Pair {
                a: " lead".into(),
                b: Some("é ü".into()),
                n: 3,
            },
        ] {
            assert_eq!(Pair::read_text(&text(&v)).unwrap(), v);
        }
        assert_eq!(
            text(&Pair {
                a: "a,b".into(),
                b: None,
                n: 1
            }),
            "(\"a,b\",,1)"
        );
        assert_eq!(
            text(&Pair {
                a: String::new(),
                b: Some(String::new()),
                n: 2
            }),
            "(\"\",\"\",2)"
        );
        assert_eq!(
            text(&Pair {
                a: "a\\b\"c".into(),
                b: None,
                n: 3
            }),
            "(\"a\\\\b\"\"c\",,3)"
        );
    }

    // covers: R-1241, T-0301
    #[test]
    fn bad_composite_text_is_an_error_never_a_panic() {
        for bad in [
            "",
            "x",
            "(a,b)",     // a field short
            "(a,b,1,2)", // a field long
            "(a,,)",     // a NULL in a non-Option field
            "(,b,1)",    // the same, in the first field
            "(a,b,1",    // no closing )
            "(\"a,b,1)", // an unclosed quote
            "(a,b,1)x",  // trailing text
            "(a,b,1))",  // trailing text
            "(a,b,x)",   // not an integer
            "(a,b,1\\",  // a backslash at the end
        ] {
            assert!(Pair::read_text(bad).is_err(), "{bad:?}");
        }
        // Every truncation of a valid input, at every byte.
        let full = text(&Outer {
            inner: Pair {
                a: "a\\b\"c".into(),
                b: Some("(,)".into()),
                n: 12,
            },
            tags: vec![Some("x y".into()), None],
        });
        for i in 0..full.len() {
            if full.is_char_boundary(i) {
                assert!(Outer::read_text(&full[..i]).is_err(), "{:?}", &full[..i]);
            }
        }
        assert!(Outer::read_text(&full).is_ok());
        // Arrays: more than one dimension, an unclosed quote, trailing text.
        for bad in ["{{a}}", "{\"a}", "{a}x", "{a", "a}", "{a,}", "{,a}"] {
            assert!(<Vec<String>>::read_text(bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            <Vec<String>>::read_text("{}").unwrap(),
            Vec::<String>::new()
        );
        assert!(<Vec<String>>::read_text("{NULL}").is_err());
    }

    // covers: R-1241
    #[test]
    fn scalars_write_and_read_their_text_forms() {
        assert_eq!(text(&f64::INFINITY), "Infinity");
        assert_eq!(f64::read_text("-Infinity").unwrap(), f64::NEG_INFINITY);
        assert!(f32::read_text("NaN").unwrap().is_nan());
        assert_eq!(text(&true), "t");
        assert!(!bool::read_text("f").unwrap());
        assert_eq!(u64::read_text("18446744073709551615").unwrap(), u64::MAX);
        assert!(i16::read_text("70000").is_err());
        assert_eq!(text(&"1.50".parse::<Numeric>().unwrap()), "1.50");
    }
}
