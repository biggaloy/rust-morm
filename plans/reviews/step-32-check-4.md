# Step 32, focused check 4 (fix round 3): PR #41

- **PR:** #41, branch `step-32-proof-files`, head `67b72981`. Scope: `git diff 5c199f64 origin/step-32-proof-files`, less the merge of main.
- **Read:** `reviews/step-32-review-3.md`, INDEX Decisions "Step 32's review 3" and "Owner answers (2027-01-01)", `briefs/step-32-fix-3.md`, the PR body's fix round 3, the changed step text and `manifest.json`, the README notices, the code and its tests. `plans/models/` not read.
- **Checker:** independent; I didn't write any of it.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 502 Decisions, 0 gaps |
| CI on `67b72981` | green, every job, both runs (53160800810, 53160807349) |
| Local, Postgres 15.20, 16.16, 17.11, 18.6 | the makemigrations suite (24 tests) passes on 15, 17 and 18; on 16 all but `every_feature_runs_from_its_version_and_not_before`, since my 16 build has no libxml; CI ran it |
| Merge | no conflict with `origin/main` (`ac81a50e`), PR #40, #47, #48 or #49, each alone. With main, #47 and #48 together the plan tools give 0 problems (504 Decisions), and workspace clippy `-D warnings` is clean |
| PRs #40 and #48 | conflict with each other in `tests/Cargo.toml`; nothing to do with #41 |
| `cargo doc -D warnings`, `lint.rs:162` | main's, not this PR's: commit `c6525867` (step 31), and `origin/main` gives the same warning at its line 172. No CI job runs it, and main has six more such warnings. The PR adds four of its own in `morm-migrate` (S32-49) |

**Would the new tests catch each defect?** Yes. I undid the round's fixes 19 ways, one at a time: the `REFERENCES` rule; each of the publication, function, type and wrapper readings; the first `schema_before`; the leaving out, its update, its second run, the emptied table, the chain's own constraints, and leaving out too many rows; the carriage return, the strings setting, a function that isn't volatile; swapped names and `DROP IDENTITY`; `value` and `format`. A test failed each time. None covers S32-42 to S32-44.

Probes: throwaway tests beside `tests/makemigrations.rs`, never committed, run on the head and, for comparison, on `5c199f64`.

## Findings

### Blocking

**S32-42. blocks. R-0593, R-0949, S32-36; README. `rows.rs` `blame`, `added`.** Leaving rows out hides a broken trigger and a wrong backfill. The migration is sealed, or written, where `5c199f64` refused it. Behaves wrongly, and misleads; no rows are lost, but writes to the table, or the migration itself, fail in production.

- *Evidence (all four servers; `5c199f64` refused each, checked on 18.6):* on `item (id, name NOT NULL, price)`:

| Migration | Now |
|---|---|
| a new `log (who NOT NULL)` and an `AFTER INSERT OR UPDATE` trigger on `item` that writes `NULL` to it | sealed, every row left out; every write to `item` fails from then on |
| a new `updated_at NOT NULL DEFAULT now()` and a `BEFORE INSERT OR UPDATE` trigger that sets it to `NULL` | the same |
| a new `CHECK`, and a trigger that always sets a value it refuses | the same |
| models that add a `CHECK` to a log table, whose rows a trigger the chain has on `item` then breaks | `Written`, exit `0` |
| the log trigger copying the nullable `price` into a `NOT NULL` column | sealed, 1 row left out; any later write with no price fails |
| `ADD m int; UPDATE ... WHERE <never true>; ALTER m SET NOT NULL` | sealed, every row left out; fails on any table with a row |
| a backfill with the wrong sign, then `CHECK (price >= 0)` | sealed, 9 rows left out |
| `INSERT INTO archive SELECT id, NULL FROM item`, `label NOT NULL` | sealed, every row left out |

- *Why:* any refusal by a new constraint is put down to the row, though a trigger or the up's own SQL made the value. Once the rows are gone, the rows written after the up don't show it either: the trigger refuses those inserts, `write_after` passes over a constraint's refusal of an insert, and the update then has no row. With an `UPDATE`-only trigger the fault is still refused.
- *What the user is told:* a `NOT PROVEN:` line, and exit `0`. It says "on a database where `item` holds such rows, this migration fails ... so look for them first". For the triggers that's untrue: the migration passes and every later write fails. For the backfills there is nothing to look for, since the rows were fine. The README, R-0593 and the PR body each say a broken trigger still fails the proof.
- *Fix, the triggers:* a refusal raised in a trigger (the error's context names its function, or the update is refused by a constraint that's validated, which the stored row already met) isn't the row's. Keep it a refusal unless other rows of that table pass the same write, and then say that later writes of such rows fail. A test with an `INSERT OR UPDATE` trigger.
- *Fix, the backfills, for the owner, since choice 50 reads the answer literally:* **(a, recommended)** when no row of a table is left and what refuses them reads a column the up adds or writes, refuse, as before this round: no database with a row in it can run that. Otherwise leave them out, and have the line say the up's own statements may have made the value. **(b)** Keep it as built, with the line and the README saying so.

**S32-43. blocks. R-0600 (step 33), R-0595, S32-35. `meta.json`'s `objects`.** The gate still refuses the chain's first migration on a database whose `public` schema isn't a fresh one's. The read before the up now matches; the one after doesn't. Would behave wrongly when step 33 is built.

- *Evidence (all four servers):* a chain of two migrations whose models are all in a schema `app`, restricted as R-0600 says. On a live database where someone ran `REVOKE ALL ON SCHEMA public FROM PUBLIC`, `DROP SCHEMA public`, `COMMENT ON SCHEMA public` or `DROP EXTENSION plpgsql`, the first migration's `schema_after` doesn't match, and neither does the second's `schema_before` or `schema_after`. So the first `migrate` rolls back. A fresh database, an added grant on `public`, another owner, and a pre-15 `public` all match.
- *Why:* `objects` lists everything database A holds after the up, so it takes in `public`, its comment and grants, and `plpgsql`, which the chain neither made nor manages. R-0600 itself says "unmanaged objects can't fail a run". The first of these is common hardening. It was so before this round; the round fixed the `schema_before` half only.
- *Fix:* leave out of `objects`, and so of both fingerprints, what database A held before the chain's first migration and no migration changed. Say so in R-0595 and R-0600, and run the new gate test on a database with `public` hardened and one without it.

**S32-44. blocks. R-0593, S32-36. `rows.rs` `lost`, `makemigrations.rs` `way_on`.** When the down fails on a constraint that isn't the dropped column's, the run gives a wrong reason or advice that can't work. Misleads.

- *Evidence (all four servers):* `item.category REFERENCES category`; the models drop `category` and the key, and keep the column. The down makes `category` again, empty, and the key fails on `item`'s rows.
  - Refused, saying to "change the rows first, in a migration of your own". I did that on 18.6 (`UPDATE item SET category = NULL`): the same refusal, since the made-up rows go in after the chain. What works is two migrations, the key first and the table next; nothing says so. Dropping a `UNIQUE` column another table's key names is the same.
  - If `item` also loses an unrelated nullable `note`, it's `Written`: "no rows made up for `item`, since the down makes `note` again with no value its constraints take". `note` takes `NULL`; the cause is the key. The README's way on, to make the field `Option`, is already so.
- *Why:* `lost` takes any dropped column of the refused table as the cause.
- *Fix:* count a column as the cause only when the constraint that refused, or the `NOT NULL`, is on it. Give a down's refusal by a foreign key its own way on: drop the key in one migration and the table in the next. Test both.

### Nits

**S32-45. nit. `MadeUp::notes`.** The line can read "14 of the 13 rows": a row that went in only once another was left out is counted as refused, not as there. Most of S32-42's cases print it.

**S32-46. nit. R-0949, S32-37; `report`.** More ordinary hand-written SQL is now `lossy`, and the run says only that it wrote the "data effects", neither which nor why: an index or `CHECK` over your own `IMMUTABLE` function (so the down of a dropped index asks for `--accept-data-loss`), which the README names, and two it doesn't: `ALTER FUNCTION touch() SET ...` beside the trigger function it makes, where nothing is called, and with `citext` installed Postgres's own `replace(text, ...)`, since functions are told apart by name only. The cost is an unneeded flag. *Fix:* print each way's effect, with the statement that made it `lossy`; don't read `ALTER FUNCTION f(` as a call.

**S32-47. nit. README, `rows.rs` `read_in`.** The notice says a row a new "unique index" refuses is left out; one on a materialized view the migration makes isn't, and is still refused.

**S32-48. nit. `rows.rs`.** It always ends, but each new constraint that refuses a row costs about one database copy per row. One run on 18.6, with a new `CHECK` on each table: 20 tables 30 s, 40 tables 78 s; one of 200 tables, 14 s. Nothing is printed meanwhile. *Fix:* say what it's doing, or halve the rows instead of adding them one by one.

**S32-49. nit. `cargo doc`.** Four new warnings in `morm-migrate`: a public item links to the private `prove_hand_written`, and `write` is ambiguous three times.

## Checked and right

- **S32-33:** fixed for every name in the table, qualified or not; a real call beside a foreign key is still found.
- **S32-34:** review 3's cases are refused by name, with a way on that works. No false refusal: every extension my servers could load (59 to 71 runs a server), dropped by the models and made again by the down, is `Written`, as superuser and, for the trusted ones, as a plain `CREATEDB` role.
- **S32-35:** `schema_before` is right for the first migration and every later one, and `rebase-chain` works it out again for a moved one. S32-43 is what's left.
- **S32-36, question 8:** review 3's three cases are written, as a plain role, and so are several constraints at once, constraints that refuse every row, foreign keys in a chain, a cycle and to the same table, an exclusion constraint, a changed type with a `CHECK`, and by hand a partitioned table's `CHECK` and `UNIQUE`, an attached and a default partition, and a deferred or `NOT VALID` key. A constraint the chain had, renamed or not, an up's own bad row that needs no made-up row, and an `UPDATE`-only trigger are still refused. Each row left out is named in `left_out` and a `NOT PROVEN:` line, the count apart (S32-45).
- **Question 7** is recorded as answered in the PR body.
- **S32-37 to S32-41:** fixed, each hidden loss now `lossy`.
- **R-0576 (step 38)** fits that step: what it undoes is this step's rule, and its `down_fill` covers the `NOT NULL` case.
- **PR body:** accurate, but for "a broken trigger still fails it" (S32-42), and "a column its down can't fill" (S32-44). `manifest.json` matches the step files.

## Ready to merge?

No. S32-42 to S32-44 block. S32-42 makes the library behave wrongly and misleads, and is new in this round; S32-43 would make step 33 refuse ordinary databases; S32-44 misleads. None loses rows. By the review cap they go to the owner: I recommend fixing all three now, S32-45 and S32-46 with them, and a focused check on those lines only. S32-42's backfill half needs the owner's choice.
