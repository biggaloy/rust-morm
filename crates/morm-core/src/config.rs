//! The config structs, read from `morm.toml` and the environment (`MORM_*`,
//! `DATABASE_URL`) by `morm`, `morm-migrate` and `morm-admin`.
//!
//! Step 10 defines the settings and how they load. Each struct is
//! `#[non_exhaustive]`, so the crates that read it can't build one by hand, and
//! the fields step 10 adds break no code written against it.

/// Everything `morm.toml` and the environment configure.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Config {}
