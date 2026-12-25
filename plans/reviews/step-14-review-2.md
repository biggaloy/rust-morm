# Step 14, review 2 (a check): PR #35 at `fbb27ed`

Review 2 under "Review cap": a check of fix round 1, not a second deep review. Scope: `git diff c3285eb origin/step-14-statements` (25 files, +1,302 −305), head `fbb27ed`. Read on the PR branch: `rules.md`, step 14's changed requirements and test obligations (R-1221, T-0281, T-0318) with the `contracts.md` sections and step files their text relies on, step 12's R-0670 and T-0300, step 10's R-1205. On `origin/main`: `plans/reviews/step-14-review-1.md`, INDEX Decisions "Step 14's review 1" to "Step 14's fix 1 question", `plans/briefs/step-14-fix-1.md`, and the PR body. I didn't read or run `plans/models/`, and started no subagents.

## Summary

- **Blocks:** 3 (S14-16 to S14-18). None loses data or misleads a user. S14-16 makes the library behave against R-0981, though every call's result stays right; S14-17 lets the process pass its budget by one for a moment; S14-18 is tests only.
  - **S14-16:** a call dropped while its replacement opens the momentary extra never gives the extra back, neither the pool's bit nor, since S14-7's fix, the count every pool on the server shares. Shown on Postgres 18.6.
  - **S14-17 (owner question):** the budget a new pool takes (`fit`) doesn't count extras open now, so a pool opened while another pool's extra is open can bring the process one past its budget.
  - **S14-18:** no CI test runs `standard_conforming_strings` through a supported PgBouncer: neither R-0670's new claim that a role at `off` still gets `on`, nor the refusal through the one supported PgBouncer that can drop the setting. Both are right; I ran them locally.
- **Nits:** 3 (S14-19 to S14-21), for `plans/backlog.md`.
- **Is PR #35 ready to merge?** No: S14-16 and S14-18 need a fix round, and S14-17 needs the owner's choice first (it's small, and could go in the same round). Then review 3.
- **The rest is right.** Every one of review 1's blockers is fixed as decided (S14-2 (a) and Q10 (a) included), each with tests that fail on the old code where that can be shown, apart from the gaps above. Choices 21 and 23 to 29 are sound. Choice 22 is sound in effect, but its record is wrong (S14-19). R-1221, T-0281, T-0318, R-0670 and R-1205 say what the code does. Nothing earlier regressed that I could find.

## Checks run

- On `fbb27ed`: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and the plain form both report 1314 requirements, 348 test obligations, 0 problems. `check_step_refs.py`: 223 pairs (113 read, 110 explained), 0 gaps. `budget.py`: 60 steps, 0 over the cap; step 14 at 174,362 (97%), step 41 at 178,135 (99%). `decisions_by_step.py`: 411 Decisions, 1062 bindings, 0 gaps.
- **Merges:** `git merge-tree` merges PR #35 with origin/main (`0ced1de`) cleanly, and that result with PR #34 (`step-30-schema-diff`, now at `f867c79`) cleanly too. On the three-way tree: both coverage forms at 0 problems; `check_step_refs.py` 228 pairs, 0 gaps; `budget.py` 0 over, step 41 at **173,469**; `decisions_by_step.py` 446 Decisions, 1180 bindings, 0 gaps.
- **CI on `fbb27ed`:** green on both runs, each on its first attempt: the pull_request run 51801130804 and the push run 51801124723. That covers every job: coverage, fmt, clippy, unit, trybuild, doc, features, msrv, old-server, integration on 15 to 18 over TCP and the socket, pooler on 15 to 18, and standby on 15 to 18. The unit job's log shows the loom step ran both tests in release (`2 passed ... 173 filtered out; finished in 104.24s`), so S14-11's vacuous pass didn't happen here.
- **Throwaway servers**, all in this worktree's scratch, with sockets under `~/.claude/scratch/s14r2`. Postgres 15.15 and 16.11 were built from postgresql.org's tarballs, each checked against its published SHA-256. Postgres 17.11 was `/opt/pgsql-17` and 18.6 Manjaro's package. PgBouncer 1.20.1 (its SHA-256 matches the pin in `start_pgbouncer.sh`) and 1.26.1 (matching pgbouncer.org's `.sha256`) were built from pgbouncer.org's tarballs, in front of 18.6. Every probe that touched the PR's files was appended in this worktree, run, then reverted. None was committed:
  - **P1, `\v` and `\f` around a continuation (choice 22)**, sent with `psql -c` to each server. On **15.15 and 16.11**, ``SELECT E'x'`` + `\n\v` + ``'\' $1 \''``, and the same with `\v` before the newline, are `syntax error`, and `SELECT\v1` is too. Their `scan.l` has `space [ \t\n\r\f]` and `horiz_space [ \t\f]`. On **17.11 and 18.6**, all three are accepted, and the literal reads `x' $1 '`. `\f` either side of the newline continues the literal on all four, and so do `\n`, `\r`, `\r\n` and `-- c` + newline. `B`, `X`, `N` and `U&` (with `UESCAPE`) continue on all four. So the scanner's `0x0b` matches 17 and 18, and on 15 and 16 it only reads text that Postgres refuses.
  - **P2, the scanner against the server.** A small binary runs `scan_fragment` from the PR's `morm-core` with the cast `text`. For 3,000 random fragments per server (string literals in every prefix, two or three parts joined by newlines, comments, `\v`, `\f`, `/* */` or spaces, bodies holding `$1`, `\'`, `''` and `\`, joined by `||` with real `$1`s), it compares `PREPARE p(text) AS SELECT <fragment>; EXECUTE p('P')` with the same for the scanner's output. Over 12,000 cases on 15.15, 16.11, 17.11 and 18.6 there were **0 mismatches**: 6,844 gave the same result, 3,075 were refused both ways, and 2,081 the scanner refused as unterminated, none of which the server accepted.
  - **P3, PgBouncer and `standard_conforming_strings`**, a role `morm_nonstandard` at `off`, sent `-c TimeZone=UTC -c standard_conforming_strings=on` in `options` (morm's startup options) with `psql`:
    - Through 1.20.1 and 1.26.1 as they are, the session reports `on`. It still does after another client ran `SET standard_conforming_strings = off` on the same server session.
    - With `ignore_startup_parameters = options` on 1.20.1 or 1.26.1, still `on`. These versions apply `options` whatever that list says, and a role at `Europe/Berlin` reports `UTC` the same way.
    - With `ignore_startup_parameters = standard_conforming_strings` on 1.26.1, it reports **`off`**. The PR's `with_options_ignored_the_roles_standard_conforming_strings_off_refuses_the_pool`, pointed at that instance, passes: `Error::Config` names the setting and both fixes, and `morm_utc` then starts.
  - **P4, a dropped call during the extra's open** (S14-16), a test appended to `tests/stale.rs` on 18.6. A pool with `max = 1` and a budget of 2 (`processes` set to half the numerator) has room for the extra (`__private::take_extra` returns `true`, then gives it back). Then:
    - `f_declare` is cached, and the hand-run swap runs.
    - A login event trigger, `PERFORM pg_sleep(3)`, slows every new session.
    - The next call runs under `tokio::time::timeout(1.5 s)`: `Err(Elapsed)`.
    - With the trigger off and 4 s waited, `take_extra` returns **`false`**: the dropped call's extra is still counted. `pool_stats()` shows `stale_epochs: 1, stale_replacements: 0`.
  - **P5, `loom`, property (1) under weaker orderings** (S14-20), a test appended to `loom.rs`, run in release: LOOM_RESULT.
- **Local tests:** `cargo test -p morm-tests --features pooler --test pooler_old standard_conforming` through my 1.26.1 instance (P3), and the probes above. Everything else rests on CI's green runs.

## Review 1's findings, as decided

- **S14-1, fixed.** `quoted` asks `continued` after every closing `'`. That's whitespace holding a newline, with `--` comments before or after it, then a `'`, and the literal goes on in the same mode. That is `scan.l`'s `quotecontinue` (`{horiz_whitespace}*{newline}{special_whitespace}*{quote}`), which I checked line by line on 15.15 and 16.11's `scan.l`. Quoted names, dollar quotes and block comments don't continue, rightly. The unit test and `statements.rs` cover each mode, both of review 1's cases and `U&` with `UESCAPE`, and P1 and P2 found no mismatch on any server. R-1221 and T-0281 say what's built.
- **S14-2 (a), fixed.** `options` carries `-c standard_conforming_strings=on` on every session, and `check_strings` refuses any value but `on` from the startup statement or, behind a pooler, the zone read, before any of the app's statements. Straight to Postgres, the startup option beats the database's setting (`every_session_has_standard_conforming_strings_on_whatever_the_database_says`). Behind each supported PgBouncer, P3 shows `options` passed through gives `on`. Where 1.26.1 drops the setting, morm refuses. The refusal is tested in CI only through 1.19.1: S14-18. The README notice, the 1.20 notice, the transaction-mode notice and `options_refused` all name the setting.
- **S14-3, fixed.** `lock()` records `n0`, the last-read `<n>` the step starts with, and every `finish_take` uses it, while `take`'s own action keeps the current `<n>`. A checkout's take begun at the new `Moved` point or at `BeforeSwap` is finished under 1. Its window doesn't close the gate to the read's own *replace*, which is taken (200 runs at each point). Behind PgBouncer, `on_moved`'s raise still clears a begun take's starting bit, which the adoption replaces, as before. No action is left undone: the checkout's own `finish_take` then finds no starting bit.
- **S14-4, fixed.** A slot's third word holds the expiry in nanoseconds above its three bits, and `before_run`'s lookup treats an expired slot as no entry, one nanosecond either side of the expiry, with no step run between. `expire` uses the same comparison (`now < expiry`), so a slot can't be live past its expiry. Saturating at 2^61 ns (about 73 years) is safe.
- **S14-5, fixed.** Straight to Postgres a failed prepare is `cached: false`. Behind PgBouncer it's `cached: true`. An error at execute or among the rows of a statement just prepared is cached (choice 25). `stale.rs` covers `42883` and both `42703`s through `Cache::Statement` with enum casts.
- **S14-6, fixed.** `Signal::fatal` comes from the untranslated severity. A `FATAL` or `PANIC` returns `First::AsIs` and `Class::None` before any other check, and as a fresh run's outcome it reads as a lost connection: no confirmation, on the no-confirm list. Nothing retries on the dead connection: `first` returns before the transient `XX000` retry too. `statements.rs` gets `TransactionTimeout` with no stale statement counted on 17 and 18, through `Cache::Statement` twice and `Cache::Shape`.
- **S14-7, fixed for two replacements at once, with S14-16 and S14-17 left.** `take_extra` counts every pool's `max` plus its open extras under the `SHARES` lock. It runs inside the machine's step, only when the pool's own bit and the epoch allow an extra, so the two always go together. Both are given back after the open. The unit test and `two_pools_on_one_server_share_the_budgets_room_for_a_momentary_extra` show two pools can't both hold one.
- **S14-8, fixed, and Q10 (a) written in.** One model with a step, a run and two checkouts drives `checkout_swap` and `pending_check`, which `Machine::checkout` and `before_run` now call, and the module's `Word`, `SeqLock` and `WindowEnd`. The bound-3 argument in `loom.rs` is sound for the five properties. A preemption bound limits only schedules, not the values a load may read in each. Each property's smallest break needs one or two preemptions: I traced (1), (2), (4) and (5), and (3)'s two (the read preempted inside, the write preempted inside). The negative cases show the search reaches each break within the bound. The notes overstate two things: S14-20. T-0318 now says what the test asserts.
- **S14-9, fixed.** The trigger and `rown` report `pg_backend_pid()`. Plain clients hold the two healthy server sessions for the first run, and the stale one while C2 is paused at its second checkout. Each of six calls asserts the pid that answered isn't the stale one and is one of the healthy two, which is R-1246's "answered on another server session" every time. `pause_second_checkout`, `take_extra` and `give_extra` are `#[doc(hidden)]` in `__private`, beside `Db::__runs()` (Q8's kind of hook). A user build does nothing with them unless it calls them: the pause costs one `OnceLock::get` per C2, and `hook!` compiles only under `cfg(test)`.

## Findings

### S14-16 · blocks · R-0981, R-0650, R-1270 (the replacement's steps) · `crates/morm/src/exec.rs` (`replace`), `crates/morm/src/pool.rs` (`Share::take_extra`), `crates/morm/src/stale/mod.rs` (`replacement`, `replaced`)

**What's wrong.** `replacement` sets the pool's `extra` bit and, since S14-7's fix, adds one to the pool's `extras` in `SHARES`. Both are given back only by the code after `manager_open(false).await`: `machine.replaced(..)`, then `h.give_extra()`. If the call's future is dropped during that open, as with `tokio::time::timeout`, a `select!` or a client that goes away, neither runs. Step 11 cares about a dropped request: R-0650's budget counts a dropped request's connection "until it has closed", and no longer. Here a connection that never opened keeps counting for good. The pool's bit leak was there at `c3285eb` too. S14-7's fix spreads it to every pool on the server.

**Evidence.** Probe P4: after one dropped call, `take_extra` is `false` with the trigger gone and the open long abandoned, where it was `true` before.

**Effect.** It makes the library behave against R-0981, though every call's result stays right. After one such drop, that pool's replacements never open beside the old connection again. Each closes the old connection first and opens in its slot, until the pool closes. Every other pool on that server also has one less connection of room for its extras. No wrong rows, no data loss, nothing misleading.

**Recommended fix.** Give the extra back on every path, a dropped future included. For example, `replacement` returns a guard for `Replacement::Extra` holding the pool's bit and the `SHARES` count, and the guard's `Drop` gives both back in one step. `replaced` disarms it on the normal path. A drop then neither suspends the epoch nor ends its extras, since the open's result is unknown. Test it as P4 does: a login event trigger on 17 and 18, or a hidden pause in the open beside `pause_second_checkout` for 15 to 18. Assert that after the dropped call the pool takes the extra again, and that another pool on the server has its room back.

### S14-17 · blocks (owner question) · R-0981 ("within the process's connection budget, which every pool in the process shares"), R-0650 · `crates/morm/src/pool.rs` (`fit`)

**What's wrong.** S14-7 made `take_extra` count every pool's `max` plus the extras open now. But `fit`, which gives a new pool its `max` from what's left of the budget, still sums only the `max` values. So the reverse order still passes the budget. Pool A sits at its `max` with its extra open, a replacement between its open and the old connection's close. Pool B opens now, and `fit` gives it the budget less A's `max`. B's first connections plus A's extra are then one past the budget until A's old connection closes. With a budget of 3 and A at `max = 1`: A's extra makes 2, B gets `max` 2, and B's start opens up to 2 more, 4 in all.

**Evidence.** Read from the code: `fit` folds `e.max` over the server's entries and never reads `e.extras`.

**Effect.** For the length of one connection open, the process can hold one connection past its share of the server, which is what the budget exists to prevent (another process's open may get `53300`). It only happens when a pool starts during another pool's replacement. No wrong rows.

**Options, for the owner:**

- **(a) `fit` counts open extras as used.** A pool opened during another's replacement gets a `max` one lower, logged by the existing "max lowered" warning, for its lifetime.
- **(b) A pool's start waits for the server's open extras to be given back**, at most one connection open, before `fit` runs. The `max` a pool gets doesn't depend on timing, but its start can be slower by that long.
- **(c) Leave it:** R-0981 and the budget's README notice say the process can pass its budget by one for the length of one open when a pool starts during another's replacement.

**Recommendation:** (a). A pool's `max` already depends on the order pools open in, `fit` already warns when it lowers one, and the budget then always holds.

### S14-18 · blocks · R-0670, T-0300 (step 12), R-1221 · `tests/tests/pooler.rs` or `pooler_timezone.rs`, `.github/pgbouncer/`, `.github/scripts/start_pgbouncer.sh`

**What's wrong.** R-0670 now says PgBouncer tracks `standard_conforming_strings` per client and sets it on every server connection the client gets, even after another client's `SET`. T-0300 still proves that only for `TimeZone`, through 1.20.1, 1.22 and 1.26.1 with the role at `Europe/Berlin`. No test runs the strings setting through a supported PgBouncer at all. The refusal R-1221 adds is tested only through 1.19.1 with `options` ignored (choice 21), which morm doesn't support. The README notice's own example, "PgBouncer with `standard_conforming_strings` in `ignore_startup_parameters`", works only on 1.26.1 and later (P3), and nothing tests it. On 1.20.1 and 1.26.1, `ignore_startup_parameters = options` doesn't drop `options` at all (P3).

**Evidence.** `grep -rn standard_conforming tests .github` finds only `pooler_old.rs`, `statements.rs` and the 1.19.1 config. P3 shows the behaviour is right on 1.20.1 and 1.26.1.

**Effect.** Tests only: the library does what R-0670 and R-1221 say on the versions I ran. A later PgBouncer change in how it tracks or drops the setting would go unseen.

**Recommended fix.** Extend T-0300's supported-version clause: with the role at `standard_conforming_strings = off` as well (for example, `morm_berlin` gets it too), every session through 1.20.1, 1.22 and 1.26.1 reports `on`, after another client's `SET standard_conforming_strings = off` on a server session too. Give 1.26.1's drops-timezone instance a second database line for a role at `off`, with `standard_conforming_strings` added to its `ignore_startup_parameters`. Then `pooler_timezone.rs` asserts that pool refuses to start with R-1221's `Error::Config`. That keeps R-1238's list of instances as it is. T-0300 (or T-0281's sibling in step 14) says so.

### S14-19 · nit · PR body (choice 22)

Choice 22 says `\v` counts as horizontal space "as Postgres 16 and later do". It's 17 and later: 16.11's `scan.l` has `space [ \t\n\r\f]` and `horiz_space [ \t\f]`, and 16.11 refuses `SELECT\v1` and both `\v` continuations, as 15.15 does (P1). The code is right either way: on 15 and 16 such text is a syntax error, so how the scanner reads it changes nothing.

### S14-20 · nit · `crates/morm/src/stale/loom.rs` (module notes)

- "It finds none that breaks (1), with either weakened or both": the test runs neither weakened set against (1). LOOM_NOTE
- "In every schedule `loom` still tries every value each load may read under Rust's memory model" overstates `loom`, which doesn't model every behaviour the memory model allows (its documentation names `SeqCst` and relaxed loads reading from stores not yet made). None of those bear on these five message-passing properties, so the bound-3 argument stands. The sentence should say what `loom` does.

### S14-21 · nit · PR body

"Step 41: ... 173,377 merged with `step-30-schema-diff` at `18207fa`" is now **173,469** against PR #34's head `f867c79` (`budget.py` on the three-way tree). Fine as the round's record; the next round's summary should give the current figure.

## What I couldn't run

- PgBouncer 1.22, and PgBouncer in front of 15 to 17, locally. I rely on CI's pooler jobs for those, and P3 ran only 1.20.1 and 1.26.1 in front of 18.6.
- The standby job, locally. Nothing in this round's diff touches it, and CI's standby jobs are green.
- S14-17 is read from the code, not reproduced. The race needs a pool to start inside another pool's replacement open.
- The full `loom` model unbounded, or at bound 4. The fix agent's bound-4 run is its own record, and I checked the argument instead.
