# Step 30, review 3 (last full review): PR #34 at `09a9041`

This is review 3 of step 30 (diff and typed ops), PR #34, branch `step-30-schema-diff`, head `09a9041`, under "Review cap": the last full review, focused on fix rounds 5 and 6. Scope: `git diff b205301 origin/step-30-schema-diff`.

**Read on the PR branch:** the changed code and tests in `crates/morm-migrate` (`ops.rs`, `diff.rs`, `error.rs`, `diff/tests.rs`, `tests/identity.rs`, `tests/ops.rs`), the README notices, the changed text in steps 29, 30, 32, 33, 34 and 41, `check_step_refs.py` and `write_reads.py`, step 41's whole file, and step 12's "Performance and memory / Behind a pooler" and step 30's "Migrations / Typed operations" parts that step 41 now reads.

**Read on `origin/main` (`ba86457`):** `plans/reviews/step-30-review-2.md`, INDEX Decisions from "Step 30's review 2" to "Step 30's focused fix 6", `plans/briefs/step-30-fix-5.md` and `-fix-6.md`, and the PR body's fix round 5 and 6 sections (choices 35 to 41).

`plans/models/` wasn't read or run. Settled owner decisions aren't reopened.

**Postgres:** probes ran on throwaway Postgres 18.6 and 17.11 servers, started by the test harness with `TMPDIR` under `~/.claude/scratch/` (the socket paths are too long for the worktree). A scratch integration test, never committed, used the PR's own `catalog::read`, `diff`, `plan` and `inverse`. No 15 or 16 server could be run locally. Claims about those versions come from CI run 51780990666 (jobs `integration (pg 15, tcp)` 160080162420 and `integration (pg 16, unix)` 160080162324), whose logs I read, and from the code.

## Summary

**Blocks: 4 (S30-25 to S30-28).** S30-28 is a design question for the owner.

- **S30-25 misleads step 41 (R-1195, T-0272):** step 41 says identity added to a partitioned table's column reaches every partition and deploys as on a plain table, and tests it on Postgres 15 to 18. But step 30, which it now reads only in part, refuses that op on 15 and 16 (R-1199).
- **S30-26 misleads a user (R-1199, the S30-20 notice):** on 15 and 16, a migration that takes a partitioned table's identity back to `serial` runs, but its `rollback` is always refused. The down is R-1199's op, which always carries the partitioned check. The README says such a `rollback` runs on every version. This is S30-20's harm, for R-1199's pair.
- **S30-27 misleads steps 33 and 34 (R-0598, R-1098):** Q6 (a)'s "latest value the ledger holds ... from any migration" needs the recorded values to outlive their migration's `rollback` and its re-run. But R-0598 puts them in `_morm.steps`, a migration's per-step state. R-1096 says a pending migration has no `_morm.migrations` row. Nothing says the values survive, or what "latest" is ordered by.
- **S30-28 behaves wrongly; design question (R-1132, R-0598, R-1098, Q6 (a)):** the latest record for a column's setting applies to any later `add_identity` on a column of that name, even after the table or column was dropped and made again. So a new table's identity sequence is granted the privileges, and given the comment, that an unrelated old sequence had. If one of those roles has since been dropped, a forward `migrate` refuses, naming the role.

**Nits: 1 (S30-29),** for `plans/backlog.md`.

**Is PR #34 ready to merge?** No. Under "Review cap" item 5, each of S30-25 to S30-28 goes to the owner, who chooses: fix it now with a focused check, or queue it with a loud README notice. S30-25, S30-26 and S30-27 have a clear fix. S30-28 needs a choice first. Everything else holds:

- every review 2 finding, both owner answers and Q6 (a) are built as decided;
- CI is green on both runs of the head;
- every checker is clean;
- the branch merges cleanly with `origin/main` and with step 14's branch.

## Review 2's findings, the owner's answers and Q6

| Finding or answer | Status at `09a9041` |
|---|---|
| S30-17 (a) | Fixed. The diff's `add_identity` reads the setting `drop_identity` on its column leaves (`Op::given_value()`, the same name as `Op::stored_value()`). It refuses nothing when the setting is unset, and starts from the further along of the given value and the value after the column's highest, restoring the grants and comment. `a_rolled_back_identity_added_again_gives_no_deleted_key` is review 2's case. It gives 6, not 4, through the setting and in hand, and passed on 15 to 18 in CI. R-1132, R-0598, R-1098, T-0274, T-0211 and T-0212 say what each command records and gives. S30-27 and S30-28 cover what the ledger text still leaves open. |
| S30-18 | Fixed. `referencing_rebuilt` drops, and adds back last, every foreign key on another table that references a rebuilt column and that the diff leaves in place. **Probes on 18.6 and 17.11:** `rk.g` was a generated `UNIQUE` column, also part of `UNIQUE (a, g)`, and `rk.b` changed to `bigint`. Three tables referenced it with different forms (below). Up, down and up each ended with `Schema ==` the model. `pg_constraint` read `rr_fk true true true ncs 'fk note'`, `rr2_fk false true false adf` and `rr3_r_fkey true false false ras`, as built. The step's `LOCK TABLE`s named `rk`, `rr`, `rr2` and `rr3` at `ACCESS EXCLUSIVE`. Each drop declared `ACCESS EXCLUSIVE` on both tables, and each add declared `SHARE ROW EXCLUSIVE` on both, with `scan` false for the `NOT VALID` one. |
| S30-19 | Fixed (details below). |
| S30-20 (b) | Fixed for `drop_identity`. Its inverse (`add_identity`, `stored`) carries no partitioned check. `a_partitioned_identity_dropped_comes_back_as_it_was` compares, before the up and after the down, each relation's `attidentity`, the reader's `Schema` and what a direct insert into a partition does. It passed in the pg 15 and pg 16 jobs. S30-26 is the same case for R-1199's pair, which wasn't covered. |
| S30-21 | Applied. R-1132 and T-0274 are shorter, and R-1132's 15 and 16 refusal is said once, in R-1199. |
| S30-22 | Fixed. R-1183 and R-1177 say a held key's comment is compared, which matches `key_matches`, including a model with no `pk` matching only a held key without a comment. |
| S30-23 | Fixed at `c538eb1`. Fix 6 made some records stale again (S30-29). |
| S30-24 | Fixed. There are "use this when" lines for `StoredValue::new()`, `sql()` and `give_sql()`, `Op::given_value()`, `Preflight::to_op_data()` and `from_op_data()`. |
| Q6 (a) | Built as decided. R-1132, R-0598 and R-1098 say each command gives the latest value the ledger holds for a setting, from any migration and either command. T-0274, T-0211 and T-0212 test it. `a_chain_of_identity_changes_rolled_back_gives_no_deleted_key` keeps a ledger as an ordered list and shows 11 under the rule, and 6 (a deleted key) under the earlier one. The op is unchanged, which is right: it already takes the further along. |

The three foreign keys in S30-18's probe:

- `rr_fk`: `ON DELETE CASCADE ON UPDATE SET NULL DEFERRABLE INITIALLY DEFERRED`, with a comment;
- `rr2_fk`: `(a, g) MATCH FULL ON DELETE SET DEFAULT DEFERRABLE NOT VALID`, over a row that violates it;
- `rr3_r_fkey`: `ON UPDATE RESTRICT`.

**S30-19 in detail:**

- `Preflight::to_op_data()` writes four fixed keys through morm-core's JSON writer.
- `from_op_data()` refuses, with `Error::OpData` (exit code 1):
  - text that isn't JSON or isn't an object;
  - any other set or order of keys, a duplicate key included;
  - a non-text value;
  - a `check` other than `sequence` and `partitioned`.
- The message is still built from the rows at run time.
- `StoredValue::new()` accepts only `morm.next_` and exactly 16 lowercase hex digits. Uppercase, a 17th digit, a quote and `search_path` are each refused in the unit test.

**Injection:**

- The stored value itself still can't inject SQL:
  - `next` is cast to `numeric`;
  - the privilege is checked against `SELECT`, `UPDATE` and `USAGE`;
  - the grantee goes through `quote_ident` and `to_regrole`;
  - the note goes through `%L`;
  - `literal()` escapes what `set_config` is given.
- A stored check's `sql` is run as written, which is the trust `up.sql` and `down.sql` already have. `meta.json` sits under the same checksum and in the same ledger row, and `query` sends one statement.

## Step 41's narrowed Reads (choice 41)

I read step 41's whole file. Its text names step 12 twice:

- R-1234's "step 12's rule on tracked startup parameters" is R-0670.
- T-0297's `pooler` job "as step 12 sets it up", with "its second 1.26.1 instance with `ignore_startup_parameters = TimeZone`", is R-1238's job description, its second bullet.

T-0313's "behind 1.22 and 1.26.1 with the caches on" is also R-1238's. All of these sit in "Behind a pooler". Nothing in step 41 uses step 12's `db.hold()`, jobs, `standby` job, context or test obligations. Its one `pool_stats()` is step 11's and step 14's.

It names step 30 three times: R-1195 twice (R-1132's op and R-1199's op) and its context quote. It also relies, unnamed, on R-0551's `data_effect` (`lossy`, R-1111) and on the inverse of R-1132's op (T-0272's `rollback`). Both sit in "Typed operations". None of step 30's "Principles", "Source of truth", "Managed enums" (R-0987, R-1175) or test obligations is relied on.

So step 41 reads everything of steps 12 and 30 its text relies on, and the narrowing loses nothing. But reading R-1199 shows a contradiction in step 41's own text, S30-25.

**Figures:** `budget.py` gives step 41 172,590 on the branch, and 172,786 on the tree merged with `origin/step-14-statements` at `ce1866f` (now past the `c3285eb` the PR body cites), 0 steps over the cap.

## Changed text in steps 29, 30, 32, 33, 34

- **R-1132, R-1199 and T-0274 (step 30):** these match the code, apart from S30-26.
- **R-1183 (step 29) and R-1177 (step 34):** these match `key_matches`.
- **R-0989 (step 32):** it says to store each check "as `Preflight::to_op_data()` writes it", and each op's setting, which `migrate` and `rollback` rebuild with `StoredValue::new()`. That's exactly the API.
- **R-0608 (33) and R-1098 (34):** they read the checks through `from_op_data()`.
- **R-0598, R-1098, T-0211 and T-0212:** they say when values are recorded and given. S30-27 is what they leave out about where the values live.
- **`check_step_refs.py`:** `_RUNS`'s reason is now true of the API.

## Checks

- `check_coverage.py --step 30 --code crates tests benches fuzz .github`: 1308 requirements, 346 test obligations, 0 problems. Plain: the same.
- `check_step_refs.py`: 60 steps, 224 pairs, 0 gaps. On the tree merged with step 14's branch: 228 pairs, 0 gaps.
- `budget.py`: 0 steps over the cap. Step 41's figures are above.
- `decisions_by_step.py`: 411 decisions, 1062 bindings, 0 gaps.
- **CI on `09a9041`:** green on both runs, push 51780985909 and pull-request 51780990666, with every job passing. In the pg 15 and pg 16 jobs, the identity suite ran 13 tests, among them:
  - `a_rolled_back_identity_added_again_gives_no_deleted_key`;
  - `a_chain_of_identity_changes_rolled_back_gives_no_deleted_key`;
  - `a_partitioned_identity_dropped_comes_back_as_it_was`.

  `every_op_and_its_inverse_move_a_database_between_both_states` passed too.
- **Merging:** `git merge-tree` of the branch with `origin/main` (`ba86457`), and with `origin/step-14-statements` (`ce1866f`), has no conflicts.

## Findings

### S30-25 (blocks): step 41 says identity added to a partitioned table deploys as on a plain table on 15 to 18, which step 30 refuses on 15 and 16

- **ID:** R-1195, T-0272 (step 41); R-1199's last sentence (step 30), Q3 (a) as extended by S30-7
- **File:** `plans/plan-approved/steps/41-rolling.md`
- **What's wrong:** R-1195 says "On a partitioned table, Postgres gives the identity added to the parent's column to every partition, so the release made with that migration ... deploys the same way". T-0272, "on Postgres 15–18", has a case "On a partitioned table whose `id` gets identity the same way": `migrate` runs, and the `db_set` release connects after it.

  On `origin/main` step 30 had no such refusal. Since fix round 1, though, R-1199 (which step 41 reads) says that on Postgres 15 and 16 "the diff's R-1132 op, on a partitioned table, is refused with exit code `2` before the first step". `partitioned_check` does that. So T-0272's partitioned case can't pass on 15 and 16, and R-1195 promises a deploy that `migrate` refuses there. Fix rounds 1 to 6 changed step 30's rule but not step 41's text.
- **Would it mislead?** It misleads step 41's builder: two step texts it reads disagree, and a test obligation can't be met.
- **Fix:** in R-1195, "On a partitioned table, on Postgres 17 and 18, Postgres gives ...; on 15 and 16 step 30's op refuses it, as R-1199 says". In T-0272, run the partitioned case on 17 and 18, and on 15 and 16 assert that `migrate` exits with code `2`, naming the version, the table and its partitions, with nothing changed. That's about 50 tokens in step 41.

### S30-26 (blocks): on 15 and 16, a partitioned table's identity taken back to `serial` can't be rolled back, though the README says it can

- **ID:** R-1199, R-1200, T-0274; S30-20 (b) and its README sentence
- **File:** `crates/morm-migrate/src/ops.rs` `OpKind::preflight()`: `ReplaceDefaultWithIdentity(s)` always gets `partitioned_check`, also as the inverse of `ReplaceIdentityWithDefault`; README "On Postgres 15 and 16, identity can't be added to a partitioned table's column"
- **What's wrong:** R-1199 says a diff that takes identity off a column and gives it back a `serial` default gives `replace_identity_with_default` as a forward op. Its down is `replace_default_with_identity`, which carries the 15 and 16 partitioned refusal whichever way it runs. So on 15 and 16, for a partitioned table with an identity column (made by `create_table`, which nothing refuses):
  - `migrate` of a model going back to `serial` runs, with only `identity_sequence_check`;
  - every `rollback` of it exits with code `2` until the server runs 17, with advice ("keep the column as it is") that no longer applies once the up has run.

  The README sentence fix 5 added says "Taking identity off such a column runs on every version, and so does its `rollback` ... only a migration that gives a column identity is refused". That's untrue here. S30-20 (b) fixed this only for `drop_identity`'s pair.
- **Evidence:**
  - On 18.6 and 17.11, `pt (id integer GENERATED BY DEFAULT AS IDENTITY, k integer NOT NULL) PARTITION BY LIST (k)`, with a partition, against the same table with `id serial`, plans `replace_identity_with_default` and `set_default`.
  - The inverse plan's `replace_default_with_identity` carries the check `{"check": "partitioned", ... "current_setting('server_version_num')::integer < 170000" ...}`, so on 15 and 16 it returns rows for any partitioned table, even one with no partitions.
  - No 15 or 16 server ran here, so whether that down restores the state before the up there (the condition S30-20 (b) set) is untested.
- **Would it mislead a user?** Yes. The README says the `rollback` runs. And a migration that can't be undone runs with no warning, which is what S30-20 found.
- **Fix:** apply S30-20 (b) as decided:
  - mark R-1199's op when it's the inverse (as `add_identity` has `stored`), and leave the partitioned check off that form;
  - add a 15 and 16 CI test that the partitions, the reader's schema and a direct insert read the same before the up and after the down;
  - if they don't match, refuse `replace_identity_with_default` on a partitioned table on 15 and 16 instead (S30-20's fallback);
  - in either case, R-1199, T-0274 and the README sentence say what holds.

### S30-27 (blocks): steps 33 and 34 don't say a recorded value outlives its migration's rollback and re-run, or what "latest" means

- **ID:** R-0598, R-1096 (step 33), R-1098 (step 34); S30-17 (a), Q6 (a)
- **File:** `plans/plan-approved/steps/33-execution.md`, `34-recovery.md`
- **What's wrong:** R-0598 puts each value "in `_morm.steps`: per-step state ... and batch cursors". R-1096 says "A pending migration has no `_morm.migrations` row", and says why `_morm.decisions` doesn't depend on one. Nothing says the same of the values. Yet both decided rules need records that outlive their own migration:
  - **S30-17's case:** `rollback` of the migration that added identity records the down's value. The migration is then pending, with no `_morm.migrations` row. The next `migrate` of that same migration must find the record before it resets that migration's per-step state.
  - **Q6's chain:** `rollback --to` gives one migration's down a record from another.

  A step 33 builder who keeps step state per applied migration, deleted on `rollback` or reset when it's applied again, as "per-step state" suggests, loses exactly the records these rules give. "Latest" also has no order: the text doesn't say it's the order recorded.
- **Would it mislead?** It misleads steps 33 and 34. T-0212's new clause would catch the loss, but the requirement the builder works from doesn't say what to build.
- **Fix:** a clause in R-0598: these values, and the command and time each was recorded, are kept after their migration is rolled back or applied again, are never deleted with its rows or reset, and don't depend on a `_morm.migrations` row, as R-1096 says of `_morm.decisions`; "latest" is the last recorded. In R-1098, "records its own ... as R-0598 says, before the step commits". That's about 40 tokens. Step 41 reads steps 33 and 34 whole, and has the room.

### S30-28 (blocks; design question): a column's record applies after its table or column was dropped and made again, granting an old sequence's privileges to a new one

- **ID:** R-1132, R-0598, R-1098; Q6 (a), fix 3's Q4 (a) and fix 4's Q5 (b)
- **File:** `crates/morm-migrate/src/ops.rs` `stored_setting` (the name is a hash of schema, table and column only), `add_identity_sql`, `RESTORE_GRANTS`; the giving rule in R-0598 and R-1098
- **What's wrong:** under Q6 (a), every command gives each `add_identity` "the latest value the ledger holds for its setting, from any migration". The setting names a column by schema, table and column name, not by object. Take this chain:
  1. migration 1 takes identity off `t.id`, recording its sequence's next value, grants and comment;
  2. migration 2 drops `t` (or the column `id`);
  3. a later migration creates a new `t` with a plain `id`;
  4. a still later one gives it identity.

  Step 4's `add_identity` is given migration 1's record. It starts past the old value, which is harmless. It also restores, on a new table's sequence, every grant and the comment the old one had, though no model or person asked for them. If one of those roles was dropped in the meantime, for reasons unrelated to this table, step 4's forward `migrate` refuses, naming the role, and the README says to create the role again. Nothing in the text or tests covers a record outliving its object, so it's a gap the owner hasn't decided.
- **Would it make the library behave wrongly?** Yes. It grants privileges on a new object from a stale record of another one, or refuses a valid forward migration.
- **Options:**
  - (a) A record ends when its column ends. `drop_table`, `drop_column`, `create_table` and `add_column`, of a column whose setting the ledger holds, record an empty value for that setting as they run, in either command. Then a later `add_identity` is given nothing and runs fresh, and the chain cases inside one column's life are unchanged. Their inverses do the same. R-1132, R-0598, R-1098, T-0211 and T-0274 say so, with a test of the chain above.
  - (b) A record given to the diff's `add_identity` carries only `next`. Its grants and comment are restored only when the record is the down's value of that same migration (S30-17's re-up). This is simpler, but it still refuses nothing, and it loses grants along Q6's chain.
  - (c) A README notice only.

  **Recommendation: (a).** It keeps every decided case, uses the ledger the commands already write, and adds an op method (`Op::ended_value()` or similar) beside `stored_value()` and `given_value()`.

### S30-29 (nit): the PR body's records after fix 6

- **File:** PR body
- **What's wrong:**
  - "End-to-end result" still cites `c538eb1` and "identity 12", while the head is `09a9041` and the pg 15 and 16 jobs ran 13.
  - "Requirements covered", T-0274, doesn't list the chain test.
  - "Open questions", item 3, still reads as open ("When this is decided ..."), though "Owner decisions" records Q3 (a).
  - Fix 5's and fix 6's figures cite step 14's branch at `c3285eb`, while it's now `ce1866f`. Merged, step 41 is at 172,786, not 172,781.
- **Fix:** correct them in place, as "Review process" item 2 says.

## Cleanup

- The throwaway Postgres 18.6 and 17.11 servers were started and removed by the test harness. Their directory, `~/.claude/scratch/s30r3`, is deleted.
- The scratch test file `crates/morm-migrate/tests/zz_r3_probe.rs` was never committed, and is deleted.
- The `CARGO_TARGET_DIR` inside this worktree's `.claude/scratch/`, the merged-tree copy used for `budget.py`, and the CI logs are deleted.
- No cargo build ran in the repository's own target directory.
