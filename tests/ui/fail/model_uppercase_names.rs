// covers: T-0022, R-0122, R-0121
// An uppercase letter in `table` or `name`, or in a field's own name, without
// `keep_case`, is a compile error.
use morm::model;
use morm_tests::models::Int8;

#[model(table = "Users")]
pub struct User {
    pub id: Int8,
}

#[model]
pub struct Account {
    #[col(name = "userID")]
    pub user_id: Int8,
}

#[model]
#[allow(non_snake_case)]
pub struct Session {
    pub userId: Int8,
}

fn main() {}
