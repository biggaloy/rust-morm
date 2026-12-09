//! Procedural macros for morm.
//!
//! Step 03 freezes two things here that the model steps share:
//!
//! - [`ir`], the field IR: the parsed form of `#[model]`, `#[view]` and their
//!   fields' `#[col]`, which every model step reads.
//! - [`expand`], the expansion layout: `#[model]` runs one module per feature,
//!   listed in [`expand::FEATURES`], so a model step adds its module and one
//!   line there, and doesn't edit a shared function.
//!
//! Step 04 adds `#[model]` itself, the first caller of both.

// Step 04's #[model] is the first caller; until then only the tests use them.
#[cfg_attr(not(test), expect(dead_code, reason = "step 04's #[model] calls it"))]
mod expand;
#[cfg_attr(not(test), expect(dead_code, reason = "step 04's #[model] calls it"))]
mod ir;
