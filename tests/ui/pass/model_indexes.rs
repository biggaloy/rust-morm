// covers: R-0317, R-0141, R-0164, R-0221, R-0144
// Indexes that differ in `using`, `ops`, `filter`, `expr`, `include` or a
// column's sort order (one that isn't the other read backwards) compile; a base works from a module path, two bases of one name in one
// crate both work, and a base's unique column is a unique key of the model;
// `flatten` still embeds a column set beside a base.
use morm::{UniqueKey, model};

#[model(indexes(
    index(cols = "a"),
    index(cols = "a", using = "hash"),
    index(cols = "j", using = "gin", ops = "jsonb_path_ops"),
    index(cols = "j", using = "gin", name = "j_default_ops"),
    index(cols = "a", filter = "a > 0", name = "a_positive"),
    index(expr = "a + 1"),
    index(cols = "a", include = "b", name = "a_with_b"),
    index(cols = "a, b"),
    index(cols = "a, b DESC", name = "a_b_desc"),
    index(cols = "a DESC NULLS LAST, b DESC NULLS LAST", name = "a_b_desc_nulls_last"),
    index(cols = "id DESC NULLS LAST", name = "id_desc_nulls_last"),
))]
pub struct Allowed {
    #[col(pk)]
    pub id: i64,
    pub a: i32,
    pub b: i32,
    pub j: serde_json::Value,
}

mod one {
    #[morm::base]
    pub struct Coded {
        #[col(unique)]
        pub code: String,
    }
}

mod two {
    #[morm::base]
    pub struct Coded {
        pub other: String,
    }
}

#[morm::columns]
pub struct Address {
    pub city: String,
}

#[model(base = one::Coded)]
pub struct First {
    #[col(pk)]
    pub id: i64,
    #[col(flatten)]
    pub home: Address,
}

#[model(base = two::Coded)]
pub struct Second {
    #[col(pk)]
    pub id: i64,
}

fn conflict<M, K: UniqueKey<M>>(_: K) -> &'static str {
    K::CONFLICT
}

fn main() {
    let first = First {
        code: String::new(),
        id: 1,
        home: Address::__morm_new("x".into()),
    };
    let _ = (first.code, first.home.city, Second::new(String::new(), 2).other);
    assert_eq!(conflict(First::F.code), "(\"code\")");
    assert_eq!(conflict(First::UK.code), "(\"code\")");
}
