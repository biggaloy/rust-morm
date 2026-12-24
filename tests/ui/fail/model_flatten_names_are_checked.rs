// covers: R-0169, T-0336, R-0128, R-0122
// A flattened column is named `<field>_<column>`, and that name goes through
// the same checks as any other: 63 bytes, lowercase, and one name per
// column across the model. A set's fields take only the options that make
// sense in any model, and `flatten` takes only `name`, the columns' lowercase
// prefix, `was`, and `groups` and `sudo`, which group the whole field.
use morm::{columns, model};
use morm_tests::models::{Address, Int8, Text};

#[model]
pub struct TooLong {
    #[col(pk)]
    pub id: Int8,
    #[col(flatten)]
    pub a_field_name_long_enough_to_push_each_column_past_sixty_three: Address,
}

#[model]
pub struct Upper {
    #[col(pk)]
    pub id: Int8,
    #[col(flatten)]
    #[allow(non_snake_case)]
    pub Shipping: Address,
}

#[model]
pub struct Clash {
    #[col(pk)]
    pub id: Int8,
    pub shipping_city: Text,
    #[col(flatten)]
    pub shipping: Address,
}

#[model]
pub struct WithOptions {
    #[col(pk)]
    pub id: Int8,
    #[col(flatten, sql = "text")]
    pub shipping: Address,
}

#[model]
pub struct UpperPrefix {
    #[col(pk)]
    pub id: Int8,
    #[col(flatten, name = "Ship")]
    pub shipping: Address,
}

#[model]
pub struct PrefixClash {
    #[col(pk)]
    pub id: Int8,
    pub ship_city: Text,
    #[col(flatten, name = "ship")]
    pub shipping: Address,
}

#[columns]
pub struct Keyed {
    #[col(pk)]
    pub id: Int8,
}

fn main() {}
