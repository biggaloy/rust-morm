// covers: R-0128
// Postgres would silently cut a name over 63 bytes, so it's a compile error.
use morm::model;
use morm_tests::models::Int8;

#[model(table = "a_table_name_that_goes_on_and_on_well_past_the_sixty_three_bytes")]
pub struct Long {
    #[col(name = "a_column_name_that_goes_on_and_on_well_past_the_sixty_three_bytes")]
    pub id: Int8,
}

fn main() {}
