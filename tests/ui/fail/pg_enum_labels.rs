// Step 56, T-0150 (R-0977, R-0979): a PgEnum with duplicate labels, an empty
// label, a label over 63 bytes, a label starting `_morm_` (given by `value`
// or made from the variant's name), a variant that isn't a unit variant, two
// `unknown` variants, or an `unknown` variant that also has `value`, `was` or
// `deprecated` doesn't compile, each naming the variant.
// covers: T-0150, R-0977, R-0979
use morm::PgEnum;

#[derive(PgEnum)]
enum Duplicate {
    Paid,
    #[pg_enum(value = "paid")]
    Settled,
}

#[derive(PgEnum)]
enum Empty {
    #[pg_enum(value = "")]
    Nothing,
}

#[derive(PgEnum)]
enum Long {
    #[pg_enum(value = "a_label_that_is_far_too_long_for_postgres_which_takes_63_bytes_x")]
    Long,
}

#[derive(PgEnum)]
enum ReservedValue {
    #[pg_enum(value = "_morm_retired")]
    Old,
}

#[derive(PgEnum)]
#[allow(non_camel_case_types)]
enum ReservedName {
    _morm_old,
}

#[derive(PgEnum)]
enum NotUnit {
    Paid(u32),
}

#[derive(PgEnum)]
enum TwoUnknown {
    #[pg_enum(unknown)]
    One,
    #[pg_enum(unknown)]
    Two,
}

#[derive(PgEnum)]
enum UnknownValue {
    #[pg_enum(unknown, value = "other")]
    Other,
}

#[derive(PgEnum)]
enum UnknownWas {
    #[pg_enum(unknown, was = "other")]
    Other,
}

#[derive(PgEnum)]
enum UnknownDeprecated {
    #[pg_enum(unknown, deprecated)]
    Other,
}

fn main() {}
