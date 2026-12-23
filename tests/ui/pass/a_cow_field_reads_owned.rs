// covers: R-1213, R-1208, R-0186
//! Step 13 (S13-5): a `Cow<'static, str>` field, which a row can't lend to,
//! compiles and reads as `Cow::Owned`, on its own column and on an explicit
//! `sql`, alone, in an `Option` and in a list. `Box<str>` takes `text` with no
//! `sql`, as `String` does, and so does `Cow<str>` (R-0186).
#![deny(warnings, missing_docs)]

use std::borrow::Cow;

use morm::model;

/// Each form.
#[model]
pub struct Note {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// On `text`.
    #[col(sql = "text")]
    pub body: Cow<'static, str>,
    /// On `varchar(20)`, nullable.
    #[col(sql = "varchar(20)")]
    pub title: Option<Cow<'static, str>>,
    /// A list of them.
    #[col(sql = "text[]")]
    pub tags: Vec<Cow<'static, str>>,
    /// `Box<str>` with no `sql`.
    pub summary: Box<str>,
    /// With no `sql`: `text`, as `String`.
    pub plain: Cow<'static, str>,
}

fn main() {
    let n = Note::default();
    assert!(n.body.is_empty() && n.tags.is_empty());
}
