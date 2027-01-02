# Step 32, focused check 6 (fix round 5): PR #41

- **PR:** #41, branch `step-32-proof-files`, head `4aa6bf83`. Scope: `git diff e2c60c72 4aa6bf83`.
- **Read:** `briefs/step-32-fix-5.md`, INDEX Decisions "Step 32's focused check 5 (2027-01-02)" and "Step 32's fix 5 (2027-01-02)", the PR body's fix round 5, the changed step text and `manifest.json`, the README notice, the code and its tests. `plans/models/` not read.
- **Checker:** independent, and check 5's; I didn't write any of it.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 502 Decisions, 0 gaps |
| CI on `4aa6bf83` | green, every job, both runs (53225606456, 53225611970) |
| Merge | no conflict with `origin/main` (`0db199be`), nor with PR #40 (`8243e3fc`), #47, #48 or #49 (`515b30ac`), each alone. With main the plan tools give 0 problems (517 Decisions) |
| Servers | Postgres 15.20, 16.16, 17.11, 18.6; every result below is the same on all four unless it says otherwise |

**Would the new tests catch each defect?** Yes, each of S32-50 to S32-56. I broke the new code 16 ways on 18.6, one at a time, and a test failed for 14; the other two are S32-63. None covers S32-57 to S32-61.

**Time,** one run each on 18.6, a migration by hand on a chain of:

| Chain, and the migration | `4aa6bf83` | `e2c60c72` |
|---|---|---|
| 100 migrations, a comment | 1.7 s | 1.6 s |
| 100 migrations, an audit trigger, a comment | 2.1 s | 2.1 s |
| 100 migrations, a trigger that raises for one row, a new `CHECK` | 4.3 s | refused (S32-50) |
| 20 tables, a new `CHECK` on each | 9.1 s | 8.9 s |
| the same, and an audit trigger on each | 15.8 s | stopped after nearly 3 minutes |
| the same, and a trigger that raises for one row on each | 15.6 s | stopped after 4 minutes |
| 100 tables, an audit trigger on each, a comment | 3.3 s | 10.1 s |

The two `e2c60c72` runs with an audit trigger on each table had other runs beside them, so those two are upper bounds.

Probes: 90 cases in throwaway tests, never committed, 41 of them new shapes; on 18.6 most ran on `e2c60c72` too, and some on `5c199f64`.

## Findings

### Blocking

**S32-57. blocks. R-0593, README, choice 61. `writes.rs` `judge`.** A right trigger is refused, with no way on, when no made-up row happens to meet its condition. Behaves wrongly, and misleads.

- *Evidence,* each on a table that took rows, and each refused:

| The trigger | Why no made-up row passes |
|---|---|
| `IF NEW.ends <= NEW.starts THEN RAISE` on two required dates | the proof gives both columns the same value in every row |
| `IF NEW.name !~ '^[A-Z]{3}-[0-9]+$' THEN RAISE` | no made-up text is such a code |
| writes `current_setting('app.user')` to an audit table, or the same with `true` into a `NOT NULL` column | the proof sets no such setting |
| the chain's trigger sets `nights := ends - starts`; the migration adds `CHECK (nights > 0)` | as the first |

- *Choice 61's facts:* it says such a trigger "raises its own error for every one". It raises for every row the proof made up, which isn't every insert. The same rule as `CHECK (ends > starts)` is written, with a line that no row is left; so is the same trigger on a table the migration makes, or on one the chain has.
- *The way on:* "change the trigger's function so that the rows it should take go through" is already so, and revoking `INSERT` would stop the writes the trigger is there to allow. Nothing else is offered.
- *Before:* `e2c60c72` and `5c199f64` refused them too, so this isn't new; the brief's rule asks for it.
- *Fix, which needs no choice:* give a table's columns values that differ within a row, such as each column's list started at another place, so that some row has `ends` after `starts`. I tried that with one line changed in `proof.rs` `inserts`, on 18.6: the first and the last are written, with 7 of 13 and 7 of 11 rows named. For a setting, have the refusal say that the proof sets none, and that `current_setting(..., true)` with a fallback goes through.
- *For the owner, with choice 61,* since a format or a role check can still refuse every row: **(a, recommended)** when a trigger raises the error itself for every row, name it, as for a new table: no row went in, nothing about the trigger was proven, test it. Any other fault on every row stays refused: a missing column, a `NULL` in a required one, a value a constraint refuses. A condition written the wrong way round is then named, not refused. **(b)** Keep the refusal, say that the trigger may be right and the made-up rows wrong, and give a way to go on that says so, such as an answer to a decision.

**S32-58. blocks. R-0593; `writes.rs` `put_in`, `updates`.** A check that's right at `COMMIT` is refused when one other row is wrong. Behaves wrongly; new in this round.

- *Evidence:* a deferred constraint trigger that says an order needs a line is written. With a second one in the chain that refuses a negative price, the same migration is refused: "no row the proof made up can be inserted into public.ord". So is a circular pair of deferred foreign keys with a deferred trigger that refuses one row's `NULL`. `e2c60c72` wrote both.
- *Why:* rows that hold only together are put in together and checked once. One bad row fails that check, and it's counted against all of them. The updates tried in the same transaction then fail on that row's pending check too.
- *Fix:* when the check at the end fails, take out the rows that fail it, one at a time, and try the rest together; try the updates only on a transaction with nothing pending. Test both.

**S32-59. blocks. `writes.rs` `leave`, choice 64; README.** A line says `as before this migration` for rows this migration broke. Hides a fault.

- *Evidence:* the chain's trigger refuses a price that `ok(price)` says is wrong, which is `NULL` alone. The migration replaces `ok` with one that's wrong for every price but one. Sealed: "13 of the 14 rows ... left out when inserted after the up, and 12 of 13 when updated, ... (ERROR: bad price), as before this migration". It was one row before. `e2c60c72` refused it.
- *Why:* `same` asks only whether the error's code was met before and the triggers' own functions are unchanged. It compares neither how many rows nor which, and a helper's change isn't seen.
- *Fix:* say `as before` only when no more rows are refused, inserted or updated, than before. Otherwise say how many were. Test with a helper.

**S32-60. blocks. README, R-0593.** Some broken triggers are sealed with nothing said, under a notice that now says "**A broken trigger still stops the run**". Hides a fault; the behaviour is older than this round, the sentence is new.

- *Evidence,* each sealed with `left_out` empty:

| The trigger | What happens in production |
|---|---|
| `BEFORE INSERT OR UPDATE`, ends with `RETURN NULL` in place of `RETURN NEW` | every write is dropped, with no error |
| `AFTER UPDATE OF price`, writes `NULL` to a required column | every change of a price fails |
| the same with `WHEN (OLD.* IS DISTINCT FROM NEW.*)`, or an `IF` of it in the body | every real update fails |
| on a new table whose own `CHECK (b > a)` refuses every made-up row | every insert fails |

- *Why:* a row that an insert or update didn't write counts as written. The update sets one column to itself, so a trigger that waits for a change never runs, and the refusal's own advice is to add that `WHEN`. Rows a constraint refuses by themselves aren't named after the up, even when they're all of a new table's.
- *Fix:* count what each write wrote, and treat none as a row that didn't go in. For a trigger that none of the proof's writes ran, and for a table with a trigger and no row in, print a `NOT PROVEN:` line that names it. Or, at the least, have the README say that these aren't found. `DELETE` and `TRUNCATE` triggers, which the proof never fires, belong in the same sentence.

**S32-61. blocks. `writes.rs` `way`; README.** The advice for an append-only table fails on the usual trigger. Misleads.

- *Evidence:* for `BEFORE UPDATE OR DELETE ... FOR EACH ROW` and for `FOR EACH STATEMENT`, the run says to add `WHEN (OLD.* IS DISTINCT FROM NEW.*)`. Postgres refuses both: `DELETE trigger's WHEN condition cannot reference NEW values`, and `statement trigger's WHEN condition cannot reference column values`. It works for a row trigger on `UPDATE` alone, which is the one tested.
- *Fix:* say to make the update part a row trigger of its own with that `WHEN`, and keep the rest as it is. Test it from both. With S32-57 (a) this refusal goes, and so does the advice.

### Nits

**S32-62. nit. `writes.rs`.** With a trigger that raises for one row on every table, the time grows with the square of the tables: 20 tables 6.6 s, 60 tables 52 s, for a comment. Nothing is printed meanwhile, as S32-48 asked of the other search.

**S32-63. nit. `writes.rs`.** Two parts of the rule can be taken out with every trigger test still passing: trying a table's rows before the other tables' rows (`outcome`), and refusing a write that worked before, that fails for some rows, and that nothing explains (the end of `judge`), which R-0593 names.

## Checked and right

- **S32-50 to S32-52 and S32-54:** fixed. Check 5's cases, by hand and through the models, are now written, with the refused rows named. **S32-53:** both of its cases are refused. **S32-55, S32-56:** done.
- **Check 4's trigger faults** are still refused, but for a trigger that copies one `NULL` price into a required column, which is named, as check 5 asked.
- **Deferred checks:** circular foreign keys, in the chain or new; an order that needs a line, on inserts, on updates, and with both tables new; two keys with a trigger over both; a deferred `UNIQUE`; a ledger whose entries must balance. None is refused, but for S32-58.
- **The advice** to mend the function, and the role's (S32-54), work when followed.
- **S32-43, S32-44:** not touched, and S32-44's cases still hold.
- **Changed text:** R-0593 and `manifest.json` agree, and say what the code does but for S32-58 and S32-59. The README does but for S32-59 to S32-61.
- **PR body:** accurate, but for choice 61's reason (S32-57).

## Ready to merge?

No. S32-57 to S32-61 block. None makes morm lose a row, but S32-60 lets a trigger through that drops every write, and says nothing. S32-58 and S32-59 are new in this round, small, and need no one's choice, and so is S32-61. S32-60 can be met by the README alone. S32-57 is the owner's, with choice 61: what the coordinator tells the owner should say that the refusal also stops right triggers whose condition no made-up row meets.
