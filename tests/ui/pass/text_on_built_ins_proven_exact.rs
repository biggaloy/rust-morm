// covers: T-0280, R-1208
//! Step 13 (S13-4): a string field sits on the built-in types morm maps
//! nothing to whose text input refuses what it can't hold (`xml`, `bit`,
//! `varbit`, `macaddr`, `pg_lsn`), and on any type that isn't a built-in: an
//! extension's type, a domain, a type in another schema, schema-qualified or
//! quoted.
#![deny(warnings, missing_docs)]

use morm::model;

/// Each of them.
#[model]
pub struct Proven {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// `xml`.
    #[col(sql = "xml")]
    pub doc: String,
    /// `bit(8)`, cast as `varbit`.
    #[col(sql = "bit(8)")]
    pub flags: String,
    /// `varbit(4)`.
    #[col(sql = "bit varying(4)")]
    pub mask: Box<str>,
    /// `macaddr`.
    #[col(sql = "macaddr")]
    pub mac: Option<String>,
    /// `pg_lsn`.
    #[col(sql = "pg_lsn")]
    pub lsn: String,
    /// A list of `xml`.
    #[col(sql = "xml[]")]
    pub docs: Vec<String>,
    /// An extension's type.
    #[col(sql = "ltree")]
    pub path: String,
    /// A domain.
    #[col(sql = "public.short_name")]
    pub short: String,
    /// A type of the user's named as a built-in is, in its own schema.
    #[col(sql = "app.name")]
    pub named: String,
    /// A quoted name in another case.
    #[col(sql = "\"Money\"")]
    pub money: String,
}

fn main() {}
