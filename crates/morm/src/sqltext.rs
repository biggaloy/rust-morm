//! Joining SQL text at compile time, for the constants `#[model]` writes.
//!
//! A model's statements hold each column's cast, `<T as SqlType>::CAST`, which
//! is only known once the field's type is, so the macro can't write the text
//! out as one literal. It writes the pieces instead, and these `const fn`s join
//! them while the user's crate compiles:
//!
//! ```ignore
//! const PARTS: &[&str] = &["(($1::", <i64 as SqlType>::CAST, "))"];
//! const LEN: usize = join_len(PARTS);
//! const BYTES: &[u8] = &join::<LEN>(PARTS);
//! const TEXT: &str = utf8(BYTES);
//! ```
//!
//! Nothing here runs at run time.

/// The length in bytes of `parts` joined.
pub const fn join_len(parts: &[&str]) -> usize {
    let mut len = 0;
    let mut i = 0;
    while i < parts.len() {
        len += parts[i].len();
        i += 1;
    }
    len
}

/// `parts` joined, as `N` bytes; `N` is [`join_len`] of `parts`, and any
/// other length fails to compile.
pub const fn join<const N: usize>(parts: &[&str]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut at = 0;
    let mut i = 0;
    while i < parts.len() {
        let part = parts[i].as_bytes();
        let mut j = 0;
        while j < part.len() {
            assert!(at < N, "join: N is shorter than the parts");
            out[at] = part[j];
            at += 1;
            j += 1;
        }
        i += 1;
    }
    assert!(at == N, "join: N is longer than the parts");
    out
}

/// `bytes` as text. Joined `&str`s are always UTF-8, so this never fails.
pub const fn utf8(bytes: &'static [u8]) -> &'static str {
    match core::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => panic!("joined SQL text isn't UTF-8"),
    }
}

/// What goes between a result column and its read cast: `::` when there is
/// one (`SqlType::READ_AS` isn't empty), or nothing.
pub const fn cast_sep(read_as: &str) -> &'static str {
    if read_as.is_empty() { "" } else { "::" }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARTS: &[&str] = &[
        "\"a\"",
        cast_sep("text"),
        "text",
        ", \"b\"",
        cast_sep(""),
        "",
    ];
    const LEN: usize = join_len(PARTS);
    const BYTES: &[u8] = &join::<LEN>(PARTS);
    const TEXT: &str = utf8(BYTES);

    // covers: R-0214
    #[test]
    fn parts_join_at_compile_time() {
        assert_eq!(TEXT, "\"a\"::text, \"b\"");
        assert_eq!(join_len(&[]), 0);
        assert_eq!(join::<0>(&[]), [0u8; 0]);
        assert_eq!(&join::<4>(&["é", "ß"]), "éß".as_bytes());
    }

    #[test]
    #[should_panic(expected = "N is longer")]
    fn a_wrong_length_is_refused() {
        let _ = join::<3>(&["ab"]);
    }

    #[test]
    #[should_panic(expected = "N is shorter")]
    fn a_short_length_is_refused() {
        let _ = join::<1>(&["ab"]);
    }
}
