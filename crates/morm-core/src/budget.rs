//! The connection budget function, used by the pool, `morm-admin doctor` and
//! `morm-admin size` (R-0648 to R-0653), and the sizing rule behind it
//! (R-0645, R-0646).
//!
//! At startup morm reads `max_connections` and the reserved slots, then
//! works out
//!
//! ```text
//! budget = (max_connections - reserved - safety margin) / processes
//! ```
//!
//! Pools open in one process share it. A pool whose `min` or `max` exceeds
//! what's left is lowered, with a warning.

use std::time::Duration;

/// The safety margin: connections left for what morm can't see, such as
/// other apps, `psql` sessions and monitoring on the same server (R-0653).
pub const SAFETY_MARGIN: u32 = 5;

/// What the budget is worked out from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BudgetInput {
    /// The server's `max_connections`.
    pub max_connections: u32,
    /// The slots ordinary roles can't use: `superuser_reserved_connections`
    /// plus, from Postgres 16, `reserved_connections`.
    pub reserved: u32,
    /// `[pool] processes`: app processes sharing this database, at least 1.
    pub processes: u32,
}

impl BudgetInput {
    /// The input for a server with `max_connections` and `reserved` slots,
    /// shared by `processes` app processes.
    pub fn new(max_connections: u32, reserved: u32, processes: u32) -> BudgetInput {
        BudgetInput {
            max_connections,
            reserved,
            processes,
        }
    }
}

/// The budget: how many connections each app process may use, with what it
/// was worked out from, for messages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Budget {
    /// The server's `max_connections`.
    pub max_connections: u32,
    /// The reserved slots.
    pub reserved: u32,
    /// The safety margin, [`SAFETY_MARGIN`].
    pub margin: u32,
    /// The app processes sharing the server.
    pub processes: u32,
    /// Connections one process may hold across all its pools on this
    /// server: `(max_connections - reserved - margin) / processes`, rounded
    /// down, and 0 when nothing is left.
    pub per_process: u32,
}

/// Works out the connection budget from `input` (R-0649).
pub fn connection_budget(input: &BudgetInput) -> Budget {
    let processes = input.processes.max(1);
    let usable = input
        .max_connections
        .saturating_sub(input.reserved)
        .saturating_sub(SAFETY_MARGIN);
    Budget {
        max_connections: input.max_connections,
        reserved: input.reserved,
        margin: SAFETY_MARGIN,
        processes,
        per_process: usable / processes,
    }
}

/// About how many connections a load needs (R-0645): queries per second
/// times the seconds each query holds a connection, rounded up, so 2,000
/// queries a second each holding one for 5 ms need about 10.
///
/// `cpu_bound_cores`, when every query is CPU-bound, is how many CPU cores
/// the server has free: only that many queries run at once, so more
/// connections only move the queue into Postgres and add contention and
/// memory, and the answer is no more than that (R-0646). Pass `None` when
/// queries also wait on disk, locks or a slow network, where extra
/// connections do help.
///
/// A load that needs any connection needs at least 1.
pub fn connections_needed(
    queries_per_second: f64,
    hold: Duration,
    cpu_bound_cores: Option<u32>,
) -> u32 {
    let busy = queries_per_second * hold.as_secs_f64();
    let needed = if busy.is_finite() && busy > 0.0 {
        // Rounded to a microsecond's worth first, so 2,000 x 0.005 is 10,
        // not 10.000000000000002 rounded up to 11.
        let busy = (busy * 1e6).round() / 1e6;
        if busy >= f64::from(u32::MAX) {
            u32::MAX
        } else {
            (busy.ceil() as u32).max(1)
        }
    } else {
        0
    };
    match cpu_bound_cores {
        Some(cores) => needed.min(cores.max(1)),
        None => needed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0648, R-0649, R-0652
    #[test]
    fn the_budget_is_what_the_server_leaves_shared_by_the_processes() {
        // R-0652's example: 100 - 3 - 5 = 92.
        let b = connection_budget(&BudgetInput::new(100, 3, 1));
        assert_eq!(
            b,
            Budget {
                max_connections: 100,
                reserved: 3,
                margin: 5,
                processes: 1,
                per_process: 92,
            }
        );
        // Shared by processes, rounded down.
        assert_eq!(
            connection_budget(&BudgetInput::new(100, 3, 2)).per_process,
            46
        );
        assert_eq!(
            connection_budget(&BudgetInput::new(100, 3, 3)).per_process,
            30
        );
        // Postgres 16's reserved_connections is counted with the superuser
        // slots by the caller.
        assert_eq!(
            connection_budget(&BudgetInput::new(200, 3 + 10, 1)).per_process,
            182
        );
        // A server too small to leave anything gives 0, never an underflow,
        // and 0 processes counts as 1.
        assert_eq!(connection_budget(&BudgetInput::new(6, 3, 1)).per_process, 0);
        assert_eq!(connection_budget(&BudgetInput::new(0, 3, 0)).per_process, 0);
        assert_eq!(connection_budget(&BudgetInput::new(20, 0, 0)).processes, 1);
    }

    // covers: R-0645, R-0646
    #[test]
    fn connections_needed_is_rate_times_hold_capped_by_free_cores_when_cpu_bound() {
        // R-0645's example.
        assert_eq!(
            connections_needed(2000.0, Duration::from_millis(5), None),
            10
        );
        assert_eq!(
            connections_needed(2001.0, Duration::from_millis(5), None),
            11
        );
        assert_eq!(
            connections_needed(100.0, Duration::from_millis(50), None),
            5
        );
        assert_eq!(connections_needed(1.0, Duration::from_millis(1), None), 1);
        assert_eq!(connections_needed(0.0, Duration::from_millis(5), None), 0);
        assert_eq!(
            connections_needed(f64::NAN, Duration::from_millis(5), None),
            0
        );
        assert_eq!(
            connections_needed(1e12, Duration::from_secs(10), None),
            u32::MAX
        );
        // R-0646: CPU-bound, no more than the free cores help.
        assert_eq!(
            connections_needed(2000.0, Duration::from_millis(5), Some(4)),
            4
        );
        assert_eq!(
            connections_needed(2000.0, Duration::from_millis(5), Some(16)),
            10
        );
        assert_eq!(
            connections_needed(2000.0, Duration::from_millis(5), Some(0)),
            1
        );
    }
}
