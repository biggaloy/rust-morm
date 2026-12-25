# Step 30, review 2 (check): PR #34 at `b205301`

This is review 2 of step 30 (diff and typed ops), PR #34, branch `step-30-schema-diff`, head `b205301`, under "Review cap": a check of fix rounds 1 to 4, not a second deep review. Scope: `git diff ca66051 origin/step-30-schema-diff`.

**Read on the PR branch:** `rules.md`, step 30's file and its Reads list (`29-schema-ir.md`, the named parts of `39-safe-forms.md`), the changed text in steps 32, 33, 34 and 39, `check_step_refs.py`, the README notices, and the changed code and tests in `crates/morm-migrate`.

**Read on `origin/main` (`d847865`):** `plans/reviews/step-30-review-1.md`, INDEX's step 30 entries from "Step 30 built" to "Step 30's fix 4 question", `plans/briefs/step-30-fix-1.md` to `-fix-4.md`, and the PR body.

`plans/models/` wasn't read or run. Settled owner decisions aren't reopened.

**Postgres:** probes ran on a throwaway Postgres 18.6 in this worktree's `.claude/scratch/`, over a socket under `~/.claude/scratch/`. The SQL came from the PR's own code: a scratch binary read two databases with `catalog::read`, then printed `plan(diff(..))` and its `inverse()`. No 15, 16 or 17 server could be run locally. Claims about those versions come from CI run 51758401278 (job 160007560355, `integration (pg 15, tcp)`) and from the step text.

## Summary

**Blocks: 4 (S30-17 to S30-20).** S30-17 and S30-20 are design questions for the owner.

- **S30-17 misleads, and gives keys twice; design question (R-1132, R-0553):** rolling back the diff's `add_identity` and migrating again gives out keys again that were given and then deleted. The down's `drop_identity` declares `none`. Nothing records its next value on the way down, and the re-up's `add_identity` restarts after the column's highest value.
- **S30-18 behaves wrongly (R-0558, choices 13 and 15):** a type change or a generation change that rebuilds a generated column drops that column's unique key without first dropping another table's foreign key that references it. Postgres refuses, and a valid diff fails.
- **S30-19 misleads the later steps (R-0989, R-0608, R-1098):** steps 32 to 34 are told to store each `Preflight` and the stored value's setting in `op_data`, and to run and give them from there. But step 30's API can't rebuild either one from stored data, and a `Preflight`'s message isn't a fixed string that could be stored.
- **S30-20 misleads a user; design question (R-1132, Q3 as extended by S30-7):** on Postgres 15 and 16, a migration that takes identity off a partitioned table's column runs, but its `rollback` is always refused, because the down is `add_identity`. Neither the README nor T-0274 says so.

**Nits: 4 (S30-21 to S30-24),** for `plans/backlog.md`.

**Is PR #34 ready to merge?** No. It needs a fix round for S30-18 and S30-19, and the owner's answers on S30-17 and S30-20. Everything else holds:

- every review 1 finding and every owner answer is fixed as decided;
- CI is green on both runs of the head;
- every checker is clean;
- the branch merges cleanly with `origin/main` and with step 14's branch.

## Review 1's findings and the owner's answers

| Finding or answer | Status at `b205301` |
|---|---|
| S30-1 | Fixed. `drop_expression` keeps values and declares `none`, and its inverse declares `lossy`. `set_expression` uses `SET EXPRESSION` where it can, and otherwise drops and re-adds the column in one `DO` block that carries the column's privileges, statistics target, options, storage, compression and extended statistics. **Probes on 18.6:** a `STORED` expression and type change kept `{r2=r/postgres}` and statistics `77` up, down and up, with recomputed values `6, 15` / `4, 10` / `6, 15`. A `VIRTUAL` column with a CHECK that stops being generated kept `4, 10` both ways. |
| S30-2 | Fixed for the three diffs review 1 named. **On 18.6:** a generated column carried by two retyped columns ran up, down and up and ended equal to the models. So did one whose new expression reads a new column while its old expression reads a dropped one. The ordering is a sort over fixed ranks, so it can't loop. S30-18 is a case it still fails. |
| S30-3 | Fixed. `drop_extension` is at rank 24. **On 18.6:** `citext` to `text`, and `uuid_generate_v4()` to `gen_random_uuid()`, each with its extension dropped, ran up, down and up, keeping the row. |
| S30-4 | Fixed. `set_type` carries `linked` and declares `ACCESS EXCLUSIVE` on it. The lock test checks this against `pg_locks` on 15 to 18 in CI. |
| S30-5 | Fixed. `dropped_sequences_check` on `drop_column` and `drop_table`, tested in CI. |
| S30-6 | Superseded by the owner's later answers. `drop_identity` declares `none` and its down gives back the next value read on the live database. S30-17 covers the direction this leaves open. |
| S30-7, Q3 | Fixed. `partitioned_check` on `add_identity` and `replace_default_with_identity`, with the 15 and 16 wording in R-1132, R-1199, T-0274 and the README. S30-20 covers the down this also refuses. |
| S30-8 | Fixed. The rows half compares values. |
| S30-9 | Fixed: three notices, plus a fourth for the `rollback`-only down. Each gives what it does, when it's right, what you give up and how to proceed. |
| S30-10, Q1, Q2 | Text written in steps 32, 33, 34 and 39. S30-19 covers the API the text relies on. |
| S30-11 to S30-16 | Fixed. `merge` gives `SHARE ROW EXCLUSIVE` for `SHARE` with `SHARE UPDATE EXCLUSIVE`, which I checked against Postgres's conflict table. Every other part matches the PR body. |
| Fix 1 question (b), fix 2 Q2 (a) and Q3 (a), fix 3 Q4 (a), fix 4 Q5 (b) | Built as decided (details below). |

What each answer is built as, in `drop_identity_sql` and in `add_identity_sql(stored)`:

- **Fix 1 (b) and fix 2 Q2 (a):** the next value is read under the sequence's lock, from `last_value`, `is_called` and the increment, into `morm.next_<hash>`, set with `set_config(..., true)`.
- **Fix 2 Q3 (a):** `Direction` gives `min`, `least`, `<` and `seqmin` for a negative increment.
- **Fix 3 Q4 (a):** `relacl` is stored exploded, with the comment.
- **Fix 4 Q5 (b):** `to_regrole` refuses a dropped grantee, naming it.

**The setting (choices 26, 27 and 33):**

- **It can't leak across steps.** It is transaction-local, and `NULLIF(.., '')` reads a placeholder reset at commit as no value.
- **Two columns can't share it.** The FNV-1a input separates the schema, table and column with `NUL`, which no identifier holds.
- **An edited value can't inject SQL:**
  - `next` is cast to `numeric`;
  - the privilege is checked against `SELECT`, `UPDATE` and `USAGE`;
  - the grantee goes through `quote_ident` and `to_regrole`;
  - the note goes through `%L`;
  - `literal()` escapes the value given to `set_config`.

  The setting's name, read back from `op_data`, isn't checked; S30-19 covers that.

**A descending identity reuses no value** in the code paths read: `hi + ident_inc` and `ahead` both follow the sign. The CI tests on 15 to 18 cover all three places.

## Changed step text, `check_step_refs.py`, the fix rounds' choices

- **Steps 30 and 39:** the R-1132, R-1199 and T-0274 additions match the code. R-1168's two sentences and T-0254's sentence tell step 39 what to build.
- **Steps 32 to 34:** R-0989, R-0598, R-0608, R-1098, T-0209, T-0211 and T-0212 say what each command runs and records. The exception is S30-19: they name an API that can't be used as written.
- **`check_step_refs.py`:** the `NOT_READ` counts are right, and the checker reports 0 gaps. The reason `_RUNS` gives, "each check carries its own SQL and message", is what S30-19 finds untrue of the API.
- **Choices 13 to 34** are sound, and none contradicts the plan or a decision. The exceptions:
  - choice 15, whose rebuild misses other tables' foreign keys (S30-18);
  - choice 30, whose "`rollback` uses `StoredValue::give`" has no way to build a `StoredValue` without an `Op` (S30-19).

## Checks

- `check_coverage.py --step 30 --code crates tests benches fuzz .github`: 1308 requirements, 346 test obligations, 0 problems. Plain: the same.
- `check_step_refs.py`: 60 steps, 224 pairs, 0 gaps.
- `budget.py`: 0 steps over the cap; step 41 is at 179,609.
- `decisions_by_step.py`: 411 decisions, 0 gaps.
- **CI on `b205301`:** green on both runs, push 51758394659 and pull-request 51758401278, with every job passing. In the pg 15 TCP job, the identity suite ran 10 tests, `a_descending_identity_never_gives_a_key_twice` and `a_dropped_identity_comes_back_with_its_sequences_privileges_and_comment` among them.
- **Merging:** `git merge-tree` of the branch with `origin/main` (`d847865`), and with `origin/step-14-statements` (`c3285eb`), has no conflicts, and GitHub reports `MERGEABLE CLEAN`.
- **Regressions:** none found. Review 1's "holds" list still holds where it was rechecked: lock modes, preconditions, R-1199's op, and the name check.

## Findings

### S30-17 (blocks; design question): a rollback of `add_identity` and a migrate again give out deleted keys again, while the down declares `none`

- **ID:** R-1132, R-0553, R-0556
- **File:** `crates/morm-migrate/src/ops.rs` `data_effect()` (`drop_identity` is `none`), `add_identity_sql` with `stored: false`; steps 33 and 34 (R-0598 and R-1098 record and give only in the `migrate` to `rollback` direction)
- **What's wrong:** R-1132 says "no key the dropped sequence gave is given again, even one whose row was deleted", and so `drop_identity` declares `none`. That holds only when `drop_identity` is a forward op that `migrate` records. When the diff gives `add_identity`, on a column with no default, its down is `drop_identity`:
  - `rollback` records nothing (R-1098 only gives values);
  - the migration's `up.sql` holds `add_identity` with `stored: false`, so a later `migrate` restarts the identity after the column's highest value.

  Keys the first identity gave, whose rows were deleted, are given again. This is S30-6's harm in the other direction, and the op still declares `none`. The same holds across a chain, for example `rollback --to` over migrations that drop identity, add it and drop it again: the earliest down's value predates the identity the middle migration made.
- **Evidence:** on 18.6, with the plan the PR's code gives from `t(id bigint primary key)` to `t(id bigint generated by default as identity primary key)`:
  1. up;
  2. insert 5 rows (1 to 5), and delete 4 and 5;
  3. down (`drop_identity`, declared `none`);
  4. up again;
  5. the next insert returned `4`.
- **Would it mislead a user?** Yes. A down declared `none` leads to a key being given twice.
- **Options:**
  - (a) `rollback` reads the down's `drop_identity` value before each step commits, as `migrate` does, and records it in its ledger, keyed by the setting. `migrate`, applying a migration whose `add_identity` has such a record, gives it in the step's transaction. `add_identity` with `stored: false` reads the setting when it's given, and starts from the further along of it and the value after the highest. R-1132, R-0598, R-1098 and their test obligations say so.
  - (b) `drop_identity` declares `lossy` when it is the down of the diff's `add_identity`, and `none` only as a forward op, with a README line that a re-up after that rollback can give a deleted key again.
  - (c) A README notice only.

  **Recommendation: (a).** It's the only option where no key is given twice. It matches the owner's choices in fix rounds 2 and 3, and it reuses their mechanism. It adds about a sentence to R-1132, which step 41 reads, so pair it with S30-21's trim.

### S30-18 (blocks): a rebuilt generated column's unique key is dropped while another table's foreign key still references it

- **ID:** R-0558; choices 13 and 15
- **File:** `crates/morm-migrate/src/diff.rs` `table_ops` (`rebuilt`, `carried_by_type`), and the constraint rebuild that follows it
- **What's wrong:** when a type change carries a generated column (choice 15), or a `set_expression` rebuilds one (choice 13), every constraint and index on the table that names the column is dropped and added back. A foreign key on another table that references the column's unique key or primary key is left in place, so dropping the key fails.
- **Evidence:** on 18.6:
  - `t(b int, g int GENERATED ALWAYS AS (b * 2) STORED UNIQUE)` and `u(r int REFERENCES t(g))`, with `b` changed to `bigint`, plans `drop_constraint`, `set_type` and `add_constraint`. Up, down and up each failed with `cannot drop constraint t_g_key on table t because other objects depend on it` / `constraint u_r_fkey on table u depends on index t_g_key`.
  - A changed expression alone (`b * 3`, through `SET EXPRESSION` on 18) planned and failed the same way.

  A stored generated column can be referenced: Postgres accepted the setup. A plain type change on a referenced key isn't affected, since it rebuilds nothing.
- **Would it make the library behave wrongly?** Yes. A valid diff fails partway.
- **Fix:**
  - For each rebuilt column, also drop, then add back last, every foreign key in the before schema, on any table, that references it and that the diff leaves in place. Postgres drops and re-adds them at the foreign key ranks.
  - Declare those tables' locks, as `linked` does.
  - Add a case to `ops.rs`, run up, down and up with rows, under the lock test.

### S30-19 (blocks): steps 32 to 34 are told to store and rebuild checks and stored values that step 30's API can't rebuild

- **ID:** R-0989 (step 32), R-0608 and R-0598 (step 33), R-1098 (step 34); choices 11 and 30
- **File:** `crates/morm-migrate/src/ops.rs` `Preflight` and `StoredValue`
- **What's wrong:** each command is told to work from stored data:
  - R-0989 says `op_data` holds each check `Op::preflight()` gives, "its SQL and message", and the setting `drop_identity`'s value is read into;
  - R-0608 says `migrate` runs those checks from `op_data` with no models;
  - R-1098 says each down step gives the recorded values through `StoredValue::give()`.

  But neither type can be rebuilt from stored data:
  - **`Preflight`:** its fields (`sql`, `subject`, `advice: &'static str`, a private `Reason`) are private, and it has no constructor and no serialized form. Its message isn't a fixed string. `check()` builds it from the rows, grouping dependents by sequence or naming the version and partitions. That is what T-0211's "naming the sequence, the column and the view" needs.
  - **`StoredValue`:** it holds a private `setting`, and only `Op::stored_value()` makes one. `migrate` and `rollback` have no `Op`s.

  So the commands can't do what their text and the PR body's "use this when" lines say without changing step 30's API. A setting name read back from an edited `op_data` also goes unchecked into `set_config`. That's no worse than the verbatim `down.sql` an edited ledger can already change, but it isn't what choice 33 implies.
- **Would it mislead?** It misleads the steps that build on it. It doesn't change what the library does today.
- **Fix:**
  - Add `Preflight::to_op_data()` and `Preflight::from_op_data()`: a stable text form of the SQL, subject, advice and kind, round-tripped by a unit test.
  - Add `StoredValue::new(setting)` (or `from_setting`), which accepts only `morm.next_` followed by 16 lowercase hex digits.
  - Reword R-0989's "its SQL and message" to "in the form `Preflight::to_op_data()` gives". Its test obligations need no change.

### S30-20 (blocks; design question): on Postgres 15 and 16, taking identity off a partitioned table's column can't be rolled back, and nothing tells the user

- **ID:** R-1132, T-0274; Q3 (a) as extended to `add_identity` by S30-7; the README notice "On Postgres 15 and 16, identity can't be added to a partitioned table's column"
- **File:** `crates/morm-migrate/src/ops.rs` `preflight()`: `AddIdentity { .. }` gets `partitioned_check` whatever `stored` is, and `DropIdentity` doesn't
- **What's wrong:** `drop_identity`'s down is `add_identity` (`stored`), which carries the 15 and 16 partitioned refusal. On those versions:
  - `migrate` takes identity off a partitioned table's column with no check;
  - every `rollback` of that migration is refused with exit code `2` until the server runs 17.

  The README notice talks only about "giving such a column identity", and its "how to proceed", "keep the column as it is", doesn't apply once the up has run. T-0274 doesn't mention the down.

  Also, review 1's CI evidence showed that on 15 and 16 the partitions held no identity after `ADD GENERATED` on the parent. If the same holds for the partitions before this up, the down would restore exactly the state before the up, the one Q3's refusal guards against. I couldn't check this: no 15 or 16 server ran here, and T-0265's "reads none" is the reader's rule, not `attidentity`.
- **Would it mislead a user?** Yes. A migration that can't be undone runs with no warning.
- **Options:**
  - (a) Keep the refusal, and make `drop_identity` on a partitioned table refuse on 15 and 16 too, so no one-way migration runs. R-1132, T-0274 and the README say so.
  - (b) Let `drop_identity`'s own down run on 15 and 16, since it restores the before state. Keep the refusal for the diff's `add_identity` and R-1199's op. A CI check on 15 and 16 should show the partitions read the same before the up and after the down.
  - (c) Keep both as they are, and have the README notice and T-0274 say the `rollback` is refused there.

  **Recommendation: (b)**, if the 15 and 16 check confirms the state matches. Otherwise (a). (c) leaves a migration nobody can undo.

### S30-21 (nit): step 30's text that step 41 reads could be shorter

- **ID:** R-1132, T-0274; step 41's budget (179,609 of 180,000; about 179,885 with PR #35)
- **What's there:** R-1132's addition restates the sequence lock and next-value read that R-1199 already words. It also ends "the lowest value, the value below it, and `least` for `greatest`", which "every comparison ... runs the other way" already implies. Suggested wording, with the same meaning:

  > On Postgres 15 and 16, the op on a partitioned table is refused, as R-1199 says for its own. Its inverse, `drop_identity`, on a column with no default, reads the identity's sequence's next value, `relacl` and comment as R-1199's inverse does, into a setting local to the transaction that `Op::stored_value()` names: step 33's `migrate` records it before the step commits, and step 34's `rollback` gives it back in the down's transaction. This op, as that inverse, starts from the further along of that value and the value after the column's highest, so no key the dropped sequence gave is given again, leaves a used-up sequence used up, and restores the `relacl` and comment; given no value, or a grant to a dropped role, it refuses, changing nothing, naming the role. So `drop_identity` declares `none`. For a negative increment every comparison here and in R-1199 runs the other way.

  This saves about 80 to 100 tokens. T-0274's addition could drop "on another session and" and "also after more keys were given and deleted once the plan was made" (step 33's T-0211 tests the live case) for about 30 more.
- **Fix:** apply this with S30-17's text, so the round adds nothing net to step 41.

### S30-22 (nit): R-1183 doesn't say a partition's held key's comment is compared

- **ID:** R-1183 (step 29), R-1177 (step 34); S30-15's fix
- **File:** `crates/morm-migrate/src/schema.rs` `key_matches`, `HeldKey::comment`
- **What's wrong:** S30-15's fix records and compares a held key's comment. So a partition whose model declares `pk` with another comment no longer "matches the key it holds", and step 34's `verify` will report it as drift. R-1183 and R-1177 still word the match as name and columns only. The code is consistent with R-0528, which lists comments.
- **Fix:** a clause in `proofs.md`, or in R-1183 when step 29's text is next touched: a declared `pk`'s comment is the held key's.

### S30-23 (nit): the PR body's records

- **File:** PR body
- **What's wrong:**
  - "Requirements covered" still describes R-1132, R-1200 and T-0274 as at `ca66051`. It leaves out the 15 and 16 refusal, `drop_identity`'s stored value with its grants and comment, the direction rule, and `drop_column` and `drop_table`'s checks.
  - "End-to-end result" cites `ca66051` and "identity 6, ops 10".
  - "Owner decisions" leaves out the answers from fix rounds 1 to 4.
  - Question 5 still reads "Built as (a); recommendation: (a)" under its "Answered (b)" heading.
- **Fix:** correct them in place, as "Review process" item 2 says.

### S30-24 (nit): two public calls have no "use this when" line

- **File:** PR body, "Use this when" lines
- **What's wrong:** `StoredValue::sql()` and `StoredValue::give_sql()` are public and have no line.
- **Fix:** add a line for each, or make them crate-private. S30-19's new constructors need lines too.

## Cleanup

- The throwaway Postgres 18.6, its data directory under this worktree's `.claude/scratch/`, its socket directory `~/.claude/scratch/s30r2`, the scratch probe binary and its `CARGO_TARGET_DIR` (inside `.claude/scratch/`) were all removed after the review.
- No cargo build ran in the repository's own target directory.
