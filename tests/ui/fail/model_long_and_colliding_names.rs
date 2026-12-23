// covers: T-0030, R-0329, R-0330, R-0328
// An explicit name over 63 bytes is a compile error (R-0330), and so is a
// generated name used twice in one model, such as two partial indexes on one
// column, which asks for an explicit `name` (R-0329); an explicit name used
// twice too. A CHECK morm generates for a column (here step 05's `_range`
// CHECK on `v`) that takes the name of a `check` on a column called
// `v_range` is refused naming both (S5-19, S9-7).
use morm::model;

#[model(indexes(index(
    name = "an_index_name_that_is_much_longer_than_sixty_three_bytes_in_all_of_it",
    cols = "a"
)))]
pub struct TooLong {
    #[col(pk)]
    pub id: i64,
    pub a: i32,
}

#[model(indexes(
    index(cols = "a", filter = "a > 0"),
    index(cols = "a", filter = "a < 0"),
))]
pub struct TwoPartial {
    #[col(pk)]
    pub id: i64,
    pub a: i32,
}

#[model(indexes(index(name = "same", cols = "a"), index(name = "same", cols = "b")))]
pub struct SameName {
    #[col(pk)]
    pub id: i64,
    pub a: i32,
    pub b: i32,
}

#[model(checks(name = "a", sql = "a > 0"))]
pub struct CheckTwice {
    #[col(pk)]
    pub id: i64,
    #[col(check = "a < 10")]
    pub a: i32,
}

#[model]
pub struct GeneratedClash {
    #[col(pk)]
    pub id: i64,
    pub v: u8,
    #[col(check = "v_range > 0")]
    pub v_range: i32,
}

fn main() {}
