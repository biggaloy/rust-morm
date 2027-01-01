# Dependabot PRs #36, #37 and #38 (2027-01-01)

Checked against `origin/main` `1de50ce`. Each PR changes only `Cargo.lock`, adds no crate to it, and its checksums match the published files.

| PR | Bump | Head checked | CI | Verdict |
|---|---|---|---|---|
| #36 | trybuild 1.0.127 to 1.0.128 | `f7a68b054d6f377596f1c21418c1f2a61da1b36e` | green, on current main | **pass** |
| #37 | inventory 0.3.25 to **0.3.29** (opened as 0.3.27) | `219fc3b1b0ecaa07fcb786131cafc9e75f799445` | green, on current main | **pass** |
| #38 | tokio 1.54.2 to 1.55.0, mio 1.2.4 to 1.2.6 | `20fac92284cde9fcdfbc531e317ccccc1e51803c` | green, but on `4e93cae`, 28 commits behind | **code passes; not rebased** (see below) |

None of the versions is yanked or has an advisory on OSV. Each was published by the account that published the earlier ones. None has a build script. Their minimum Rust versions (1.88, 1.68, 1.85, mio 1.71) are under the workspace's 1.99.1.

## #36 trybuild

The code change is one type: Cargo.toml values are held as `toml::Value` instead of `serde_json::Value`. Test-only, behind morm-tests' `ui` feature.

## #37 inventory

- **The version changed.** The rebase moved the PR from 0.3.27 to 0.3.29; the branch name still says 0.3.27.
- **Don't merge 0.3.27 if it comes back.** Its `submit!` emits `#[allow(unexpected_cfgs)]`, so `morm-mgr` doesn't build when a model's crate has `#![forbid(unexpected_cfgs)]` (E0453). Run on the `tests/mgr` fixture with that line added to `audit`: 0.3.27 fails; 0.3.25, 0.3.26, 0.3.28 and 0.3.29 build. 0.3.25 and 0.3.29 list all five models (the manifest wasn't compared for the other two).
- 0.3.29 moves the choice of link section from the user's crate into inventory's own macros. On Linux the section is still `.init_array`. Registration is covered by CI's unit job: morm-admin's tests build the fixture with the repository's `Cargo.lock`.
- **Left for the coordinator:** `crates/morm/Cargo.toml` asks for `0.3.25`, so an app whose lock already holds 0.3.27 still hits the error. Raising the minimum to 0.3.28 or later would close that. It isn't part of this PR.

## #38 tokio

Read in the source difference, for what rust-morm uses:

- **Timers and parking (`current_thread`):** wakeups from other threads now reach the driver only when it is parked, and the timer wait is computed to the nanosecond. The parked flag is set before the last check for work, so I found no lost wakeup. `Interval` keeps its timer between ticks; `MissedTickBehavior::Delay` is unchanged.
- **sync:** an unbounded receiver's `len`, `is_empty` and `try_recv` count sends in progress; a semaphore closed during an acquire gives its permits back; a oneshot sender's waker is released on send.
- **net:** a short read or write under 1 GiB clears readiness as before. mio's Linux change is the length of abstract Unix socket addresses.
- **signal** (used by #41, not by main): a failed socket pair is now an error, not a panic.
- **shutdown:** only the parked flag is cleared first. A runtime whose worker threads can't start now returns an error from `build`.
- **Features:** `full` no longer turns on `parking_lot`; the workspace turns on neither in tokio (the `parking_lot` in the lock comes from another crate). `test-util` changed (`pause` and `advance` wake the driver), and the workspace doesn't use it.
- **Windows:** `windows-link` 0.101.0 replaces `windows-sys`. It was in the lock already.

**Newer version:** 1.55.1 (2026-12-27) has four fixes in stable features: `ReadDir`, `copy_buf`, `broadcast` and nested `block_on` parking. All four were also released for 1.53, so they aren't new in 1.55.0, and rust-morm uses none of the first three.

**The rebase:** Dependabot ignored `@dependabot rebase` three times (18:21, 18:41 and 18:48 UTC). Outside `plans/`, main has moved by one file since the PR's base: `crates/morm-migrate/tests/scratch.rs`, a test fix (`3162c6a`). No CI run has that test fix together with tokio 1.55.0.

**What to do, either way:**
1. Merge `20fac92` as it is, last of the three, and watch main's CI. The risk is that one test file. This is what I recommend.
2. Wait for Dependabot. If the head moves to 1.55.1, that also passes when CI is green and the lock changes only tokio (checksum `a24fcb98...c347ec`) and mio 1.2.6; I read that difference too.

## With #40 and #41

- `git merge-tree` finds no conflict between any of the three and #40 (`ffb7e93`) or #41 (`5c199f6`), nor among themselves. #40 doesn't touch `Cargo.lock`. #41 adds `signal-hook-registry` to tokio's entry, two lines from #38's change.
- Merging all five in two different orders gives the same tree, and `cargo metadata --locked` accepts it.
- CI's main unit command (`cargo test --locked --workspace --exclude morm-tests --all-targets`) passes on that tree with tokio 1.55.0, and with 1.55.1.
- **Order:** #36, #37, #38, then #40 and #41 in either order. #41 should take main in and pass CI before it merges, since it is the first to use tokio's `signal`.

## Not checked

- The five-PR tree on Postgres, PgBouncer or a standby; each PR's own CI covers those alone.
- Windows, macOS and wasm code was not built. tokio's `fs`, `process` and unstable parts (event loop, io_uring, sharded queue) were not reviewed in full; rust-morm doesn't use them.
