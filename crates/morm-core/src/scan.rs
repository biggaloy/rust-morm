//! The SQL text scanner. It renumbers each `$n` in a fragment so fragments can
//! be joined, and writes each parameter's cast as `($n::cast)` (DH2), skipping
//! string literals, quoted names, comments and dollar-quoted bodies.

use std::fmt;

/// Why a fragment couldn't be scanned.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScanError {
    /// `$n` names a parameter the fragment wasn't given.
    UnknownParameter {
        /// The `n` written.
        number: u32,
        /// How many parameters the fragment has.
        given: usize,
    },
    /// A literal, quoted name, comment or dollar-quoted body isn't closed.
    Unterminated,
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::UnknownParameter { number, given } => write!(
                f,
                "${number} names a parameter the fragment doesn't have ({given} given)"
            ),
            ScanError::Unterminated => {
                f.write_str("a literal, quoted name, comment or dollar-quoted body isn't closed")
            }
        }
    }
}

impl std::error::Error for ScanError {}

/// Appends `fragment` to `out`, its `$1` renumbered `$first`, `$2`
/// `$first + 1` and so on, each written `($n::cast)` with `casts[n - 1]`.
/// Returns the number the next fragment's first parameter takes.
#[expect(unused_variables, reason = "step 14 implements it")]
#[expect(clippy::ptr_arg, reason = "step 14 appends to `out`")]
pub fn scan_fragment(
    fragment: &str,
    first: u32,
    casts: &[&str],
    out: &mut String,
) -> Result<u32, ScanError> {
    unimplemented!("step 14")
}
