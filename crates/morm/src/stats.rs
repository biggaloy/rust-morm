//! `PoolStats`: the pool's counters, read by the pool, `db.hold()` and
//! PgBouncer, locks, the outbox and telemetry.

use std::time::Duration;

/// A snapshot of the pool's counters. Each counts since the pool started,
/// unless it says it's a size or a setting.
///
/// `#[non_exhaustive]`: the step that adds a counter adds a field, which
/// breaks no code reading the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PoolStats {
    /// Connections replaced because their statement generation was stale.
    pub replaced_stale_generation: u64,
    /// Cached statements found stale and evicted.
    pub stale_statements: u64,
    /// Pending statements run unnamed, straight to Postgres.
    pub pending_unnamed_direct: u64,
    /// Pending statements run unnamed, behind a pooler.
    pub pending_unnamed_pooler: u64,
    /// Epochs the stale-session machine started.
    pub stale_epochs: u64,
    /// Connections replaced because the stale-session machine said so.
    pub stale_replacements: u64,
    /// Pool-wide actions the stale-session machine took.
    pub pool_actions_taken: u64,
    /// Pool-wide actions the stale-session machine deferred.
    pub pool_actions_deferred: u64,
    /// Salts added to the statement generation's marker, after DDL made
    /// outside morm.
    pub salts_added: u64,
    /// Markers adopted from the database.
    pub markers_adopted: u64,
    /// The pending table's size now.
    pub pending_entries: usize,
    /// The cool-down table's size now.
    pub cool_down_entries: usize,
    /// The pool's current marker, `g<n>` or `g<n>.<salt>`, or `None` when the
    /// statement caches carry none.
    pub marker: Option<String>,
    /// The `stale_cooldown` setting in force: the window for pool-wide stale
    /// repairs and the cool-down.
    pub stale_cooldown: Duration,
    /// The `stale_cooldown_max` setting in force: how many statements the
    /// cool-down holds.
    pub stale_cooldown_max: usize,
    /// The `stale_pending_expiry` setting in force: how long a pending entry
    /// lasts, or `None` when pending entries are off (`"off"` or `"0s"`).
    pub stale_pending_expiry: Option<Duration>,
    /// The `stale_pending_max` setting in force: how many pending entries the
    /// pool holds; `0` turns them off.
    pub stale_pending_max: usize,
}
