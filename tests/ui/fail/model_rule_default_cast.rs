// covers: R-0292, R-0302
// A literal cast to the column's own type, `'x'::T`, `CAST('x' AS T)` or
// `T 'x'` in any spelling of `T`, is checked against the rules as the
// literal inside (S9-12), a cast to `varchar(n)` cut as Postgres cuts it.
// Beside a rule, a cast to another type, a chain of casts, a cast of
// something other than one literal, and a number cast to a `numeric(p, s)`
// whose scale rounds it are refused, saying why. With no `sql`, the cast
// must name the column the field's type maps to.
use morm::model;

#[model]
pub struct Casts {
    #[col(pk)]
    pub id: i64,
    #[col(default = "'0'::integer", min = 1, db_check)]
    pub cast_int: Option<i32>,
    #[col(sql = "int4", default = "CAST('0' AS pg_catalog.int4)", min = 1)]
    pub cast_form: Option<i32>,
    #[col(sql = "integer", default = "int '0'", min = 1)]
    pub typed_form: Option<i32>,
    #[col(sql = "varchar(3)", default = "'xyzw'::character varying(3)", choices = "xyzw")]
    pub cut: Option<String>,
    #[col(sql = "text", default = "'5'::numeric", choices = "5")]
    pub other_type: Option<String>,
    #[col(sql = "integer", default = "'5'::text::integer", min = 1)]
    pub chain: Option<i32>,
    #[col(sql = "numeric(5,1)", default = "'0.25'::numeric(5,1)", max = 1)]
    pub rounded: Option<f64>,
}

// What the field's type decides is a const assertion: a list's `len`, and
// with no `sql`, whether the cast names the column the type maps to.
#[model]
pub struct CastsByType {
    #[col(pk)]
    pub id: i64,
    #[col(default = "'{}'::text[]", len = "1..", db_check)]
    pub cast_list: Option<Vec<String>>,
    #[col(default = "'5'::bigint", min = 1)]
    pub other_than_its_own: Option<i32>,
    #[col(default = "'5'::int4", min = 1)]
    pub its_own: Option<i32>,
}

fn main() {}
