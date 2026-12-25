# Step 30, focused check 4: fix 7 on PR #34 at `18207fa`

This is a focused check, under "Review cap", of step 30's fix 7 on PR #34 (branch `step-30-schema-diff`, head `18207fa`). It looks only at what fix 7 changed: `git diff 09a9041 origin/step-30-schema-diff`.

**Read on `origin/main` (`df09d23`):**

- `plans/reviews/step-30-review-3.md`;
- INDEX Decisions "Step 30's review 3 choices" and "Step 30's fix 7 question";
- `plans/briefs/step-30-fix-7.md`;
- the PR body's "Fix round 7" section (choices 42 to 45).

**Read on the PR branch:**

- the changed code in `ops.rs` and `diff.rs`;
- the new tests in `diff/tests.rs` and `tests/identity.rs`;
- the README notices;
- R-1132, R-1199 and T-0274 (step 30), R-0989 (32), R-0598 and T-0211 (33), R-1098 and T-0212 (34), and R-1195 and T-0272 (41);
- the manifest's entries for those ten IDs.

`plans/models/` wasn't read or run. Settled owner decisions aren't reopened.

**Postgres:** `cargo test -p morm-migrate --all-features` ran on throwaway Postgres 18.6 and 17.11 servers. The test harness started them, with `TMPDIR` under `~/.claude/scratch/` and `CARGO_TARGET_DIR` inside this worktree's scratch. Every suite passed on both:

- unit: 19;
- catalog: 11;
- identity: 15, including both new tests;
- ops: 10;
- scratch: 9;
- tls: 1.

No 15 or 16 server could be run locally. For those versions, I read the logs of CI run 51787743707's jobs `integration (pg 15, tcp)` (160101717886) and `integration (pg 16, unix)` (160101717915). In both, `a_table_or_column_made_again_starts_its_identity_fresh` and `a_partitioned_identity_taken_back_to_serial_comes_back_as_it_was` passed, and the identity suite ran 15 tests.

## Summary

**Blocks: 1 (S30-30), a design question for the owner.** A table or column dropped and made again by a hand-written step keeps its record. A later `add_identity` on it then gets the old sequence's grants and comment, or refuses over a dropped role. That is S30-28's harm, by the one path fix 7's ops can't see.

**Nits: 0.**

Everything else in fix 7 is built as decided and tested:

- S30-28 (a), with choices 42 to 44 and the owner's Q7 (a);
- S30-25, S30-26 and S30-27;
- R-0989's new clause.

CI is green on both runs, every checker is clean, and the branch merges cleanly.

**Is PR #34 ready to merge?** Not yet. S30-30 would make the library behave wrongly: it grants privileges on a new object from a stale record, or refuses a valid forward `migrate`. Review 3 was the last full review, so under "Review cap" item 5 it goes to the owner. The owner chooses between a loud README notice (recommended, README only) and a fix with a focused check. Once that is done, nothing else holds the PR.

## S30-28 (a): records end with their table or column

**Built as decided.**

- `Op::ended_values()` names every column's setting for `create_table` and `drop_table`, the column's for `add_column` and `drop_column`, and the column's for `set_expression` from a plain column. It names none for any other kind.
- An op and its inverse end the same settings. `a_drop_or_a_make_ends_its_columns_stored_value` checks that over every kind and its inverse. The kinds that end a setting are exactly those five.
- `StoredValue::EMPTY` is `{}`. In `add_identity_sql`, `kept` is `{}`, so `nxt` is `NULL` and `kept->'grants'` and `kept->>'note'` are `NULL`. Either form then starts past the column's highest, with the default privileges and no comment.
- The stored form's refusal now tests `kept IS NULL` rather than `nxt IS NULL`. So it still refuses when nothing is given, and runs on `{}`.

**Tests.** `a_table_or_column_made_again_starts_its_identity_fresh` runs review 3's chain for a table and for a column, on 15 to 18. Its ledger records the empty value only for a setting it already holds, in op order. The test checks five things:

- the ledger reads `[record, {}, {}]`;
- the next key is 1;
- `relacl` and the comment are `NULL`;
- given the old record instead, the same step refuses, naming the dropped role;
- `rollback --to` before the first migration runs every down, and 1's down, given `{}`, runs as from nothing.

**No new object of the same name gets an old record through a typed op.** Records come only from `drop_identity`, on an identity column. A column or table that a typed op drops or makes, under the same name, ends them. So:

- a column made again (`add_column`, `create_table`, or `set_expression` from plain) starts with `{}` in the ledger, whenever the ledger held anything for it;
- within one step, no diff gives both an `add_identity` and an op that ends the same setting. `add_identity` is only for a column on both sides. The ending ops are for a column on one side only, or for one that becomes generated, which can't have identity.

The hand-written path is S30-30.

**Choice 42 is sound.** `''` is what a custom setting reads after any transaction set it, so it can't mark "given empty". `StoredValue::sql()` and the op both treat `''` as `NULL`, and `{}` holds none of the three keys.

**Choice 43 is sound.** With no record, the diff's `add_identity` already runs as from nothing. The stored form, `drop_identity`'s inverse, always has its own up's record in the ledger, so it never meets a setting that was never held.

**Choice 44, which other op kinds should end a record:**

- **Renames:** none. There's no rename op. R-0527 and `diff()` never take a missing column or table for a rename, so a rename is a drop and a make, which already end it.
- **Partition attach and detach:** none. There's no such op. The IR keeps what a partition holds on its parent (R-1174), and identity ops are on the parent only.
- **`set_type`:** right to keep the record. It's `ALTER COLUMN ... TYPE`, which keeps the column. The generated columns it drops and adds back are generated on both sides, so they can't hold a non-empty record.
- **`drop_expression` (copied on 18 for a virtual column), and `set_expression` between `STORED` and virtual:** neither needs to end it. Each rebuilds a column that is generated before it runs. A generated column holds at most `{}`, because the only way to become generated, `set_expression` from plain, ends the record.
- **`drop_schema`:** never `CASCADE`. Its tables go by `drop_table` ops first.

So no other kind needs to end a record.

**Q7 (a) is built and tested.** `drop_identity`'s inverse given `{}` runs as from nothing. It's the last leg of the test above, on 15 to 18.

## S30-25, S30-26, S30-27

**S30-25: fixed.**

- R-1195 says a partitioned table deploys that way "on Postgres 17 and 18", and that "on 15 and 16 step 30's op refuses it on a partitioned table".
- T-0272 runs the partitioned case on 17 and 18. On 15 and 16 it expects exit code `2`, naming the version, the table and its partitions, with nothing changed. That matches R-1199 and `partitioned_check`.

**S30-26: fixed by S30-20's rule.**

- `IdentitySwap::restores` is set only by inverting `replace_identity_with_default`, and the `restores` form's preflight is `owned_sequence_check` alone.
- The diff's ops have `restores: false`. So the forward `replace_default_with_identity` keeps the partitioned refusal, and `every_op_has_an_inverse_whose_inverse_is_the_op` still holds.
- `a_partitioned_identity_taken_back_to_serial_comes_back_as_it_was` passed in the pg 15 and pg 16 jobs. It compares, before the up and after the down:
  - each relation's `attidentity`;
  - the reader's schema;
  - a direct insert into a partition;
  - that the next key through the parent is past every key given.

  So the fallback isn't needed.
- R-1199, T-0274 and the README's 15 and 16 notice say what holds.

**S30-27: fixed.** R-0598 says three things:

- the recorded values, with the command and time of each, outlive their migration's `rollback` and re-run;
- they're never deleted with its rows or reset, and don't depend on a `_morm.migrations` row, as R-1096 says of `_morm.decisions`;
- the latest is the last in the ledger's order of record.

R-1098 records "as step 33 says, before the step commits". T-0212 checks that each value survives its migration's `rollback` and a `migrate` again.

**R-0989's added clause is needed and right.** `migrate` and `rollback` hold no ops, only `meta.json`. Without the ended settings in `op_data`, neither command could know which settings a `drop_table` or `add_column` ends. The clause stores them beside `Op::stored_value()` and `Op::given_value()`, which `StoredValue::new()` rebuilds, so they get the same check on an edited `meta.json`. An op and its inverse end the same settings, so storing them for the up's ops serves the down's as well.

## Checks

- `check_coverage.py --step 30 --code crates tests benches fuzz .github`: 1308 requirements, 346 test obligations, 0 problems. Plain: the same.
- `check_step_refs.py`: 60 steps, 224 pairs, 0 gaps.
- `budget.py`: 0 steps over the cap. Step 41 is at 173,181, as the brief says.
- `decisions_by_step.py`: 411 decisions, 1062 bindings, 0 gaps.
- **Manifest:** each of the ten changed IDs has a changed `text` in `manifest.json`. For the requirements, the `block` is found in its step file.
- **CI on `18207fa`:** green on both runs, push 51787736436 and pull-request 51787743707, with every job passing: integration, pooler and standby on 15 to 18, over TCP and a socket.
- **Merging:**
  - `git merge-tree` of the branch with `origin/main` (`df09d23`) has no conflicts;
  - with PR #35's branch, `step-14-statements` at `8a14010`, it has no conflicts either;
  - GitHub reports PR #34 `MERGEABLE`, `CLEAN`.

## Findings

### S30-30 (blocks; design question): a table or column dropped and made again by a hand-written step keeps its record

- **ID:** R-0598, R-1098, R-1132; S30-28 (a); R-0949's `--empty` migrations for hand-written steps
- **File:** `crates/morm-migrate/src/ops.rs` `Op::ended_values()`; the README notice "Either command gives the latest value its ledger holds ..."
- **What's wrong:** a record ends only when one of morm's typed ops drops or makes its table or column. R-0949 lets a migration carry hand-written steps (`makemigrations --empty`), and morm can't see what their SQL drops or makes. Take this chain:
  1. migration 1 takes identity off `t.id`, recording its grants, a role among them, and its comment;
  2. a hand-written migration drops `t` and creates it again, for instance to rebuild it, leaving the model unchanged;
  3. a later migration gives `t.id` identity.

  Step 3's `add_identity` is given migration 1's record. Starting past its `next` is harmless. But it also grants the old sequence's privileges, and gives the old comment, to a new table's sequence. If a role among them has been dropped since, step 3's forward `migrate` refuses, naming the role.

  This is S30-28's harm by the one path fix 7 can't reach. The README now says the record "ends with the column" when "a migration ... drops or creates the table, or the column", and it doesn't say that this holds only for morm's own ops. The same applies to a table dropped and made again outside morm.
- **Evidence:** the second leg of `a_table_or_column_made_again_starts_its_identity_fresh`, run here on 18.6 and 17.11 and in CI on 15 and 16, gives step 4 the old record. It refuses with the dropped role's name. With a hand-written drop and make there is no ended op, so that record is the latest the ledger holds, by R-0598.
- **Would it make the library behave wrongly?** Yes. It grants privileges on a new object from a stale record, or refuses a valid forward migration. The README also misleads, because it says, without the exception, that the record ends with the table or column.
- **Options:**
  - (a) **A loud README notice**, in the identity notice's paragraph. It says:
    - the record ends only through morm's own ops;
    - a table or column dropped and made again by a hand-written step, or outside morm, keeps it;
    - identity given to it later starts past the old value, gets the old sequence's grants and comment, and refuses while a role among them is dropped;
    - how to proceed: make such a change through the model, or create the role again, run `migrate`, then revoke what isn't wanted.

    R-1132 gets one clause saying the same. This costs only the README and one clause.
  - (b) **The record also holds the table's OID and the column's `attnum`**, read by `drop_identity`. `add_identity` always starts past `next`, but gives the grants and comment only when both still match. This closes the hand-written and outside-morm paths. But after a dump and restore, OIDs change, so `rollback` of a `drop_identity`, and S30-17's re-up, would give the default privileges. That would need its own notice, and new tests on 15 to 18.
  - (c) **A command or API to end a setting by hand** (say `mgr forget-identity <table>.<column>`), named in a README notice for hand-written drops. This is new surface, with its own ID and tests.

  **Recommendation: (a).** morm can't see a hand-written step's SQL. Starting past an old `next` never gives a key twice, so what's left is grants and a comment the user can see and revoke, and a refusal that names the role. A loud notice tells the user exactly that. (b) trades this case for a silent loss of grants after a restore, which is worse.

## Cleanup

- The throwaway Postgres 18.6 and 17.11 servers were started and stopped by the test harness. Their directory, `~/.claude/scratch/s30c4`, is deleted.
- The `CARGO_TARGET_DIR` and working files in this worktree's `.claude/scratch/` are deleted.
- No cargo build ran in the repository's own target directory, and nothing was pushed to the PR branch.
