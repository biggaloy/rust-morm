# Step 32, focused check 7 (fix round 6): PR #41

- **PR:** #41, branch `step-32-proof-files`, head `7d14e804`. Scope: `git diff 4aa6bf83 7d14e804`.
- **Read:** `briefs/step-32-fix-6.md`, INDEX Decisions "Owner answers (2027-01-02)" and "Step 32's fix 6 (2027-01-02)", the PR body's fix round 6 with choices 65 to 73, the changed text of steps 32, 33 and 34 and `manifest.json`, the README notices, the code and its tests. `plans/models/` not read.
- **Checker:** independent, and checks 5's and 6's; I didn't write any of it.

**Ready to merge: yes.** Nothing blocks. Three nits, each a few lines.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 502 Decisions, 0 gaps |
| CI on `7d14e804` | green, 26 of 26 jobs, both runs (53261269010, 53261277890) |
| Merge with `origin/main` | no conflict, at `756fcfce` and at `4ba85928`. At `756fcfce` (PRs #40, #47, #48 and the five dependency updates in), the plan tools give 0 problems and every `morm-migrate --all-features` test passes on 18.6 |
| Merge with #49 (`fa2b8255`) and #50 (`7c679f37`) | each on top of that merge: no conflict, and the plan tools give 0 problems. #50's needs `decisions_by_step.md` written again, one line |
| Servers | Postgres 15.20, 16.16, 17.11, 18.6; the probes' results are the same on all four unless a line says 18.6 |

**Would the tests catch each defect?** Yes, each of S32-57 to S32-63, and each part of the owner's answers. I broke the new code 22 ways on 18.6, one at a time, and a test failed for 21; the other is S32-66.

**Time,** one run each on 18.6, beside other work: with a trigger that raises for one row on every table, a comment takes 1.1 s on 20 tables and 2.6 s on 60, where `4aa6bf83` took 6.6 s and 52 s. The square is gone. A new `CHECK` on each of 20 tables takes 16 to 19 s here, triggers or not, which is the other search, and it says so on stderr as before.

Probes: check 4's to 6's 81 cases and 44 new ones, in throwaway tests, never committed. The new ones ran for a superuser on all four, and for a role that isn't one on 18.6.

## Findings

### Blocking

None.

### Nits

**S32-64. nit. Choice 69; `rows.rs`, the line for rows left out of the up.** The line for a migration whose own `UPDATE` a trigger refuses on every row isn't clear enough.

- *Evidence:* a log table whose trigger says `log is append-only`, and an up that adds a column and fills it. The run prints "16 of the 16 rows made up for public.log left out of the proof, refused by an error in the trigger function ro (ERROR: log is append-only): on a database where public.log holds such rows, this migration fails, so look for them first; where up.sql itself writes the value the constraint refuses, no row shows it beforehand, so check that statement instead; none is left, ...". A guard that raises when nothing it watches changed gives the same.
- *What's wrong:* nothing in it is false about the failure, and it's the owner's answer that it's named. But "such rows" are all rows, "look for them first" finds the whole table, no constraint is involved, and the way on isn't said. The PR body and R-0593 describe the better line, which only the writes after the up have: "that's every row the proof made up, so either ...", and how many were refused before.
- *Effect:* a hurried reader may take it for a few bad rows. The migration then fails on production and is rolled back; no row is lost.
- *Fix:* when a trigger's own error refuses every row in the up, say so. For example: "that's every row the proof made up, so this migration most likely fails on any database where public.log holds a row: change the trigger, or turn it off for that statement (`ALTER TABLE ... DISABLE TRIGGER ro`, then `ENABLE`) if the migration may do what it stops". Leave out the clause on the constraint when a trigger raised the error. Turning the trigger off is proven and sealed, and keeps the line for the writes after the up.

**S32-65. nit. Choice 71's gap; `rows.rs` `gives`, `TOLD`, `kept_on`.** It's a little wider than the PR body says, and can be closed simply.

- *Evidence:* three ups that set every price to `-1` and then add `CHECK (price >= 0)` are sealed with a line, where the same `UPDATE` alone is refused: a `DO` block with `DISABLE TRIGGER USER`, a `DO` block that sets `session_replication_role = replica`, and that same `SET LOCAL` outside any `DO` block, which choice 71 doesn't name.
- *Effect:* not silent. The line says that all 16 rows are left out, and to check what `up.sql` writes.
- *Fix, tried:* two changes. First, make the watching trigger with `ENABLE ALWAYS`, and turn it on again with `ENABLE ALWAYS` in `morm_tell`, so it fires under `replica` too. Second, when the up's raw text says `disable trigger` more often than its tokens do, as it does when one is inside a `DO` block's or a function's body, count the columns as written. That second part can only refuse an up that already fails on every made-up row, and the message's way on, the constraint in the next migration, works there too. With both, the three are refused with the right message, my other cases come out as before, and all 30 tests of `makemigrations.rs` pass on 18.6. What's left is an existing function the up only calls, which turns the table's triggers off itself.

**S32-66. nit. `writes.rs` `leave`, `Way::refused`.** The count of rows refused before the migration leaves out those a constraint refused by itself. Counting them too fails no test, though the line says "its triggers or an error refused". One case with a chain's `CHECK` beside its trigger would hold it.

## Checked and right

- **S32-57:** the four kinds of right trigger are written: `ends > starts` as a trigger and as a `CHECK`, `nights := ends - starts` with `CHECK (nights > 0)`, a code's format, a role check. A strict `current_setting` is still refused, as it isn't the trigger's own error, and the message now says that the proof sets none and how to read it.
- **S32-58:** an order that needs a line beside one bad price, circular keys with one bad row, and two deferred children: written, and only the bad row is named.
- **S32-59:** the changed helper now reads "15 of 16 when inserted and 14 of 15 when updated", and "before this migration ... 1 of 16 ... and 0 of 15".
- **S32-60:** `RETURN NULL`, `UPDATE OF`, `WHEN (OLD.* IS DISTINCT FROM NEW.*)` and the same in an `IF` are named. The new table whose trigger always fails is refused. A `DELETE` trigger isn't seen, and the README says so. An `AFTER` trigger that returns `NULL`, and `suppress_redundant_updates_trigger`, aren't named, rightly.
- **S32-61 to S32-63:** the advice is gone with its refusal; time as above; both parts are now held by tests.
- **Question 11 (S32-57):** built as given. A trigger that raises its own error for every row is named, in the up and after it, on old and new tables. A missing column, a lost table and a `NULL` in a required column on every row are still refused.
- **Question 9:** built as given. Refused: a backfill of the wrong sign, one that matches no row, one left out in a later step, an archive row's `NULL`, a type change `USING 0`, a foreign key's wrong default. Named as before: a new constraint on an old column, even when it refuses all 16 rows and the up writes another column.
- **Choice 50's replacement:** `ADD COLUMN ... NOT NULL` with no value is refused, and both ways on work: a value, or the column now and `NOT NULL` in the next migration, which is sealed with the `NULL` row named. It doesn't refuse what works: a default, one dropped again in the same up, an identity, `serial`, or generated column, a seeded foreign key, and a column filled by an `UPDATE`, a `DO` block, a function, a trigger, or in another step.
- **Question 10:** built as given. Functions, types, tables and schemas match on databases whose default privileges give fewer or more, before and after each up and each down, over a chain that makes, grants, revokes, drops and makes again, with an `ALTER DEFAULT PRIVILEGES` of its own. A grant the chain set itself, changed by hand since, is seen.
- **R-0600 and R-0601:** right for steps 33 and 34. I ran both gates as they're now written, with `fingerprint::read_after`, up and down two hand-written chains, on databases with their own changes to `public` and to default privileges: every read matches. Of eleven changes by hand, the eight to a managed object are seen. The other three aren't: an owner's own grant taken away, two ways, as choice 73 says, and a new grant to `PUBLIC` on a table, which the chain never listed.
- **Changed text:** R-0593, R-0595, R-0600, R-0601, `manifest.json` and the README agree with each other and with the code, but for S32-64's line.
- **PR body:** accurate, but for S32-64 and S32-65.

## Ready to merge?

Yes. S32-50 to S32-63 are fixed, the owner's three answers are built as given, and no ordinary trigger I tried goes wrong. The nits are in the words of one line, a gap the line already points at, and one test; they can go in before the merge or in the next change to these files.
