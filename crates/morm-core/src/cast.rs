//! The cast-name function: a column's SQL type to the cast morm writes for a
//! parameter bound through it, with no length, precision or scale (`char(n)` to
//! `bpchar`, `bit(n)` to `varbit`, `varchar(5)` to `varchar`, `numeric(10,2)`
//! to `numeric`). `#[model]` and `sql!` call it while they expand, and
//! `check_schema` calls it at startup.

use std::borrow::Cow;

/// The cast for a value of SQL type `sql_type`, such as `"char(5)"` to
/// `"bpchar"`. A list's cast is this with `[]` after it.
#[expect(unused_variables, reason = "step 13 implements it")]
pub fn cast_name(sql_type: &str) -> Cow<'_, str> {
    unimplemented!("step 13")
}
