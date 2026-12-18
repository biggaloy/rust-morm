// covers: R-0224, R-0304, R-0305, R-0306, R-0307, R-0308, R-0309, R-0312, R-0164
// What Postgres would refuse, or what names nothing, fails at compile time:
// an unknown column in `cols`, `include` or `ordering`; neither or both of
// `cols` and `expr`; an unknown method; `unique` on any method but btree;
// `include` on hash; `DESC` on gin; several columns on hash; `deferrable` or
// `nulls_not_distinct` without `unique`; a deferrable unique index (with a
// `filter`); `deferrable` on a field with neither `unique` nor `fk`.
use morm::model;

#[model(
    ordering = "nope",
    indexes(
        index(cols = "missing"),
        index(cols = "a", include = "gone"),
        index(using = "btree"),
        index(cols = "a", expr = "a + 1"),
        index(cols = "a", using = "rtree"),
        index(cols = "a", unique, using = "hash"),
        index(cols = "a", using = "hash", include = "b"),
        index(cols = "j DESC", using = "gin"),
        index(cols = "a, b", using = "hash"),
        index(cols = "b", deferrable),
        index(cols = "b", nulls_not_distinct),
        index(cols = "b", unique, deferrable, filter = "b > 0"),
        index(cols = "a sideways"),
    )
)]
pub struct Refused {
    #[col(pk)]
    pub id: i64,
    pub a: i32,
    pub b: i32,
    pub j: serde_json::Value,
    #[col(deferrable)]
    pub c: i32,
}

fn main() {}
