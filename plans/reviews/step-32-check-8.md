# Step 32, focused check 8 (the nits after check 7): branch `step-32-nits`

- **Branch:** `step-32-nits`, head `b4d852a2`, from PR #41's head `7d14e804`. Scope: `git diff 7d14e804 b4d852a2`. No PR yet.
- **Read:** the diff: code, tests, the README notice, R-0593 and `manifest.json`. `plans/models/` not read.
- **Checker:** independent, and checks 5's to 7's; I didn't write any of it.

**Ready to merge after #41: not yet.** One finding blocks, S32-67, and it's a few lines. PR #41 itself isn't touched by it and stays ready.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 502 Decisions, 0 gaps |
| CI on `b4d852a2` | green, 26 of 26 jobs, one run, on push (53290395228); there's no PR for a second |
| Merge with `origin/main` (`72d92b84`) | no conflict; the plan tools give 0 problems; every `morm-migrate --all-features` test passes on 18.6 |
| Merge with #49 (`aba0bc95`) and #50 (`1abb0dc6`), each on top of that | no conflict; the plan tools give 0 problems |
| Servers | Postgres 15.20, 16.16, 17.11, 18.6; the probes' results are the same on all four |

**Would the tests catch each defect?** Yes, each of S32-64 to S32-66. I broke the new code 12 ways on 18.6, one at a time, and a test failed for 10; the other two are S32-71.

Probes: check 7's 26 cases on the owner's answers, and 26 new ones, in throwaway tests, never committed.

## Findings

### Blocking

**S32-67. blocks. `rows.rs` `Triggers::functions`, `Known::turns_off`.** When one trigger function guards several tables, the new line tells the user to turn the guard off on all of them. Misleads.

- *Evidence:* `log`, `pay` and `audit` each have a trigger that runs the same append-only function `ro()`, an ordinary way to write one. The up fills a new column of `log` alone. The line says "turn it off for that statement (ALTER TABLE public.audit DISABLE TRIGGER ro; ALTER TABLE public.log DISABLE TRIGGER ro; ALTER TABLE public.pay DISABLE TRIGGER ro, then ENABLE it again)". Turning it off on `public.log` alone is enough, and is proven and sealed.
- *Why:* the triggers are looked up by their function's name, not by the table whose rows were refused.
- *Effect:* a user who follows it takes the guard off tables the migration doesn't touch. In one `tx` step that costs locks on each of them, and nothing else can write meanwhile. In `no-tx` steps, or split over steps, those tables are open to every session, and stay so if the run stops between.
- *Fix:* name only the triggers on the table the line is about, or the table it's a partition of. When the function has none there, as when a key's `CASCADE` reaches another table, name the function and give no statement, or say which of them to choose from. Test it with a function that two tables share.

### Nits

**S32-68. nit. The same advice, two words of it.** It works and is safe for a usual trigger in one `tx` step: the proof refuses an up that forgets to turn it on again.

- *Where:* it doesn't say to keep all three statements in one `tx` step. Split over steps, with the `UPDATE` between, it's sealed, and until the last step every session can write past the guard. Say "in the same `tx` step" in the line and the README.
- *A trigger that's `ENABLE ALWAYS`:* `ENABLE` leaves it in the plain state. The proof refuses that, rightly, but says to drop or change the trigger in an earlier migration. The line knows the state, and can say `ENABLE ALWAYS`.

**S32-69. nit. `effect.rs` `turns_triggers_off_inside`.** Four harmless ups are now refused, each with a new `CHECK` on an old column that no made-up row meets, such as a code's format. Without the extra text, the same `CHECK` is sealed with a line.

| What the up also has | Comment |
|---|---|
| `COMMENT ON TABLE item IS 'Before a bulk load, disable trigger audit first'` | any string counts, not just a body, and the message then speaks of a `DO` block or function that isn't there |
| `CREATE FUNCTION bulk()` whose body turns triggers off, not called | |
| a `DO` block that turns another table's triggers off and writes only there | the rule as R-0593 and the README give it |
| nothing, but a function that turns triggers off has the name of the column, `code` | any word counts as a call; here the way on, the constraint alone in the next migration, is this migration, so it's refused again |

- *Effect:* small. It takes both a constraint that refuses every made-up row and one of these, and for the first three the way on in the message works.
- *Fix:* at the top level, read only the strings that are a `DO`'s or a `CREATE FUNCTION`'s or `PROCEDURE`'s body; and count a name only when `(` follows it. The third can stay as it's documented. A comment, `--` or `/* */`, doesn't mislead it, and an up with any row left isn't touched.

**S32-70. nit. README, R-0593.** The two limits that are left aren't named in either. A `DISABLE TRIGGER` joined from pieces (`'... DISABLE ' || 'TRIGGER USER'`) isn't seen, as tried, and a body written in C can't be. Both texts say without a limit that a body that turns triggers off counts. The run isn't silent: its line says to check what `up.sql` writes. One clause in each text is enough. `EXECUTE format('ALTER TABLE %I DISABLE TRIGGER USER', ...)` is seen.

**S32-71. nit. Two parts no test holds.** With the condition that every row was refused taken out, so that "that's every row the proof made up" is said of one row in 16, every test still passes; so does naming a partition's own copy of a trigger beside its parent's. One case each: a trigger that raises for some rows in the up, and a partitioned append-only table.

## Checked and right

- **S32-64:** the line for an up whose own statement a trigger refuses on every row now says that it's every row, that the migration most likely fails on any database where the table holds one, and what to do. The clause on a constraint is gone when only triggers refused. One row in 16 refused, or a `CHECK` beside the trigger, keeps the other line.
- **The advice, followed:** sealed, on a plain table, a partitioned one, where naming the parent alone is enough on 15 to 18. With two triggers on the table, the line names both.
- **S32-65:** the three gaps are refused with the right message, and so is the function that the up only calls, which I had left open, and triggers turned off in an earlier `no-tx` step. A right backfill inside such a `DO` block is sealed, and so is one beside a constraint that some row meets.
- **S32-66:** a test holds the count.
- **Check 7's cases** on the owner's answers come out as they did, but for the three of S32-65.

## Ready to merge after #41?

Not yet: S32-67 first. It's advice, not the proof, and the branch does nothing else wrong in an ordinary case. The nits are each a few lines in the same functions and texts, so one short round can take them all, and a look at those lines is enough after it.
