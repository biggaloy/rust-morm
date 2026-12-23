// covers: T-0030, R-0330, R-0137, R-0221
// An explicit name Postgres already gives the table's own objects is a
// compile error naming which: the table's name, its key's `{table}_pkey`
// and an identity or `serial` column's `{table}_{column}_seq` (on Postgres
// 18.6 and 17.11, `CREATE INDEX` with each failed with 42P07, and a CHECK
// named `{table}_pkey` with 42710). An explicit foreign key or CHECK name
// over 63 bytes is refused as an index's is, and a unique key whose `UK`
// name is `pkey` would be the primary key's.
use morm::model;

#[model(
    table = "inv",
    indexes(
        index(cols = "x", name = "inv"),
        index(cols = "x", using = "hash", name = "inv_pkey"),
        index(cols = "x", using = "brin", name = "inv_id_seq"),
        index(cols = "x", using = "gist", name = "inv_s_seq"),
    )
)]
pub struct Inv {
    #[col(pk, identity)]
    pub id: i64,
    #[col(sql = "serial")]
    pub s: i32,
    #[col(check = "x > 0", check_name = "inv_pkey")]
    pub x: i32,
}

#[model]
pub struct Parent {
    #[col(pk)]
    pub id: i64,
}

#[model(checks(
    constraint = "a_table_check_name_that_is_far_too_long_for_postgres_to_keep_whole",
    sql = "true"
))]
pub struct TooLong {
    #[col(pk)]
    pub id: i64,
    #[col(
        fk = Parent::id,
        fk_name = "a_foreign_key_name_that_is_far_too_long_for_postgres_to_keep_whole"
    )]
    pub parent: i64,
}

#[model]
pub struct PkeyKey {
    #[col(pk)]
    pub id: i64,
    #[col(unique)]
    pub pkey: i64,
}

fn main() {}
