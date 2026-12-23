# Step 12, focused check of the nightly fix: PR #27 at `72c92d5`

A focused check under "Review cap": only `git diff origin/main...origin/fix-12-lost-hold` (`nightly.yml`, `release.yml`, `tests/src/lib.rs`, `tests/tests/repo_policy.rs`). Read on `origin/main` (`783975a`): INDEX Decisions "Step 12's nightly fix" (2026-12-23), `briefs/step-12-nightly-fix.md`, and step 10's question 3 answer; PR #27's body. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** none.
- **Nits:** S12-18, S12-19, S12-20 (below; for `plans/backlog.md`).
- **The cause is right, and the library isn't at fault.** The failure is the missing variable, and the lost-hold test passes every time once the server can be restarted.
- **The workflow changes are exact.** Each job restarts the server its `MORM_TEST_DSN` points at, and nothing else in either workflow changed.
- **The guard works for today's workflows.** It fails when the variable is removed from any of the three jobs, and when a new job runs the restart tests. It has blind spots for future forms (S12-18).
- **No other job lacks the integration job's setup.**
- **Ready to merge?** Yes. CI is green on both runs at the head. The dispatched nightly's property job passed with both restart tests. Every check is at 0. GitHub reports the PR `MERGEABLE`/`CLEAN`, and `git merge-tree` with `origin/main` has no conflicts. The owner merges it, since it changes workflow files.

## The cause

- **Run 51303888171 (2026-12-23):** `a_lost_held_connection_returns_connection_lost_and_frees_its_slot` panicked at `tests/src/lib.rs:138` with "with MORM_TEST_DSN, step 11's tests need MORM_TEST_RESTART".
- **Runs 50267860030 (2026-12-18) and 51031272775 (2026-12-22):** step 11's `select_1_through_every_pool_type_grows_shrinks_survives_a_restart_and_keeps_the_budget` failed with the same panic.
- **Earlier runs:** the 2026-12-07 run (47830453957) and the 2026-12-17 run (50024737859) failed only `audit` and `deny`. This matches the PR body's table.
- **Release:** `release.yml`'s `test` job had the same missing variable on `origin/main`, so the first tag would have failed.
- **The library, spot-checked:** the test passed 20 of 20 times on a throwaway Postgres 18.6 and 20 of 20 on 17.11 (`/opt/pgsql-17`). Each run had its own server, restarted with `pg_ctl` as `restart_server()` does with no DSN. The whole `hold.rs` (26 tests) and `pool.rs` (22 tests) also passed once on each version. This is consistent with the agent's 200 runs, and I saw no failure.

## The workflow changes

- **Both jobs get the same new line.** `nightly.yml` `property` and `release.yml` `test` each add `MORM_TEST_RESTART: docker restart ${{ job.services.postgres.id }}` on their `cargo test --locked --workspace` step, with a three-line comment. Nothing else in either file changed.
- **It restarts the right server.** `postgres` is the service that publishes `5432:5432` and mounts `/tmp/morm-pg`, which are the server `MORM_TEST_DSN` (`127.0.0.1:5432`) and `MORM_TEST_SOCKET` reach. `postgres-second` publishes no port.
- **Confirmed in the dispatched run's log (51349360159).** `MORM_TEST_RESTART` expanded to container `109a4f7a6402…`, the one created with `--network-alias postgres -p 5432:5432`. Both restart tests ran and passed.
- **The variable is set where `ci.yml`'s integration job sets it:** on the step, the same way.

## The guard

I mutated the workflows on a copy of the PR head and ran `every_test_run_against_a_service_container_can_restart_it` against each copy.

Caught (the test fails):

- `MORM_TEST_RESTART` removed from `ci.yml` integration, from `nightly.yml` property, or from `release.yml` test.
- The variable commented out (`# MORM_TEST_RESTART: …`).
- The variable pointed at `postgres-second.id`.
- A new job (job-level `MORM_TEST_DSN`) running `-p morm-tests --test hold`, either without the variable or with it. With it, the exact list of jobs makes a new job a deliberate edit.
- A new such job in `bench.yml` running `--workspace`.
- A new such job running `-p morm-tests` inside a `run: |` block.
- A new such job running `--test=hold` or `--tests`. These fall through to "all targets", which is the safe side.

Passes, correctly: the variable moved from the step to the job's `env:`.

Passes, slips past: see S12-18.

The guard can't pass by accident on today's three jobs. Any change to their commands that makes `runs_restart_tests` false drops the job from `checked`, and the exact-list assert fails. The PR body says the guard fails on `origin/main`'s workflows, and the mutation that removes the variable from nightly confirms it.

**Would a test outside `hold.rs` and `pool.rs` that restarts the server slip past?** Yes. `runs_restart_tests` names `hold` and `pool` by hand. A new `restart_server()` caller in, say, `smoke.rs`, run by `--test smoke` in a job without the variable, passes the guard. That's S12-18.

## Other jobs against a server

- **Which tests need the setup.** Only `config.rs`, `hold.rs` and `pool.rs` use the helpers that read step 10's and step 11's variables: `endpoints()`, `second_socket()`, `space_locale()` and `restart_server()`.
- **Which jobs run those tests.** The jobs that run them against a service container are `ci.yml` integration, `nightly.yml` property and `release.yml` test.
- **Those three now carry the full setup.** All three have `MORM_TEST_TCP`, `MORM_TEST_SOCKET`, `MORM_TEST_SECOND_SOCKET`, `MORM_TEST_SPACE_LOCALE` with its locale step, the `postgres-second` service, and now `MORM_TEST_RESTART`.
- **The other server jobs run none of those tests.** These are `ci.yml` pooler, standby and old-server, and `nightly.yml` full-chain (`-p morm-migrate --all-features`, which reads no `MORM_TEST_*` variable).
- **No gap of this kind remains.**

## Checks

All on the PR head:

- `check_coverage.py --step 12 --code crates tests benches fuzz .github`: 1304 requirements, 338 test obligations, 0 problems.
- `check_coverage.py` (plain): 1304 requirements, 338 test obligations, 0 problems.
- `check_step_refs.py`: 0 gaps.
- `budget.py`: 0 over the cap.
- `decisions_by_step.py`: 325 Decisions, 0 gaps.

CI at `72c92d5`:

- `ci` passed on push (51349278062) and on pull_request (51349355601).
- The dispatched nightly (51349360159): `property` passed (both restart tests ok), and so did `fuzz` and full chain 15 to 18. `audit` and `deny` failed on the known advisories, outside this PR.

## Findings

### S12-18 (nit): the guard names `hold` and `pool` by hand and reads only a job-level DSN

File: `tests/tests/repo_policy.rs` (`runs_restart_tests`, `every_test_run_against_a_service_container_can_restart_it`).

What's wrong: these pass the guard without the variable, all tried:

- A new restarting test outside `hold.rs` and `pool.rs`, run by `--test <it>`.
- A job whose `MORM_TEST_DSN` is set on the step or at the workflow's top-level `env:` rather than the job's.
- `cargo test --locked`, which in this virtual workspace tests every member, `morm-tests` included.
- `cargo test --all`.
- `cargo test --package morm-tests --test hold`.
- Tests run from a script (`bash .github/scripts/x.sh`).

Why it's a nit: today's three jobs are fully covered (see "The guard"). A slip is still loud: `restart_server()` panics with a message naming the variable on the first run. The only cost is that a gap in a nightly- or release-only job shows up when that job runs, not on the PR, which is how this one went 6 days. It doesn't make the library behave wrongly, lose data or mislead a user.

Recommended fix (backlog):

- Find the test files that call `restart_server(` by scanning `tests/tests/*.rs`, rather than naming `hold` and `pool`.
- Treat a DSN at step, job or workflow level alike.
- Count `--package`, `--all` and a bare `cargo test` as reaching `morm-tests`.

### S12-19 (nit): two comments still name only step 11

Files:

- `tests/src/lib.rs`: `restart_server()`'s doc comment (line 132, "for step 11's end-to-end check"). The PR updated the module doc and the panic message but not this.
- `.github/workflows/ci.yml`: the integration job's comment on the `cargo test --locked -p morm-tests` step ("Step 11's end-to-end check restarts the server"). The PR doesn't change this file.

Recommended fix: name step 12's lost-hold test too, as the new `nightly.yml` and `release.yml` comments do. Comments only.

### S12-20 (nit): "panicked before testing anything" overstates it

Files: INDEX Decisions "Step 12's nightly fix" ("panicked before testing anything"); PR #27's body ("before the test touched a hold").

What's wrong: `restart_server()` is called halfway through the lost-hold test (`hold.rs:450`). Before that, the test takes a hold, terminates its backend, and checks `ConnectionLost`, the freed slot and the reconnect. That half passed in run 51303888171. Only the restart half went untested. The pool test likewise calls it part way (`pool.rs:285`).

Recommended fix: say "panicked at the restart, so the restart half went untested". Records only.
