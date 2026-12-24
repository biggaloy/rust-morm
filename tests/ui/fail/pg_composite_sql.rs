// Step 56, S56-12: `#[pg_composite(sql = "..")]` names a field's attribute
// type, checked at compile time against the field's type as a model field's
// `sql` is (step 05's and step 13's rules). Each case here is one Postgres
// would narrow with no error on the write: an instant on a `date` or a `time`
// attribute, a `time` on `timetz`, and the shape and integer rules besides.
// The key is refused on the struct, and any other key on a field.
// covers: R-1308, T-0346
use morm::PgComposite;

#[derive(PgComposite, Clone, Debug)]
struct Narrow {
    #[pg_composite(sql = "date")]
    at: morm::Timestamp,
    #[pg_composite(sql = "time")]
    odt: time::OffsetDateTime,
    #[pg_composite(sql = "timetz")]
    clock: time::Time,
    #[pg_composite(sql = "date")]
    pdt: Option<time::PrimitiveDateTime>,
    #[pg_composite(sql = "int4")]
    n: i64,
    #[pg_composite(sql = "int4")]
    list: Vec<i32>,
    #[pg_composite(sql = "date[]")]
    day: time::Date,
}

#[derive(PgComposite, Clone, Debug)]
struct NotOneType {
    #[pg_composite(sql = "text not null")]
    s: String,
}

#[derive(PgComposite, Clone, Debug)]
#[pg_composite(sql = "text")]
struct OnTheStruct {
    s: String,
}

#[derive(PgComposite, Clone, Debug)]
struct OtherKey {
    #[pg_composite(name = "s")]
    s: String,
}

#[derive(PgComposite, Clone, Debug)]
struct Twice {
    #[pg_composite(sql = "text", sql = "text")]
    s: String,
}

fn main() {}
