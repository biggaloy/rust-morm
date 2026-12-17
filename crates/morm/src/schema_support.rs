//! Step 06's hidden support for `#[model]` and `#[morm::base]`: the field
//! types a base hands a model, a new UUIDv7 for the UUID bases' keys, and the
//! compile-time work on a model's constraint and index names (R-0328,
//! R-0329): fitting every generated CHECK name to 63 bytes, and refusing a
//! name two of them share, naming both.
//!
//! Nothing here is public API.

use morm_core::meta::ConstraintMeta;
pub use morm_core::names::Fitted;
use morm_core::names::{MAX_NAME_BYTES, fit};

/// The type of a base's field `I`, in the base's field order, inherited
/// fields first: a model takes its base's fields as
/// `<Base as BaseField<I>>::Ty`, so each type resolves where the base is
/// written, not where the model is (R-0140, R-0141, proof 2).
pub trait BaseField<const I: usize> {
    /// The field's type.
    type Ty;
}

/// A new UUIDv7, for the key of `base = "common_uuid"` and
/// `"pk_uuid_only"`: generated in the app, so it works on every Postgres
/// version morm supports (R-0131, R-0133, R-0021).
pub fn uuid_v7() -> crate::Uuid {
    crate::Uuid::now_v7()
}

/// Whether `a` and `b` are the same text.
pub const fn same_str(a: &str, b: &str) -> bool {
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

/// Each of `raw`'s names fitted to 63 bytes ([`fit`]).
pub const fn fit_all<const N: usize>(raw: &[ConstraintMeta; N]) -> [Fitted; N] {
    const EMPTY: Fitted = fit("");
    let mut out = [EMPTY; N];
    let mut i = 0;
    while i < N {
        out[i] = fit(raw[i].name);
        i += 1;
    }
    out
}

/// `raw` with each name over 63 bytes replaced by its fitted form, which
/// `fitted` holds ([`fit_all`]): R-0328's rule for every CHECK a feature
/// generates, `_range__`, `_shape__` and `_rules__` alike.
pub const fn fitted<const N: usize>(
    mut raw: [ConstraintMeta; N],
    fitted: &'static [Fitted; N],
) -> [ConstraintMeta; N] {
    let mut i = 0;
    while i < N {
        if raw[i].name.len() > MAX_NAME_BYTES {
            raw[i].name = fitted[i].as_str();
        }
        i += 1;
    }
    raw
}

/// A compile-time message, cut at its buffer's end.
struct Message {
    bytes: [u8; 1024],
    len: usize,
}

impl Message {
    const fn new() -> Self {
        Message {
            bytes: [0; 1024],
            len: 0,
        }
    }

    /// Appends `s`, or as much of it as fits, never splitting a character.
    const fn push(&mut self, s: &str) {
        let s = s.as_bytes();
        let mut take = s.len();
        if take > self.bytes.len() - self.len {
            take = self.bytes.len() - self.len;
            while take > 0 && s[take] & 0xC0 == 0x80 {
                take -= 1;
            }
        }
        let mut i = 0;
        while i < take {
            self.bytes[self.len] = s[i];
            self.len += 1;
            i += 1;
        }
    }

    /// Appends `s`, cut to 160 bytes with `...` when longer.
    const fn push_short(&mut self, s: &str) {
        let b = s.as_bytes();
        if b.len() <= 160 {
            self.push(s);
            return;
        }
        let mut take = 160;
        while take > 0 && b[take] & 0xC0 == 0x80 {
            take -= 1;
        }
        match core::str::from_utf8(b.split_at(take).0) {
            Ok(head) => self.push(head),
            Err(_) => {}
        }
        self.push("...");
    }

    const fn as_str(&self) -> &str {
        match core::str::from_utf8(self.bytes.split_at(self.len).0) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

/// Refuses, at compile time, a name two of a model's constraints share, or
/// one of them shares with one of its indexes, naming both (R-0329): Postgres
/// refuses such a table with 42710. The CHECKs a feature generates for a
/// column, `__CHK_{table}_{column}_range__`, `_shape__` and `_rules__`, can
/// take the name R-1297 gives a `check` on a column called
/// `{column}_range`, `{column}_shape` or `{column}_rules`, or a `checks(..)`
/// entry gets (S5-19, S9-7); the message says what to change.
pub const fn no_shared_name(model: &str, constraints: &[ConstraintMeta], indexes: &[&str]) {
    let mut i = 0;
    while i < constraints.len() {
        let a = &constraints[i];
        let mut j = i + 1;
        while j < constraints.len() {
            let b = &constraints[j];
            if same_str(a.name, b.name) {
                let mut m = Message::new();
                m.push("model `");
                m.push(model);
                m.push("`: two of its constraints are named `");
                m.push(a.name);
                m.push("`: `");
                m.push_short(a.definition);
                m.push("` and `");
                m.push_short(b.definition);
                m.push(
                    "`, and Postgres refuses a table with both. A CHECK morm writes for a \
                     column (its `_range`, `_shape` or `_rules` CHECK) takes the name a column's \
                     `check` gets on a column whose name ends that way, and a `checks(..)` entry \
                     gets the same name for that `name`: move the column's `check` into \
                     `checks(name = \"..\", sql = \"..\")` with another name, or give the \
                     `checks(..)` entry another name, or rename the column",
                );
                panic!("{}", m.as_str());
            }
            j += 1;
        }
        let mut k = 0;
        while k < indexes.len() {
            if same_str(a.name, indexes[k]) {
                let mut m = Message::new();
                m.push("model `");
                m.push(model);
                m.push("`: `");
                m.push(a.name);
                m.push("` names both an index and the constraint `");
                m.push_short(a.definition);
                m.push("`: give the index another `name`");
                panic!("{}", m.as_str());
            }
            k += 1;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use morm_core::meta::ConstraintKind;

    use super::*;

    const fn check(name: &'static str, definition: &'static str) -> ConstraintMeta {
        ConstraintMeta {
            name,
            kind: ConstraintKind::Check,
            definition,
        }
    }

    // covers: R-0328
    #[test]
    fn long_generated_names_are_fitted_at_compile_time() {
        const RAW: [ConstraintMeta; 2] = [
            check("__CHK_t_a_range__", "CHECK (a > 0)"),
            check(
                "__CHK_a_table_with_a_rather_long_name_for_testing_created_at_rules__",
                "CHECK (b > 0)",
            ),
        ];
        const FIT: &[Fitted; 2] = &fit_all::<2>(&RAW);
        const OUT: [ConstraintMeta; 2] = fitted::<2>(RAW, FIT);
        assert_eq!(OUT[0].name, "__CHK_t_a_range__");
        assert_eq!(OUT[1].name.len(), 63);
        assert_eq!(
            OUT[1].name,
            morm_core::names::fit_name(RAW[1].name).into_owned()
        );
        assert_eq!(OUT[1].definition, "CHECK (b > 0)");
    }

    // covers: R-0329
    #[test]
    fn a_shared_name_panics_naming_both() {
        no_shared_name(
            "T",
            &[check("a", "CHECK (x)"), check("b", "CHECK (y)")],
            &["c"],
        );
        let shared = std::panic::catch_unwind(|| {
            no_shared_name(
                "T",
                &[
                    check("__CHK_t_v_shape__", "CHECK (array_ndims(\"v\") = 1)"),
                    check("__CHK_t_v_shape__", "CHECK (v_shape <> '')"),
                ],
                &[],
            )
        })
        .unwrap_err();
        let message = shared.downcast_ref::<String>().unwrap();
        assert!(message.starts_with(
            "model `T`: two of its constraints are named `__CHK_t_v_shape__`: \
             `CHECK (array_ndims(\"v\") = 1)` and `CHECK (v_shape <> '')`"
        ));
        let with_index = std::panic::catch_unwind(|| {
            no_shared_name("T", &[check("x", "CHECK (1)")], &["y", "x"])
        })
        .unwrap_err();
        assert_eq!(
            with_index.downcast_ref::<String>().unwrap(),
            "model `T`: `x` names both an index and the constraint `CHECK (1)`: give the \
             index another `name`"
        );
        // A long definition is cut, on a character boundary.
        let long: &'static str = "é".repeat(200).leak();
        let cut = std::panic::catch_unwind(|| {
            no_shared_name("T", &[check("x", long), check("x", "y")], &[])
        })
        .unwrap_err();
        assert!(
            cut.downcast_ref::<String>()
                .unwrap()
                .contains("é...` and `y`")
        );
    }
}
