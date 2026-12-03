# Step 21: Pool deadlocks

- **Phase:** Runtime
- **Depends on:** 64, 12
- **Can run beside:** 08, 09, 19, 23, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 51, 52, 53, 54, 57, 58, 59, 60, 65, 66
- **Crates:** `morm`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- `../proofs.md` › 7. `NestedConnection`: pass, with two refinements

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

A task can't deadlock the pool against itself, and pool waits are always finite.

## Deliverables

- `NestedConnection` in transactions and stream loops, `db.extra_conn()`, `wait_timeout`, `max_holds` on waits

## End-to-end check

Using `db` inside a transaction or a stream loop is refused, including `join!` and a stream moved between tasks, and an app with no open streams pays one atomic load.

## Out of scope

- Postgres deadlocks (step 22)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Reading and writing / Deadlocks

**R-0445** There are two kinds. In **Postgres**, two transactions lock the same rows in opposite order, and Postgres kills one with `40P01`, by default after `deadlock_timeout` (1s). In the **pool**, tasks holding a connection wait for another one while every connection is taken, and Postgres can't see that.

**R-0446** **Pool deadlocks:**

- **R-0447** **A second connection on the same task is refused.** Using `db` inside a transaction closure, or inside a `stream()` loop, returns `NestedConnection` immediately. This can't be a compile error, because closures can capture `db`. Inside `db.transaction`, morm runs the closure, so a task-local flag works. A `stream()` loop body is ordinary code outside any morm future, so a task-local can't wrap it: an open stream registers its `tokio::task::try_id()` in a small sharded set, and checkout consults that set only while an atomic count of open streams is above zero. A stream registers on its first poll, not at creation, because it's `Send` and can move to another task. Each later poll compares `try_id()` and re-registers if the task changed, which is one integer comparison. An app with no open streams pays one atomic load. The check is per task, so running a stream beside another query in `join!`, `select!` or `FuturesUnordered` is refused too. That really does hold two connections on one task, which is the risk this rule exists for, so such a query uses `db.extra_conn()`. This needs proof early (section 16).
- **R-0448** `db.extra_conn()` allows deliberate cases, such as an audit row that must survive a rollback.
- **R-0449** **Pool waits are always finite.** `wait_timeout` (default 5s) can't be turned off, and it ends every case the flag can't see: `tokio::spawn`, `join!`, and a task holding an app `Mutex` while waiting for a connection when another holds a connection and waits for that `Mutex`.

### Hard to misuse

| ID | Mistake | Caught by |
|---|---|---|
| R-0759 | Using `db` inside a transaction or stream loop | `NestedConnection` at runtime; `db.extra_conn()` is the visible escape hatch |

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0096 | integration | `NestedConnection` with `join!` and with a stream moved between tasks |
| T-0290 | integration | **The stream check with streams open:** with 1, 100 and 1,000 streams open on other tasks, a checkout's stream check, timed from one thread and from eight at once, as the median of 11 runs of 100,000 checks each per thread, is at most 10 times that median with one stream open, at 100 and at 1,000 streams, from one thread and from eight, and the test fails otherwise. The sharded registry in `proofs.md`, proof 7, stayed within 4 times from one thread and 8 times from eight on the CI runners, where one process-wide lock grew 17 to 23 times locally; the PR states the numbers |
