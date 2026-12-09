//! `PoolStats`: the pool's counters, read by the pool, `db.hold()` and
//! PgBouncer, locks, the outbox and telemetry.

use std::panic::Location;
use std::time::Duration;

/// A snapshot of the pool's counters, from `db.pool_stats()`. Each counts
/// since the pool started, unless it says it's a size, a setting or a list.
///
/// Every counter the plan names is a field here now, so steps that run side by
/// side, such as the outbox (step 27) filling its three and telemetry (step 47)
/// publishing them, share one frozen shape. Each field names the step that
/// fills it; until then it stays at its default. `#[non_exhaustive]`, so
/// another field can be added later without breaking code that reads these.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PoolStats {
    // The pool (R-0647, step 11): plain atomic counters, always on.
    /// The total time tasks have waited for a connection.
    pub wait_time: Duration,
    /// Connections checked out now.
    pub busy: usize,
    /// Connections open and free now.
    pub idle: usize,
    /// Tasks waiting for a connection now.
    pub waiting: usize,
    /// Connections the pool has open now, busy or idle: its size.
    pub size: usize,

    // Held connections (R-0647 step 11, R-0700 step 12).
    /// Each connection held now by `db.hold()`, oldest first. Its length is
    /// the number of holds.
    pub holds: Vec<HoldStat>,

    // Locks and timeouts (R-0474, step 22).
    /// Deadlocks reported (`40P01`).
    pub deadlocks: u64,
    /// Transactions and single statements run again after a serialization
    /// failure, a deadlock or `SchemaChanged`.
    pub retries: u64,
    /// Locks not granted within `lock_timeout` (`55P03`).
    pub lock_timeouts: u64,
    /// Second connections refused on a task with `NestedConnection`.
    pub nested_connection_errors: u64,

    // The outbox (R-0515, step 27), from the worker's last poll; compiled out
    // with the outbox.
    /// Events waiting to be delivered.
    #[cfg(feature = "outbox")]
    pub outbox_pending: u64,
    /// Events marked `failed` after `max_attempts`, kept.
    #[cfg(feature = "outbox")]
    pub outbox_failed: u64,
    /// How long the oldest pending event has waited, or `None` when none is
    /// pending or the worker hasn't polled yet.
    #[cfg(feature = "outbox")]
    pub outbox_oldest_pending_age: Option<Duration>,

    // Stale statements and sessions (SD, MA, MB, steps 11 and 14).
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

/// One connection held by `db.hold()`, in [`PoolStats::holds`] (R-0700, step
/// 12): its age and where it was created. `#[non_exhaustive]`, as
/// [`PoolStats`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HoldStat {
    /// How long it has been held.
    pub age: Duration,
    /// Where it was created: the file, line and column of the `db.hold()` or
    /// `db.hold_options()..hold()` call, which are `#[track_caller]`, so this
    /// costs nothing at run time (owner decision, "Step 03's question 14").
    pub created_at: &'static Location<'static>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_pool_counts_nothing() {
        let stats = PoolStats::default();
        assert_eq!((stats.busy, stats.idle, stats.size), (0, 0, 0));
        assert!(stats.holds.is_empty());
        assert_eq!((stats.deadlocks, stats.retries), (0, 0));
        #[cfg(feature = "outbox")]
        assert_eq!(
            (
                stats.outbox_pending,
                stats.outbox_failed,
                stats.outbox_oldest_pending_age
            ),
            (0, 0, None)
        );
        let hold = HoldStat {
            age: Duration::from_secs(1),
            created_at: Location::caller(),
        };
        let copy = hold.clone();
        assert_eq!(copy.age, Duration::from_secs(1));
        assert_eq!(copy.created_at.file(), file!());
    }
}
