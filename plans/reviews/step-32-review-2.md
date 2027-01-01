# Step 32, review 2 (a check of fix round 1): PR #41

- **PR:** #41, branch `step-32-proof-files`, head `7e08324`. Scope: `git diff 16f6ecd origin/step-32-proof-files` (no merge of main in it).
- **Read:** `reviews/step-32-review-1.md`, INDEX Decisions "Step 32's review 1", "Step 32's review 1 choices" and "Step 32's fix round 1", `briefs/step-32-fix-1.md`, the PR body, the changed text in steps 31, 32, 33 and `manifest.json`, the README notices, the code and its tests. `plans/models/` not read.
- **Reviewer:** independent; I didn't write any of it.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 483 Decisions, 0 gaps |
| CI on `7e08324` | green, every job, both runs (52075870756, 52075863596) |
| Local, Postgres 15.20, 16.16, 17.12, 18.6 | `cargo test -p morm-migrate --all-features` passes on each (17 makemigrations tests); `morm-admin --features postgres-tests` passes on 18.6 |
| Merge with `origin/main` (`6f5f94d`) and PR #40 (`ffb7e93`) | no conflict; on the tree with both, the plan tools pass (496 Decisions) and workspace clippy `-D warnings` is clean |

Probes: a throwaway test file beside `tests/makemigrations.rs`, and one test in `lint_tests.rs`, never committed. They compared `pg_dump --schema-only` before the up and after the down. All but the lint one (18.6 only) ran on all four servers, with the same results. I didn't run the new tests on the old code: they use the new API, so they don't compile there. They assert what review 1's probes saw fail.

## Findings

### Blocking

**S32-21. blocks. R-0591, S32-3, choice 32. `attached.rs`, `makemigrations.rs` `held`.** A dropped table's down still loses things silently, and the migration is written as proven. Behaves wrongly, and misleads.

- *What's wrong:* `held` reads the same list before and after as the restore does, and the IR doesn't hold the rest, so nothing compares what neither knows. R-0591 and the README say what can't be made again is refused, naming it.
- *Evidence, each `Written` with no refusal:*
  - a **partitioned table** (`PARTITION BY RANGE (at)`) comes back as a plain table. Only a partition's place under a parent is refused, not the parent itself;
  - an `UNLOGGED` table comes back logged, and a typed table (`OF ty`) plain;
  - a rule with `DISABLE RULE` comes back **enabled**, so a disabled `ON INSERT DO INSTEAD NOTHING` starts dropping inserts (`pg_rewrite.ev_enabled` isn't read);
  - `toast.*` options, `CLUSTER ON`, an index column's `SET STATISTICS`, an identity sequence's own name and comment, and a named `NOT NULL` on 18 are gone.
- *A dropped column:* a grant on its identity sequence is lost silently. A grant on its `serial` sequence is refused, though R-0591 says the down restores it. Extended statistics are refused when the dropped column comes before the other one, since the column comes back last and the definition reads `b, a`. Dropping both columns of one statistics object fails with "statistics object "public.s1" does not exist", because it's dropped twice.
- *Fix:* read and restore the rule state, persistence, toast options, clustered index, index statistics targets and identity sequence's name, comment and grants, for a column too. Refuse, naming it, a partitioned or typed table and anything else not restored. Drop and restore each statistics object once, and compare its columns as a set. Test each through a catalog comparison that doesn't share `attached::read`'s list.

**S32-22. blocks. R-0949, R-0595, S32-4, choice 33. `makemigrations.rs` `prove_hand_written`.** A hand-written down that loses data is sealed `down_data_effect: none`. Loses data once step 34's `rollback` trusts it (R-0951), with no `--accept-data-loss` asked.

- *What's wrong:* only the up's rows are compared (`effect(.., &m.down, false)`). The down has just the schema diff and each statement's first word, so DDL that rewrites or drops rows and ends at the same definition reads as safe.
- *Evidence, all sealed `none`:*
  - **the enum route the refusal itself recommends** (question 7): up `ALTER TYPE mood ADD VALUE 'happy'`; down swaps the type with `ALTER COLUMN m TYPE mood USING (CASE WHEN m::text = 'happy' THEN NULL ...)`. Every `happy` is lost;
  - down `DROP TABLE t; CREATE TABLE t (...)` with the same definition;
  - down `(SELECT wipe());`, where `wipe()` deletes rows: a statement that starts with `(` has no first word, so `writes_rows` misses it.
- The up has a smaller hole: on a table whose `CHECK` no synthetic row fits, `ALTER COLUMN a TYPE text USING 'abcde-1234567'` rewrites every row and is sealed `none`.
- *Fix:* compare rows across the down as well, with rows written after the up in place (new enum labels among them). Also mark a direction `lossy`, whatever the rows show, when it holds `ALTER COLUMN ... TYPE`, `USING`, a `DROP TABLE`, `DROP COLUMN` or `DROP TYPE`, a `CREATE TABLE AS`, or a statement whose first token isn't a listed word. An unneeded `lossy` only costs a flag. Test the three cases, and say in the README what isn't detected.

**S32-23. blocks. R-0596, S32-6, choice 37. `files.rs` `finish_rebase`.** Killed inside a folder's removal, a rebase isn't finished by the next run. Behaves wrongly; stops a developer.

- *What's wrong:* `remove_dir_all` isn't atomic, and removes files in no set order. An old folder is recognised only by its `meta.json`, and `remove` is read whenever `ready` exists.
- *Evidence (each state built by hand from a ready staging folder):*
  - `ready` left, `remove` already gone, during the last removal: every `rebase-chain` fails with "No such file or directory", and every other command says to run `rebase-chain`. The moves were already complete;
  - an old folder that lost its `meta.json` first: the next run finishes, removes the staging folder and leaves the half folder, so the chain is refused as "isn't a whole migration";
  - the same where the old folder's name is also a new one's (`0003_migration`, S32-6's own layout): "Directory not empty" on every run.
- *Fix:* list every old folder by name in the journal, not only twins, and rename each into the staging folder (one atomic step) before anything is deleted. When all moves are in, delete `ready` first, then the rest. Don't remove a listed name that a new folder has already taken. Test every stop point, mid-removal ones included.

**S32-24. blocks. R-0600 (step 33) and `manifest.json`, S32-8, choice 35; docs of `Schema::fingerprint` and `Meta::objects`.** Step 33 as worded refuses every migration that drops an object. Would behave wrongly when built.

- *What's wrong:* the text restricts the live read to "the objects a migration's `meta.json` lists in `objects`" for both checks. `objects` lists what the chain holds *after* the up, while `schema_before` covers what it held before.
- *Evidence:* a migration that drops `u`, and a live database exactly at `schema_before`: the whole live schema's fingerprint matches it, and the same schema restricted to the migration's own `objects` doesn't.
- *Fix (text only; the files already hold enough):* `schema_before` is checked against the live schema restricted to the **parent** migration's `objects` (none for the first migration), and `schema_after` against this migration's `objects` with the parent's, so an object the up should have dropped is still seen. Say the same in the two docs.

**S32-25. blocks. R-0619, R-0594, S32-9. `lint.rs` `by_size`, `cli/mgr/lint.rs`.** With `--url`, `mgr lint` hides every size-judged finding on a table a `was` renames. Misleads.

- *What's wrong:* after S32-9 the ops that follow a table's rename name the new table. `by_size` looks that name up in the live sizes and the chain's schema, finds it in neither, and takes it for a table the migration creates.
- *Evidence (18.6):* `big` renamed to `events` by `was`, `n` from `integer` to `bigint`, and a live `big` of 500,000 rows. Without `--url`: `table-rewrite:set_type public.events.n`. With `--url`: no finding, nothing named as missing.
- *Fix:* map each renamed table to its old name before reading its size and the chain, and test it with `--url`.

**S32-26. blocks. R-0602, S32-10, choice 38. `makemigrations.rs` `FEATURES`, `features`; README.** The table misses forms a model can use, and the README's list of what's left out reads as complete. The proof passes and production refuses: behaves wrongly, and misleads.

- *Tokenizer miss:* `random(min, max)` isn't found when its first argument starts with a sign or a quoted name: `random(-1, 1)`, `random("lo", 10)`. `CallWithArgs` takes any `Other` token for the closing parenthesis.
- *Missing, each run on all four servers:* `XMLSERIALIZE(... INDENT)`, and `'0x1F'::int` and `'1_000'::int` in a string (16); jsonpath methods such as `'$.a.bigint()'` (17); `jsonb_strip_nulls(j, true)`, `reverse(bytea)` and `to_number(x, 'RN')` (18). Each fails on the version before. None is in the table, the README's list or choice 38, while R-0602 says each addition is in the table or named in the notice.
- *Fix:* give `)` its own token, add the entries text can tell (`XMLSERIALIZE ... INDENT`, the two-argument `json_strip_nulls` and `jsonb_strip_nulls`), name the rest in the notice, and go through the three releases' function and data type notes once more.

### Nits

**S32-27. nit. `features`.** A call qualified with a user's schema, such as `app.uuidv7()`, is taken for Postgres's own, and the refusal offers no way on for it. By reading, database B holds no user function yet, so such a model can't be built today; it matters once routines are managed.

**S32-28. nit. R-0590.** An `integer` column made `serial`, or a `serial` column whose sequence has another name, is refused with only Postgres's "relation "public.t_n_seq" does not exist": no op makes the sequence for a column that stays, and the message doesn't say how to go on. A dropped column that a trigger, policy or publication's column list names is refused with Postgres's text in the same way.

**S32-29. nit. Records.** The PR body's fix round 1 section says "CI: see the last line", and there is no such line, so CI on `7e08324` isn't recorded. The comment above `a_hand_written_migration_is_proven_and_sealed`'s data fix says "both ways are marked lossy", but the test asserts the down is `none`.

**S32-30. nit. R-0595.** The pinned-hash test's schema holds only a schema, a table with one column and a key, and a grant. A change to how any other kind is written (enum, sequence, constraint, index, view, routine, trigger, policy) wouldn't be seen.

**S32-31. nit. Messages.** The enum refusal and its README notice name "steps 51 and 57", which mean nothing outside this plan. By reading, `rebase-chain` prints "isn't diverged: nothing to do" after it has just finished a stopped rebase.

**S32-32. nit. R-0591.** A column option other than `n_distinct` and `n_distinct_inherited` is left out of the restore and of the comparison, and only a code comment says so. The Postgres 15 to 17 builds used here put one of their own (`pg_attver`) on each column. Say it in the README notice.

## Checked and right

- **S32-1:** a name is carried only to one the model declares, and for a column's rename only on that one column; review 1's two cases are tested.
- **S32-2:** `serial` to `bigserial` and back, a new `serial` column, a table with one, and changed sequence options and comments all give the same dump after up and down, and the up runs again. Grants left out of "reaches the models" (choice 31) is right.
- **S32-3, what works:** triggers (constraint, transition-table, replica and disabled ones), policies, row security flags, statistics, storage, compression, owner, replica identity by index, exclusion and deferrable constraints, sequence options and grants on a dropped table come back the same. A changed owner with that owner's revoke is refused, naming each grant.
- **S32-4:** every other command refuses an edited migration, an edit with a later migration after it is refused, and `--plan` writes nothing. A hand-changed `data_effect` breaks the checksum, so it's worked out again.
- **S32-5, S32-6, S32-7:** twins, renumbering of default names, refusals that change nothing, stops before `ready` and between moves, and staging folders behave as R-0596 says.
- **S32-8:** the form is unambiguous: text is quoted and escaped, every object and field is on a line of its own, and the `-` of a grant's missing part can't collide, since a column's or a routine's grant has its own kind. Destructuring makes a new IR field a compile error there. `objects` and `restrict` agree.
- **S32-11 and the nits S32-12 to S32-20:** as the PR body says, S32-20's CI line aside (S32-29).
- **Question 7:** the refusal is clear: it names the type, exits `2`, writes nothing and gives a way on that works on all four servers (but see S32-22 for what that way records). The choice itself is the owner's.
- **Changed text:** `manifest.json` matches the step files.

## Ready to merge?

No. S32-21 to S32-26 block. None needs a new owner decision: S32-21 follows the owner's "naming any it can't", and S32-26 the owner's "full table". S32-22 would lose data once `rollback` is built; S32-21, S32-23, S32-24 and S32-26 would make the library behave wrongly; S32-25 misleads a user. Question 7 is still with the owner.
