// covers: R-0176, R-0292
// Each rule takes only the values it can check: `min` and `max` numbers,
// `len` text or a list, `choices` text. Anything else is a compile error
// naming the rule and the type.
use morm::model;

#[model]
pub struct Profile {
    #[col(pk)]
    pub id: i64,
    #[col(min = 1)]
    pub name: String,
    #[col(max = 3)]
    pub scores: Vec<i32>,
    #[col(len = "1..=3")]
    pub count: i32,
    #[col(choices = "1,2")]
    pub level: i64,
    #[col(choices = "a,b")]
    pub tags: Vec<String>,
    #[col(min = 1)]
    pub flag: bool,
}

fn main() {}
