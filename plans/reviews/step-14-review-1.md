# Step 14, review 1 (deep): PR #35 at `c3285eb`

Independent review of step 14 (statement caches and fragments), PR #35, branch `step-14-statements`, head `c3285eb`, the whole PR (`git diff origin/main...origin/step-14-statements`, 55 files, +11,129 −550). Read on the PR branch: `rules.md`, `steps/14-statements.md` and its "Reads" list as far as the findings needed it (the `contracts.md` sections it names, `11-pool.md`, `20-transactions.md`'s T-0312, the parts of steps 12, 41 and 50 it names); the changed lines of steps 12, 13, 15, 17, 18, 19 and 20, `contracts.md` and `check_step_refs.py`. On `origin/main` (`74cc607`): INDEX Decisions "Step 14 built in part" to "Step 14's part 3 question", and the PR body. I didn't read or run `plans/models/`, and started no subagents.

## Summary

- **Blocks:** 9 (S14-1 to S14-9).
  - **S14-1 makes the library behave wrongly:** the fragment scanner invents a `$n` inside an `E'..'` string continued on the next line, so a fragment's literal text is rewritten and a parameter is bound into it. Shown on Postgres 17.11 and 18.6.
  - **S14-2 needs the owner:** the scanner assumes `standard_conforming_strings = on`, and nothing stops a session that has it off, where `'\' $1 '` hides a `$1` from the scanner and the scanner then invents one. Same effect as S14-1.
  - S14-3 to S14-7 are machine and pool bugs, each shown by a probe or read from the code: a checkout's begun take finished under the moved `<n>` (T-0318 names the case; no test has it), pending entries that never expire on their own, a failed first prepare retried as a stale statement (R-0983), a `FATAL` error taken for a stale statement and returned as `ConnectionLost` instead of `TransactionTimeout` (misleads a user), and the momentary extra that two pools can take at once past the process's budget.
  - S14-8: the `loom` case isn't the one T-0318 describes. S14-9: the flaky PgBouncer test, with how to make it deterministic.
- **Nits:** 6 (S14-10 to S14-15), for `plans/backlog.md`.
- **Is PR #35 ready?** No. One fix round for S14-1 and S14-3 to S14-9, and the owner's choice on S14-2 first (it's small and could go in the same round).
- **The rest is right.** The error map, `__UNIQUES` and the shadow index, the two caches and the shape table, tags and the built-SQL map, the start read, the read at open and at a call's end, the read order, the gate and window, the epoch, rows A1 to A4, C1 and C2, the slot rules with `53300`, held connections, and `pool_stats()` match the step text where I checked them. The rewritten step 11 and 12 tests still prove their requirements. The plan text moved to steps 15, 17 to 19 and 20 is clear enough to build and drops nothing step 14 owned. Choices 1 to 20 are sound, apart from where S14-6 meets choice 8.

## Checks run

- On `c3285eb`: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and the plain form both report 1314 requirements, 348 test obligations, 0 problems. `check_step_refs.py`: 222 pairs (113 read, 109 explained), 0 gaps. `budget.py`: 60 steps, 0 over the cap; step 14 at 174,046 (97%), step 41 at 178,129 (99%). `decisions_by_step.py`: 411 Decisions, 1062 bindings, 0 gaps.
- **Beside PR #34** (`step-30-schema-diff` at `b205301`): `git merge-tree` merges PR #35 with origin/main cleanly, and with PR #34 cleanly too. On that merged tree `budget.py` passes with step 41 at **179,882** of 180,000, 118 tokens of room. `check_step_refs.py` reports 227 pairs and 0 gaps, `decisions_by_step.py` 0 gaps, and `check_coverage.py` 0 problems.
- **CI on `c3285eb`:** green on both runs. The pull_request run, 51760467537, passed every job on its first attempt: coverage, fmt, clippy, unit (loom included), trybuild, doc, features, msrv, old-server, integration on 15 to 18 over TCP and the socket, pooler on 15 to 18, and standby on 15 to 18. The push run, 51760459070, passed on its second attempt, after the flaky test in S14-9.
- **Local**, offline, with the target directory in this worktree's scratch: `cargo test -p morm --lib` passed 169 tests. `RUSTFLAGS="--cfg morm_loom" cargo test -p morm --lib stale::loom` passed 2, in 6.3 s.
- **Throwaway servers:** Postgres 18.6 (Manjaro's package) and 17.11 (`/opt/pgsql-17`), on 127.0.0.1:55418 and :55417 with sockets under `~/.claude/scratch/s14r1`. The probes were tests appended to the PR's own files in this worktree, run, then reverted with `git checkout`; none was committed:
  - **P1, a continued `E` string**, sent with `psql -c` on 18.6 and 17.11: ``PREPARE b(text) AS SELECT E'x'`` + newline + ``'\' $1 \'' AS lit; EXECUTE b('P')`` returns `x' $1 '`. Postgres reads the continued part in escape mode, so `$1` is text. The same with a `-- c` comment before the newline, the same. A standard string continued the same way (`'x'` + newline + `'\' || $1 || ''`) returns `x\P`. `scan_fragment` on the first text, run through a small binary against the PR's `morm-core`, gives ``E'x'\n'\' ($3::text) \''``: it rewrote the literal (S14-1).
  - **P2, `standard_conforming_strings = off`**, on 18.6 with `PGOPTIONS="-c standard_conforming_strings=off"`: ``PREPARE s(text) AS SELECT '\' $1 \'' AS lit, 1`` prepares, with a warning, and `EXECUTE` returns `' $1 '`, so `$1` sits inside the literal (S14-2).
  - **P3, `$1_0`**: on 17.11 and 18.6, `trailing junk after parameter`. The scanner leaves `$1_0` as written, which is right: Postgres refuses it.
  - **P4, a begun take in a moving step**, a unit test in `stale/tests.rs`. The machine starts straight to Postgres under `<n>` 1, *clear* is taken and a second *clear* left due, and the clock moves past the window. Then `request_read(Replace, t, read(2))` runs, with the `BeforeSwap` hook landing a checkout's compare-and-swap inside its `take`. The window it leaves is under `<n>` **2** and the *replace* comes back **`Due`** (S14-3).
  - **P5, a failed first prepare**, in `tests/stale.rs` on 18.6. On a new pool, `SELECT morm_no_such_function(($1::st))` through `Cache::Statement` gets its `42883` with `stale_statements` at 1; then `SELECT nope FROM t WHERE s = ($1::st)` gets its `42703` with `stale_statements` at 2. Both statements were retried. Written `(($1::text)::st)` instead, which `casts_custom` doesn't see, neither is retried (S14-5).
  - **P6, `transaction_timeout`**, in `tests/stale.rs` on 18.6, with `ALTER DATABASE .. SET transaction_timeout = '300ms'` and a cached `SELECT pg_sleep(0.6)::text, ($1::st)::text`. The call returns **`ConnectionLost`**, with `stale_statements` at 2 after two calls. The same statement cast `($1::int4)` returns `TransactionTimeout` (S14-6).

## Findings

### S14-1 · blocks · R-1221, R-0433, T-0281 · `crates/morm-core/src/scan.rs` (`next_token`, `quoted`)

**What's wrong.** Postgres's `scan.l` continues a string literal across whitespace that holds a newline (`quotecontinue`, `{whitespace_with_newline}{quote}`, where a `--` comment ending in a newline counts as whitespace). The continued part is read in the mode the literal started in, so a part after an `E'..'` is read as an escape string. The scanner closes the literal at its first quote and reads the next part as a new standard string, where `\'` doesn't escape the quote. So after ``E'x'`` and a newline, ``'\' $1 \''`` is one literal to Postgres, but the scanner closes it after `'\'`, takes the `$1` for a parameter, renumbers it and wraps it in its cast. R-1221 asks the scanner to follow `scan.l` for everything that can hide a `$n`, and T-0281 to show each hiding form stays untouched. This one isn't followed, and no test has it.

**Evidence.** Probe P1: Postgres 17.11 and 18.6 return `x' $1 '` for that literal, with or without a comment before the newline. `scan_fragment` with `first` 3 writes ``E'x'\n'\' ($3::text) \''``.

**Effect.** It makes the library behave wrongly. A `.q()`, `set_expr`, `sql_unchecked` or `q_unchecked` fragment holding such a literal has its text changed silently, to `($3::text)` inside the string. One of its own `$n` takes the slot, or the fragment is refused with `UnknownParameter` when it has fewer parameters. The value stored or compared isn't the one the app wrote.

**Recommended fix.** After a quoted literal closes, do what `scan.l` does: skip whitespace holding at least one newline, `--` comments ending in a newline included, and if a `'` follows, go on in the same literal's mode: escape mode after `E`, standard after `''`, `B`, `X`, `N` and `U&`. Add to T-0281's unit test the continued `E` string, with and without a comment between the parts, and a standard string continued the same way. A continued `U&` string's `UESCAPE` follows the last part, which the scanner already reads as a separate string; a case for it would help.

### S14-2 · blocks (owner question) · R-1221, R-0433 · `crates/morm-core/src/scan.rs`, `crates/morm/src/connect.rs`

**What's wrong.** The scanner reads every `'..'` as `standard_conforming_strings = on` reads it, as its module comment says. The session's value is set by the server, the database, the role or the app, and morm doesn't pin it: `connect.rs`'s startup options set only `TimeZone` and `search_path`. With it off, a backslash escapes a quote in a plain `'..'`. Then ``'\' $1 \''`` is one literal to Postgres, and the scanner invents a `$1` in it, as in S14-1. A string such as ``'\'' $1 '`` can also hide one the other way. Nothing in step 14, step 41's startup check or the README notices step 14 reads says what morm does about it.

**Evidence.** Probe P2: with the setting off, Postgres 18.6 returns `' $1 '` for that literal.

**Effect.** It makes the library behave wrongly where a database or role has the setting off, the same way as S14-1. Postgres has defaulted to on since 9.1, so this is rare.

**Options, for the owner:**

- **(a) Pin it on every session morm opens:** add `-c standard_conforming_strings=on` to the startup options, as `TimeZone` is.
- **(b) Refuse it:** the pool stops at start with `Error::Config` when the session's value isn't `on`, read in step 41's startup statement at no extra round trip, with a loud README notice beside the scanner's rules. A `SET` on a held connection through `sql_unchecked` would still be the app's own doing; the notice says so.
- **(c) Leave it,** with a loud README notice that the setting must stay on.

**Recommendation:** (a), with (b)'s refusal where the option doesn't reach the server, as behind a PgBouncer that drops startup options (`pooler_timezone`'s case). The scanner stays a pure function of the text, and the check costs nothing per query.

### S14-3 · blocks · R-1270, R-0982, T-0318 · `crates/morm/src/stale/mod.rs` (`take`, `gate_open`, `set_due`, `request_read`, `old`)

**What's wrong.** R-1270 says every begun take a step finishes, including a checkout's whose compare-and-swap landed during the step, is taken under the last-read `<n>` that step *started* with. So a take a checkout begins while a step that moves `<n>` runs counts as begun before the move, and the move's own request is still judged against the window that take started, under the new `<n>`. R-0982's checkout bullet says the same. The code passes the last-read `<n>` *as it stands* to `finish_take` everywhere but `arrive_in`'s first line:

- `take` uses `n = inner.last_read_n` after any move.
- `gate_open` and `set_due` read it again.

So a compare-and-swap that lands at `on_moved`'s entry removal, or at the request's own `take`, after `arrive_in` has moved `<n>`, is finished under the *new* `<n>`. Its window then closes the gate to the move's own request, which is left due. T-0318 names this exact case: straight to Postgres, a *clear* due, its window ended and a pending entry, a checkout's compare-and-swap landing inside the read's step after its `arrive`, at `on_moved`'s entry removal or at its request's `take`, with that read's own *replace* request "taken at once". No test has it: the hook test `a_checkouts_swap_landing_between_a_steps_gate_and_its_swap_leaves_one_action` moves no `<n>`.

**Evidence.** Probe P4: the window is under `<n>` 2 and the *replace* is `Due`. By the step text, the window should be under 1 and the *replace* taken.

**Effect.** A migration's pool-wide action can be held back by up to `stale_cooldown`, against R-0982's "one per migration the pool learns" through a closed window. Each call is still repaired locally, so no wrong rows; the window is narrow.

**Recommended fix.** Take `n0 = inner.last_read_n` once at the start of each step that can move `<n>` (`request_read`, `old`, `arrive`, and `request` for uniformity), and pass it to every `finish_take` that step runs: `arrive_in`, `gate_open`, `take`'s and `set_due`'s loops. Keep `take`'s own action under the current `<n>`. Add T-0318's case at both landing points, with `Point` hooks at `on_moved`'s entry removal and in `take`.

### S14-4 · blocks · R-1270 (state table: pending entries), R-0718, T-0318 · `crates/morm/src/stale/mod.rs` (`slots`, `lookup`, `expire`)

**What's wrong.** R-1270's state table gives each pending slot four words: the text's hash, the confirming bytes' hash, "the expiry with the marked, `XX000` and *replace* bits", and a sequence word. An entry is removed when it expires, so a statement runs unnamed "for at most one `stale_pending_expiry` per entry". The slots here hold three words with no expiry (`SeqLock<3>`), and `lookup`, which runs with no lock before every cached run while the count isn't zero, can't see whether an entry has expired. Entries are expired only inside steps that touch the tables: `entry`, `in_cooldown`, `cooldown`, `table_sizes` (so `pool_stats()`) and the test-only `tick`. Once no such step runs, an expired entry keeps every run of its statement unnamed, and its confirming run can still request an action. T-0318's "an entry expires `stale_pending_expiry` after its creation" is tested only through `m.tick()`, which hides this.

**Evidence.** Read from the code: `slots: Box<[SeqLock<3>]>`, `write_slot` writes `[text, bytes, bits]`, `lookup` returns `Entry` with no time check, and `before_run` never calls `expire`.

**Effect.** It costs performance, not correctness: a parse and plan per run for as long as the entry outlives its expiry. Only step 20's rows create entries, so nothing in step 14 hits it yet, but this module is the one step 20 drives, and the state is step 14's to build.

**Recommended fix.** Store the expiry beside the bits, as the table says, for example in the third word's high bits as nanoseconds on the machine's clock, or a fourth word. Have `lookup` treat an expired slot as no entry. Keep the count honest by expiring in the next step, as now. Test it through `before_run` with the test clock moved past the expiry and no step run between.

### S14-5 · blocks · R-0983, R-0718, T-0153 · `crates/morm/src/exec.rs` (`exec`, `prepared_run`, `on_error`)

**What's wrong.** `exec` sets a failure's `cached` to `prepared && mode == Mode::Cached`. That is true when the statement wasn't in the cache and its *prepare* failed, so a statement that was never cached is judged as a cached one. Straight to Postgres, a prepare is always a fresh parse, so its error can't come from a stale plan. But a failed prepare of SQL that casts a parameter to a type that isn't built in takes R-1245's third row and gets a fresh run. That holds for a typo, a missing function (`42883`) or a missing column (`42703`), and for a `22P02` from a constant folded at parse time. R-0983 says a `42883` from a statement that isn't in a cache is never retried. R-0718 says a stale statement parsed once, "so its error comes from a schema change or the data, not a typo". T-0153's `42883` case passes only because it runs through `Cache::None`.

**Evidence.** Probe P5: both statements were retried, with `stale_statements` counting each.

**Effect.** One wasted prepare per such call, a `stale_statements` count that misleads whoever reads `pool_stats()`, and a broken rule of R-0983. No wrong rows.

**Recommended fix.** Straight to Postgres, a failure of the prepare itself counts as not cached (`cached: false`); only the run of a statement found in the cache, or one just prepared and then failing at execute, counts as cached. Behind PgBouncer keep prepare failures cached, because PgBouncer can hand back a stale server statement at prepare, which R-0718 and T-0306 cover. Add T-0153's `42883` through `Cache::Statement` with a `($1::st)` cast.

### S14-6 · blocks · R-1245, R-0434, R-0697 · `crates/morm/src/stale/mod.rs` (`class`, `no_confirm`), `crates/morm/src/exec.rs` (`on_error`)

**What's wrong.** A server error sent as `FATAL` ends the session, and the connection closes after it; choice 8 rightly discards such a connection. But the machine still judges the error as a signal. R-1245's last row says a lost connection is "not a signal". `25P04`, `transaction_timeout` ending a session in an implicit transaction on Postgres 17 and later, is off the no-confirm list. So on a cached statement that casts a parameter to a type that isn't built in, it takes the third row: a fresh run on the dead connection. The caller then gets that run's `ConnectionLost` instead of R-0434's `TransactionTimeout`, which the pool and, after Q7, a held connection return for the same event. Other `FATAL` codes off the list behave the same way.

**Evidence.** Probe P6: the custom cast returned `ConnectionLost` with two stale statements counted, and the built-in cast returned `TransactionTimeout`.

**Effect.** It misleads a user: the typed error depends on whether the statement casts to an enum. It also counts stale statements that weren't.

**Recommended fix.** Treat an error whose severity is `FATAL` or `PANIC` as R-1245's lost connection. It's never a signal, so `first` returns `AsIs`. As a fresh run's outcome it's on the no-confirm list. Test it with a cached enum cast past `transaction_timeout` on 17 and 18.

### S14-7 · blocks · R-0981 (replace: "within the process's connection budget, which every pool in the process shares"; "its connections never pass `max + 1` or the budget") · `crates/morm/src/pool.rs` (`Share::room`), `crates/morm/src/stale/mod.rs` (`replacement`)

**What's wrong.** The momentary extra is taken when the pool's own `extra` bit is free and `Share::room()` finds the sum of every pool's `max` on that server below the process's budget. Each pool's machine has its own bit, and `room()` doesn't count extras in use. So two pools on one server whose `max` values add up to the budget minus one can each open an extra at once, and the process passes its budget by one. The step asks the review to check exactly this: that a replacement never exceeds the budget except as the plan allows. T-0318's "two replacements decided at once" case is within one pool.

**Evidence.** Read from the code: `Share::room` sums `e.max` over `SHARES` and compares the sum with `me.budget`. Nothing records an extra in `SHARES`.

**Effect.** The process can briefly pass its share of the server's connections, the bound the budget exists to keep (step 11, R-0650). A `53300` it causes in this process is handled, but one it causes in another process isn't. No wrong rows.

**Recommended fix.** Keep a per-server count of extras in use in `SHARES`, and take it and give it back under the `SHARES` lock: `room` means the sum of the `max` values plus the extras in use is below the budget. Pair it with the machine's per-pool bit in the same order on every path, and give both back when the open fails. Add an integration case with two pools on one server.

### S14-8 · blocks · T-0318 (the `loom` case), R-1270 · `crates/morm/src/stale/loom.rs`

**What's wrong.** T-0318 describes one `loom` model: one thread whose steps set the marker and then raise the statement generation, set a window and then due bits, and change a pending slot (its bytes cleared by `end_confirm`, or the slot reused); one thread running the pending check, a pending lookup and then a prepare's read of the marker; and two threads checking out. Five properties are to hold "in every interleaving". The test runs four separate small models instead, each with part of those threads. The threads that stand for a run and a checkout are hand-written copies of `before_run`'s and `checkout`'s lock-free part, not the module's functions, though they do use its `Word`, `SeqLock` and `WindowEnd`. Every model runs with `preemption_bound = Some(3)`, so it isn't every interleaving. The PR body says "under every interleaving with a preemption bound of 3", which contradicts itself.

**Evidence.** `loom.rs`: `model()` sets the bound; `marker_then_generation`, `marker_whole`, `slot_whole` and `window_then_due` are separate `builder.check` calls; the checkout body re-implements `Machine::checkout`'s test.

**Effect.** Test only. The split models check each property, and the words are mostly independent, so I found no break they miss. But the obligation isn't built as written, and a checkout's compare-and-swap racing a step's on the same word, with the run thread alive, is never modelled together.

**Recommended fix.** Build the one model T-0318 describes, from functions the machine itself calls. Move `checkout`'s lock-free part and the pending check, lookup and marker read into functions in `atomics.rs` (or generic over `Orders`) that both `Machine` and the model call. Run it without a preemption bound, or show the bound is exhaustive for this model by checking the same model without it once. Keep the `Weak` cases. Correct the PR body.

### S14-9 · blocks · T-0306 · `tests/tests/pooler_stale.rs` (`a_stale_trigger_and_a_0a000_whose_unnamed_run_meets_a_stale_function_are_answered_in_another_session`)

**What's wrong.** The test asserts that every call is answered: with the trigger and `p14.rown` stale in one of three server sessions, C2's second run must reach another session. Nothing in the test makes that so. morm gives its connection back and checks out again, as R-1270 says, but PgBouncer picks the server session. `server_round_robin = 1` rotates idle sessions only when each call is the same number of server transactions. These calls aren't: a call can be one transaction (`write`), or a cached run, an unnamed run, C1's catalog read and C2's run (`column`), and a salt makes the next cached run prepare again. So which session the second run reaches depends on what ran before it. Part 3's CI run hit it once on 1.26.1, `pooler (pg 17)`: the second run reached the stale session and got its `42804`. The step text itself says C2's second run "usually reaches the same server session under light load and another under load".

**Evidence.** The PR body's CI note: push run 51760459070's first attempt. The test body has no step that controls where the second run goes.

**Effect.** A flaky required check, which can block or hide a later PR's CI.

**How to make it deterministic without weakening it.** Fix where each run goes, then assert both runs:

1. Give `p14.rown` and the trigger a way to report their backend. For example, `rown` returns `r.n::text || ':' || pg_backend_pid()`, and the trigger writes `pg_backend_pid()` into a column of the row.
2. Add a hidden test hook beside `Db::__runs()` (Q8 approved that kind of hook) that pauses row C2 after it gives its connection back and before it checks out again, until the test releases it. While it's paused, the test holds the stale server session, found by the pid `in_sessions` returned, in a plain client's open transaction: open plain clients with `BEGIN` until one holds that pid, and commit the others.
3. PgBouncer can then give the second run only a session that isn't stale. Assert that the call answers, that the pid it reports differs from the stale one, and, by `Db::__runs()`, that the runs went through C2.

That proves R-1246's "answered on another server session" every time. If the owner would rather add no hook, use the same pid reporting with no pause: assert each call's outcome against the session that answered it. A call whose second run reached the stale session must enter the cool-down and return `Error::Postgres` `42804` at once. Repeat until the test has seen at least three calls answered on another session, within a fixed bound such as 30 calls. That's deterministic in its assertions, but only bounded in time, so I recommend the hook.

### S14-10 · nit · R-1270 (pending check), R-0726 · `crates/morm/src/stale/mod.rs` (`before_run`)

When a connection is behind the *connection* generation, `before_run` clears its caches but records only the statement generation. A `db.hold()` connection, which never meets a checkout until it's released, so clears both caches and prepares again before every cached run, from a *replace* action until its release. Results are right; it costs two round trips per cached run on such a connection. Record that the caches were cleared for this connection generation, for example by keeping the last connection generation it cleared under, so it clears once.

### S14-11 · nit · T-0318, `ci.yml` · `.github/workflows/ci.yml` (the loom step), `tests/tests/repo_policy.rs`

The loom step passes vacuously if `RUSTFLAGS` is lost: without `--cfg morm_loom` the module isn't compiled, and `cargo test -p morm --lib stale::loom` runs 0 tests and succeeds. `repo_policy.rs` checks the command, not the flag. Pipe it through `tee` and `grep -q "test result: ok. 2 passed"`, as the `model_meta` step does, and have `repo_policy.rs` check the env too.

### S14-12 · nit · records · `crates/morm/src/pool.rs` (`Pooled`), `crates/morm/src/lib.rs`

`Pooled`'s doc comment still says morm's tests reach it through `Db::__client()`. `Pooled::start`, `Pooled::finished`, its `Deref` to the client and `__private::Pooled` are now used by nothing, since `exec.rs` goes through `Hand`. Remove them, or say why they stay.

### S14-13 · nit · R-0981 (A2: the replacement runs the call "as a fresh run") · `crates/morm/src/exec.rs` (`replace`)

The run on the new connection calls `exec(.., Mode::Cached, ..)` directly and skips `before_run`, so a pending entry for the statement doesn't make that run unnamed or judge it as the confirming run. This doesn't matter in step 14, where nothing creates entries. Step 20's rows will, so it's worth routing that run through `cached_run`, or noting it for step 20.

### S14-14 · nit · R-1270 (`session`: `!epoch.suspended`) · `crates/morm/src/stale/mod.rs` (`session_decision`)

`end_read` is set with `!machine.suspended()`, the epoch in force when the decision runs, where the pseudocode reads the call's epoch, the one `old` used. They differ only if another call's step suspends a newer epoch in between, and the effect is one read more or fewer. Pass `old`'s epoch id and test that one.

### S14-15 · nit · PR body

- Step 41's budget "179,682 with step 30's 1,553" is now 179,882 against PR #34's head `b205301`.
- "every interleaving with a preemption bound of 3" contradicts itself (S14-8).
- Round 1's "161 passed" for `cargo test -p morm --lib` is 169 now. That one is fine as round 1's record.

## By area

- **Fragment scanner (R-0433, R-1221, T-0281):** every form R-1221 lists is right, checked against `scan.l`: `''`, `E'..'` backslashes, `B`, `X`, `N`, `U&` strings and `U&".."`, `""`, nested comments (`/*/`, `/**/`, `**/` traced), dollar quotes (a non-matching tag inside the body is handled as `scan.l`'s `yyless` does), `a$1`, numbers, `$1a`, and the operator rules (a cut at `--` or `/*`, trailing `+`/`-`). `$1_0` is refused by Postgres (P3). The gaps are S14-1 and S14-2.
- **Typed errors (R-0434, R-0208, T-0076):** the SQLSTATE map is right; `25P02` as `TransactionAborted` (choice 1) and `25P04` as `TransactionTimeout` hold, apart from S14-6. `__UNIQUES`: the primary key's `<table>_pkey`, unique constraints and unique indexes with Rust field paths, an expression giving none; the shadow matched through `fit_name`. Every query path maps through `pg_error`, held connections through `Held::failed`. The startup statement's errors in `pool.rs` stay `Error::Postgres` as step 11 built them.
- **Caches (R-0625, R-0703 to R-0709, R-0716, R-1220, R-0723, T-0072, T-0222, T-0282):** two LRUs keyed by the text's hash with the text compared, eviction closing the statement, a 256-slot shape table, carriers declared in `prepare_typed` and `query_typed`. **Choice 3** is sound. A shape is marked seen only when both its slot (`hash % 256`) and its 32 high bits match, so a false match is about 2^-32 per lookup, and the only cost is one early prepare, as R-0707 allows. A slot overwritten by another shape only delays a prepare, which keeps R-0709. The hash is a fixed-key SipHash, but a client chooses among at most a model's column subsets, not free text, so it can't search for collisions.
- **The machine (R-1270, R-0718, R-0981, R-0982, R-1246, R-1262, R-1289):** rows A1 to A4, C1 and C2 and the checks before them follow the pseudocode. That covers the parameter test, with **choice 9** sound and required by T-0314's `jsonb` case; the transient `XX000`; the seventh row before the second; and the second row reading no message text. It also covers the read order, the start read (failing the pool's start), the read at open and at a call's end, `changed` (`C`'s wraparound arithmetic is right), the gate with `finish_take` before judging, `on_moved` behind PgBouncer clearing the starting bit, the salt set before the raise, the epoch with suspension and `53300` ending extras, and C2's give-back first. **Choice 10** is what the step text says ("judges again"). The exceptions are S14-3, S14-4, S14-6, S14-13 and S14-14. `loom`: S14-8.
- **Rewritten step 11 and 12 tests (owner Q4), each still proves its requirement:**
  - `pool.rs`:
    - `pids` and `busy` hold connections with concurrent `pg_sleep` statements, so every connection runs one.
    - `max_queries` and `recycle_when` now show replacement on the third return, one statement per checkout. Q4 accepted losing the several-statements-per-checkout view.
    - `each_query_holds_only_its_own_connection` reads the pid and runs `pg_sleep` on separate checkouts. That holds because the pool is LIFO (`QueueMode::Lifo`), and the test fails, not passes, if it didn't: `assert_eq!(seen, slow_pid)`, and `backend_gone(timed_out)` waits for that backend to end.
    - `PoolBusy` and the waiter use a busy statement in place of a held checkout.
  - `hold.rs`: a held connection and a busy statement fill the pool; two concurrent statements read each connection's state; the failed `LISTEN` now expects `TransactionAborted` (choice 1).
  - `pooler.rs` and `pooler_old.rs`: three concurrent statements through `Conn::run` reach three server sessions.
  - `config.rs`: the session reads go through `Conn::run` (`tests/src/session.rs`), as the deliverable says.
  - **Choice 8** (a `FATAL` discards its connection) is sound and fixes a real reuse; S14-6 is the machine's side of it.
  - R-0697's Q7 change is built in `Held::lost` and tested on 17 and 18.
- **Plan text moved:**
  - R-1309 and T-0347 to step 15. R-1314 and T-0348 to step 15, the latter taking T-0306's 1.20.1 statement.
  - R-1310 to R-1312 to steps 17 to 19, each naming its write forms and the hidden constant.
  - R-1313 to step 17, with its depends-on and Reads updated.
  - T-0152's sentence and the in-transaction clauses of T-0151, T-0153 and T-0311 to T-0312.
  - Each is specific enough to build. R-1104, T-0222, T-0151, T-0153, T-0306 and T-0311 keep everything outside a transaction. `coverage.md`, `manifest.json` and the checkers agree.
- **CI and workflow pieces:** `message_locales.sh` builds and checks both locales; `MORM_TEST_LOG` and `MORM_TEST_STANDBY_LOG` are set wherever the log-reading tests run (integration, nightly, release, pooler, standby), and `server_log()` refuses to run with a DSN but no command. `start_standby.sh` gets `max_prepared_transactions` before the base backup. `start_wrapped.sh` and `wrapped_cluster.sh` check E − 1 before and after the standby is made. `repo_policy.rs` lists every new command. The loom step has the gap in S14-11.
- **README notices and "use this when" lines:** the PR adds no public call (everything new is hidden or in `__private`) and nothing that silences a check, so it needs none. Step 50 writes the notices step 14's text names.
- **End-to-end check:** the test `under_random_and_repeated_shapes_fixed_statements_stay_cached_and_stale_ones_recover` matches the step's end-to-end check, and CI ran it on 15 to 18.

## What I couldn't run

- Postgres 15 and 16, PgBouncer and the standby job locally. For those, I rely on CI's green runs on `c3285eb` and the code.
- I didn't build a model of the machine of my own beyond probe P4. S14-3 and S14-7 come from reading the code against the step text, and S14-3 is confirmed by P4.
- The flaky test's exact server-session sequence. S14-9's account of the cause is from the code and the step text, not a reproduction.
