// covers: T-0023, R-0201
// A `Vec<u8>` compiles only on `bytea`, in any spelling, or on an integer
// array the integer rules read, such as `int2[]` or Postgres's `_int2` (the
// owner's answers to step 05's check 4 and step 13's open question 3, S5-20).
// An `_int2` or `_int4` outside `pg_catalog`, which isn't the built-in, a
// domain (`sql` text can't say what a domain is over), `text`, `jsonb` and
// every other type are compile errors naming the field, `Option<Vec<u8>>`
// and a type alias too.
use morm::model;

type Bytes = Vec<u8>;

#[model(no_default)]
pub struct Blobs {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "myschema._int2")]
    pub underscore_int2: Vec<u8>,
    #[col(sql = "\"_INT4\"")]
    pub underscore_int4: Option<Vec<u8>>,
    #[col(sql = "text")]
    pub on_text: Vec<u8>,
    #[col(sql = "jsonb")]
    pub on_jsonb: Bytes,
    #[col(sql = "bytea_domain")]
    pub on_a_domain: Vec<u8>,
    #[col(sql = "\"BYTEA\"")]
    pub quoted_upper: Vec<u8>,
}

fn main() {}
