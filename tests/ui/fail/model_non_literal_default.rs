// covers: T-0011, R-0367, R-0775
// A non-literal default on a non-Option field, with no db_set, not_null or
// no_default, would make the generated Default disagree with the database.
use morm::model;
use morm_tests::models::Text;

#[model]
pub struct Token {
    #[col(sql = "uuid", default = "gen_random_uuid()")]
    pub value: Text,
}

fn main() {}
