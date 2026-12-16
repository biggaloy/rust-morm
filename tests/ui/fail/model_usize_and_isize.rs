// covers: T-0024, R-0200, R-0763
// `usize` and `isize` are compile errors, because their size depends on the
// machine: `#[model]` names the field, in an `Option` or a `Vec` too, and
// through a type alias they have no `SqlType`.
use morm::model;

#[model]
pub struct Counts {
    #[col(pk)]
    pub id: i64,
    pub n: usize,
    pub delta: Option<isize>,
    pub many: Vec<usize>,
}

type Len = usize;

#[model]
pub struct Aliased {
    #[col(pk)]
    pub id: i64,
    pub len: Len,
}

fn main() {}
