// covers: T-0280, R-1208, R-1212
// Step 13 (S13-4): a Postgres built-in type morm maps nothing to, whose text
// input cuts or rounds with no error, isn't a type morm doesn't know, so a
// string field may not sit on it; and an `sql` that isn't one column type is
// refused. Each error names the field, its type as written and the `sql`.
use std::borrow::Cow;

use morm::model;

#[model]
pub struct Cuts {
    #[col(pk)]
    pub id: i64,
    // 'abc' stores 'a'.
    #[col(sql = "\"char\"")]
    pub flag: String,
    // Keeps 63 bytes.
    #[col(sql = "name")]
    pub label: Box<str>,
    // Rounds to the locale's fraction digits.
    #[col(sql = "money")]
    pub price: String,
    // Rounds past the microsecond.
    #[col(sql = "interval")]
    pub wait: Option<String>,
    #[col(sql = "time with time zone")]
    pub at: Cow<'static, str>,
    // Each element alike.
    #[col(sql = "\"char\"[]")]
    pub flags: Vec<String>,
    #[col(sql = "pg_catalog.name")]
    pub other: String,
    // S13-15: Postgres's own name for a built-in's array is that array,
    // refused or carried as it would be: `tstzrange[]`, which a string
    // doesn't carry, rounds a bound past the microsecond.
    #[col(sql = "_tstzrange")]
    pub spans: String,
    // `cid[]`: '-1' stores 4294967295.
    #[col(sql = "_cid")]
    pub cids: Vec<String>,
    // A system catalog's row type is a built-in too: its `name` attributes
    // keep 63 bytes.
    #[col(sql = "pg_class")]
    pub class: String,
}

#[model]
pub struct NotOneType {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "text not null")]
    pub a: String,
    #[col(sql = "text collate \"C\"")]
    pub b: String,
    #[col(sql = "numeric(12,2) not null")]
    pub c: morm::Decimal,
    #[col(sql = "ltree default ''")]
    pub d: String,
}

fn main() {}
