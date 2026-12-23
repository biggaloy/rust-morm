// covers: R-0141, R-0176, R-0292
// S6-21: a broken rule on a base's field is refused as on a model's own
// field, with the same message, pointing at the rule in the base: bounds
// that let nothing pass, a bound on a type that takes none, and a `clean`
// function of another signature.
use morm::model;

#[morm::base(base = "pk_only")]
pub struct Bounded {
    #[col(min = 5, max = 4)]
    pub qty: i32,
}

#[model(base = Bounded)]
pub struct Order {
    pub total: i64,
}

fn not_text(n: i32) -> morm::Result<i32> {
    Ok(n)
}

#[morm::base(base = "pk_only")]
pub struct Mistyped {
    #[col(min = 1)]
    pub name: String,
    #[col(clean = "not_text")]
    pub nick: String,
}

#[model(base = Mistyped)]
pub struct Person {
    pub age: i32,
}

fn main() {}
