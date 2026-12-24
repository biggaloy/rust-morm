// Step 56, fix 1's question 2 (a): a `PgDomain` over a list type, such as
// `Tags(Vec<String>)` over `text[]`, is a scalar field, and a list of one,
// or of a domain over one, would be a list of lists: a compile error naming
// the domain, never the generic "list of lists" one.
// covers: R-1241, T-0344
use morm::PgDomain;

#[derive(PgDomain, Clone, Debug, Default, PartialEq)]
pub struct Tags(pub Vec<String>);

#[derive(PgDomain, Clone, Debug, Default, PartialEq)]
#[pg_type(name = "short_tags")]
pub struct ShortTags(pub Tags);

#[morm::model(table = "tagged")]
pub struct Tagged {
    #[col(pk)]
    pub id: i64,
    pub tags: Tags,
    pub short: Option<ShortTags>,
    pub many: Vec<Tags>,
}

#[morm::model(table = "shorts")]
pub struct Shorts {
    #[col(pk)]
    pub id: i64,
    pub many: Vec<ShortTags>,
}

fn main() {}
