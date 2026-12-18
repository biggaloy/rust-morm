//! The name function: morm's `__UNQ_`, `__IDX_`, `__FK_` and `__CHK_` names, shortened
//! with a hash at Postgres's 63-byte limit. `#[model]` and the migration engine
//! both call it, so a name comes out the same wherever it's worked out.
//!
//! The convention is python-morm's (R-0320 to R-0326):
//!
//! | Object | Name |
//! |---|---|
//! | Unique on one column | `__UNQ_{table}_{column}__` |
//! | Unique on several columns | `__UNQ_{table}_{name}__` |
//! | Index on one column | `__IDX_{table}_{column}_{method}__` |
//! | Index on several columns | `__IDX_{table}_{name}_{method}__` |
//! | Foreign key | `__FK_{table}_{column}__` |
//! | Check | `__CHK_{table}_{name}__` |
//!
//! `{name}` is the column names joined by `_`, or for an expression, its
//! [`expr_name`]. A name over 63 bytes, which Postgres would silently cut, is
//! cut by [`fit`] and ends in 8 hex characters of the full name's SHA-256
//! instead, so it stays at 63 bytes, is the same in every build and still
//! shows the table (R-0328). Everything here is a `const fn` where it can be,
//! so `#[model]` fits the names other features generate at compile time, in
//! the constant it writes the metadata into.

use std::borrow::Cow;

/// Postgres's limit on an identifier, in bytes.
pub const MAX_NAME_BYTES: usize = 63;

/// How many hex characters of the SHA-256 a shortened name ends in, before
/// its closing `__`.
pub const HASH_HEX: usize = 8;

/// How many bytes of a long name a shortened one keeps, at most: the rest is
/// `_`, the hash and `__`. Fewer when the cut would split a character.
pub const KEPT_BYTES: usize = MAX_NAME_BYTES - 1 - HASH_HEX - 2;

/// What a generated name is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NameKind {
    /// A unique constraint, `__UNQ_`.
    Unique,
    /// An index, `__IDX_`.
    Index,
    /// A foreign key, `__FK_`.
    ForeignKey,
    /// A check constraint, `__CHK_` (R-0326).
    Check,
}

impl NameKind {
    /// The name's start, such as `__UNQ_`.
    pub const fn prefix(self) -> &'static str {
        match self {
            NameKind::Unique => "__UNQ_",
            NameKind::Index => "__IDX_",
            NameKind::ForeignKey => "__FK_",
            NameKind::Check => "__CHK_",
        }
    }
}

/// A name of at most 63 bytes, built at compile time: what [`fit`] gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fitted {
    bytes: [u8; MAX_NAME_BYTES],
    len: usize,
}

impl Fitted {
    /// The name.
    pub const fn as_str(&self) -> &str {
        match std::str::from_utf8(self.bytes.split_at(self.len).0) {
            Ok(s) => s,
            Err(_) => panic!("a fitted name is cut at a character boundary"),
        }
    }
}

/// `name` within 63 bytes: as it is when it fits, or else its first bytes,
/// up to [`KEPT_BYTES`] and never splitting a character, then `_`, the
/// first 8 hex characters of the SHA-256 of the whole name, and `__`.
pub const fn fit(name: &str) -> Fitted {
    let src = name.as_bytes();
    let mut bytes = [0u8; MAX_NAME_BYTES];
    if src.len() <= MAX_NAME_BYTES {
        let mut i = 0;
        while i < src.len() {
            bytes[i] = src[i];
            i += 1;
        }
        return Fitted {
            bytes,
            len: src.len(),
        };
    }
    // Cut at a character boundary: a byte 0b10xx_xxxx continues one.
    let mut keep = KEPT_BYTES;
    while keep > 0 && src[keep] & 0xC0 == 0x80 {
        keep -= 1;
    }
    let mut i = 0;
    while i < keep {
        bytes[i] = src[i];
        i += 1;
    }
    bytes[i] = b'_';
    i += 1;
    let digest = sha256(src);
    let hex = b"0123456789abcdef";
    let mut h = 0;
    while h < HASH_HEX / 2 {
        bytes[i] = hex[(digest[h] >> 4) as usize];
        bytes[i + 1] = hex[(digest[h] & 0x0F) as usize];
        i += 2;
        h += 1;
    }
    bytes[i] = b'_';
    bytes[i + 1] = b'_';
    Fitted { bytes, len: i + 2 }
}

/// `name` itself when it fits in 63 bytes, or else its 63-byte shortened form
/// ([`fit`]).
pub fn fit_name(name: &str) -> Cow<'_, str> {
    if name.len() <= MAX_NAME_BYTES {
        Cow::Borrowed(name)
    } else {
        Cow::Owned(fit(name).as_str().to_owned())
    }
}

/// The generated name of a `kind` object on `table` over `columns`, within the
/// 63-byte limit: the kind's prefix, the table, each of `columns` after `_`,
/// and `__`. For an index, the last of `columns` is its method, as in
/// `__IDX_{table}_{column}_{method}__`; for a check, `columns` is the check's
/// `{name}`. An expression's part is its [`expr_name`].
pub fn object_name(table: &str, kind: NameKind, columns: &[&str]) -> String {
    let mut name = String::with_capacity(
        kind.prefix().len() + table.len() + columns.iter().map(|c| c.len() + 1).sum::<usize>() + 2,
    );
    name.push_str(kind.prefix());
    name.push_str(table);
    for column in columns {
        name.push('_');
        name.push_str(column);
    }
    name.push_str("__");
    fit_name(&name).into_owned()
}

/// An expression's part of a name, when the index has no `name` (R-0327):
/// every run of characters other than letters, digits and `_` becomes one
/// `_`, and none is left at either end, so `lower(email)` gives `lower_email`.
pub fn expr_name(expr: &str) -> String {
    let mut out = String::with_capacity(expr.len());
    let mut gap = false;
    for c in expr.chars() {
        if c.is_alphanumeric() || c == '_' {
            if gap && !out.is_empty() {
                out.push('_');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// SHA-256 (FIPS 180-4) of `data`, as a `const fn`, so names are fitted at
/// compile time without a dependency.
pub const fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let len = data.len();
    // The message, a 0x80 byte, zeros, and the length in bits as 8 bytes,
    // in 64-byte blocks.
    let blocks = (len + 9).div_ceil(64);
    let bits = (len as u64).wrapping_mul(8);
    let mut b = 0;
    while b < blocks {
        let mut w = [0u32; 64];
        let mut t = 0;
        while t < 16 {
            let mut word = 0u32;
            let mut k = 0;
            while k < 4 {
                let at = b * 64 + t * 4 + k;
                let byte = if at < len {
                    data[at]
                } else if at == len {
                    0x80
                } else if at >= blocks * 64 - 8 {
                    (bits >> ((blocks * 64 - 1 - at) * 8)) as u8
                } else {
                    0
                };
                word = (word << 8) | byte as u32;
                k += 1;
            }
            w[t] = word;
            t += 1;
        }
        while t < 64 {
            let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
            let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
            w[t] = w[t - 16]
                .wrapping_add(s0)
                .wrapping_add(w[t - 7])
                .wrapping_add(s1);
            t += 1;
        }
        let [mut a, mut bb, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        let mut t = 0;
        while t < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[t])
                .wrapping_add(w[t]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & bb) ^ (a & c) ^ (bb & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = bb;
            bb = a;
            a = t1.wrapping_add(t2);
            t += 1;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(bb);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
        b += 1;
    }
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 8 {
        let be = h[i].to_be_bytes();
        out[i * 4] = be[0];
        out[i * 4 + 1] = be[1];
        out[i * 4 + 2] = be[2];
        out[i * 4 + 3] = be[3];
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(d: [u8; 32]) -> String {
        d.iter().map(|b| format!("{b:02x}")).collect()
    }

    // covers: T-0004, R-0328
    #[test]
    fn sha256_matches_the_standard_vectors() {
        // FIPS 180-4's examples, and lengths around the block's padding.
        assert_eq!(
            hex(sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            hex(sha256(&[b'a'; 1000])),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }

    // covers: T-0004, R-0321, R-0322, R-0323, R-0324, R-0325, R-0326, R-0127, R-0320
    #[test]
    fn names_follow_python_morms_convention() {
        assert_eq!(
            object_name("users", NameKind::Unique, &["email"]),
            "__UNQ_users_email__"
        );
        assert_eq!(
            object_name("users", NameKind::Unique, &["tenant_id", "code"]),
            "__UNQ_users_tenant_id_code__"
        );
        assert_eq!(
            object_name("users", NameKind::Index, &["email", "btree"]),
            "__IDX_users_email_btree__"
        );
        assert_eq!(
            object_name("users", NameKind::Index, &["a", "b", "gin"]),
            "__IDX_users_a_b_gin__"
        );
        assert_eq!(
            object_name("orders", NameKind::ForeignKey, &["user_id"]),
            "__FK_orders_user_id__"
        );
        assert_eq!(
            object_name("orders", NameKind::Check, &["ends_after_starts"]),
            "__CHK_orders_ends_after_starts__"
        );
    }

    // covers: T-0004, R-0327
    #[test]
    fn an_expression_names_by_its_letters_and_digits() {
        assert_eq!(expr_name("lower(email)"), "lower_email");
        assert_eq!(expr_name("(a + b) * 2"), "a_b_2");
        assert_eq!(expr_name("coalesce(\"x_y\", '')"), "coalesce_x_y");
        assert_eq!(expr_name("  lower ( e )  "), "lower_e");
        assert_eq!(
            object_name("users", NameKind::Unique, &[&expr_name("lower(email)")]),
            "__UNQ_users_lower_email__"
        );
    }

    // covers: T-0004, R-0328
    #[test]
    fn a_long_name_is_cut_and_hashed_to_63_bytes() {
        let table = "a_table_with_a_rather_long_name_for_testing";
        let long = object_name(table, NameKind::Index, &["created_at", "btree"]);
        let full = format!("__IDX_{table}_created_at_btree__");
        assert!(full.len() > MAX_NAME_BYTES);
        assert_eq!(long.len(), MAX_NAME_BYTES);
        let digest = hex(sha256(full.as_bytes()));
        assert_eq!(long, format!("{}_{}__", &full[..KEPT_BYTES], &digest[..8]));
        // Still shows the kind and the table.
        assert!(long.starts_with("__IDX_a_table_with_a_rather_long_name"));
        // The same every time, and the const form agrees.
        assert_eq!(
            long,
            object_name(table, NameKind::Index, &["created_at", "btree"])
        );
        assert_eq!(fit(&full).as_str(), long);
        const FITTED: Fitted =
            fit("__CHK_a_table_with_a_rather_long_name_for_testing_created_at_range__");
        assert_eq!(
            FITTED.as_str(),
            fit_name("__CHK_a_table_with_a_rather_long_name_for_testing_created_at_range__")
        );
        // Two long names that share their first 52 bytes stay apart.
        let other = object_name(table, NameKind::Index, &["created_on", "btree"]);
        assert_ne!(long, other);
        assert_eq!(long[..KEPT_BYTES], other[..KEPT_BYTES]);
    }

    // covers: T-0004, R-0328
    #[test]
    fn bytes_are_counted_and_no_character_is_split() {
        // 63 bytes exactly stays as it is; 64 is cut.
        let exact = "x".repeat(63);
        assert!(matches!(fit_name(&exact), Cow::Borrowed(_)));
        assert_eq!(fit_name(&"x".repeat(64)).len(), 63);
        // 30 two-byte characters are 60 bytes but 30 characters: with the
        // prefix, past 63 bytes, so it's cut, on a character boundary.
        let wide = format!("__UNQ_t{}__", "é".repeat(30));
        assert!(wide.chars().count() < 63 && wide.len() > 63);
        let fitted = fit_name(&wide);
        assert!(fitted.len() <= 63);
        assert!(fitted.ends_with("__"));
        // The cut fell inside an `é`, so one byte fewer was kept.
        let kept = fitted.len() - 1 - HASH_HEX - 2;
        assert_eq!(kept, KEPT_BYTES - 1);
        assert!(wide.is_char_boundary(kept));
    }
}
