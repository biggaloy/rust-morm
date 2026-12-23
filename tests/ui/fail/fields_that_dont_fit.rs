// covers: T-0280, R-1208, R-1214, R-1213
// Step 13: a value bound through a field must fit it, and a field's column
// type is checked through `SqlType`: an `i64` through an `i32` field, an
// `Option` value through a non-`Option` field, a field whose `sql` its type
// doesn't carry (`i32` on `text`, `Vec<f32>` on `vector(3)`, an unknown type
// with no text form, `i32` on a domain made by hand), the same through a type
// alias, and a field of a type with no `SqlType`, each a compile error.
use morm::{Condition, model};

/// An alias, which the checks see through.
pub type Small = i32;

/// A type with no `SqlType`.
#[derive(Clone, Debug, Default)]
pub struct Point {
    pub x: i32,
}

impl serde::Serialize for Point {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.x.serialize(s)
    }
}

#[model]
pub struct Shape {
    #[col(pk)]
    pub id: i64,
    pub small: i32,
    #[col(sql = "text")]
    pub on_text: i32,
    #[col(sql = "vector(3)")]
    pub embedding: Vec<f32>,
    #[col(sql = "my_positive_int")]
    pub on_domain: i32,
    #[col(sql = "text")]
    pub aliased: Small,
    pub at: Point,
}

fn main() {
    // An i64 through an i32 field.
    let _ = Condition::<Shape>::new().by(Shape::F.small, 1_i64);
    // An Option value through a non-Option field.
    let _ = Condition::<Shape>::new().by(Shape::F.small, Some(1_i32));
}
