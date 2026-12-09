//! The connection budget function, implemented in step 11 and used by the pool,
//! `morm-admin doctor` and `morm-admin size`.

/// What the budget is worked out from. Step 11 adds the fields its rule reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BudgetInput {}

/// The budget: how many connections each part may use. Step 11 adds the fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Budget {}

/// Works out the connection budget from `input`.
#[expect(unused_variables, reason = "step 11 implements it")]
pub fn connection_budget(input: &BudgetInput) -> Budget {
    unimplemented!("step 11")
}
