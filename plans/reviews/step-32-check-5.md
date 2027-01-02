# Step 32, focused check 5 (fix round 4): PR #41

- **PR:** #41, branch `step-32-proof-files`, head `e2c60c72`. Scope: `git diff 67b72981 origin/step-32-proof-files`.
- **Read:** `reviews/step-32-check-4.md`, INDEX Decisions "Owner answers (2027-01-01)" and "Step 32's focused check 4", `briefs/step-32-fix-4.md`, the PR body's fix round 4, the changed step text and `manifest.json`, the README notices, the code and its tests. `plans/models/` not read.
- **Checker:** independent; I didn't write any of it.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 502 Decisions, 0 gaps |
| CI on `e2c60c72` | green, every job, both runs (53191093294, 53191100258) |
| Merge | no conflict with `origin/main` (`c1efa6c7`), nor with PR #40, #47, #48 or #49, each alone. With main the plan tools give 0 problems (509 Decisions) |
| `cargo doc -D warnings`, `morm-migrate` and `morm-admin` | clean |
| Servers | Postgres 15.20, 16.16, 17.11, 18.6; every result below is the same on all four unless it says otherwise |

**Would the new tests catch each defect?** Yes. I undid or broke the round's fixes 15 ways on 18.6, one at a time: the second try with triggers off, the pass after the up and both things it says, the sequences, the rows left apart, `objects`, both halves of S32-44, and S32-45 to S32-48. A test failed for 14; the 15th is S32-56. None covers S32-50 to S32-54.

Probes: 53 cases in throwaway tests beside `tests/makemigrations.rs`, never committed, run on the head and, for comparison on 18.6, on `67b72981` and `5c199f64`.

## Findings

The five blocking ones are all in the new trigger check. None loses rows.

### Blocking

**S32-50. blocks. R-0593, S32-42. `rows.rs` `writes`, `proof.rs` `insert_after`.** The new pass over the rows written after the up refuses working triggers, and with them every later migration of a chain that has one. Behaves wrongly; new in this round.

- *Evidence:* the head refuses each of these. `67b72981` wrote them all, and `5c199f64` each one written by hand.

| Case | The head says |
|---|---|
| the chain's `AFTER INSERT` trigger on `item` raises an error when the price is `NULL`; the models add a nullable `note`, or a migration by hand sets a comment | `inserting a row into public.item after the up failed: ERROR: a price is needed` |
| the chain's trigger does `SELECT id INTO STRICT w FROM warehouse WHERE id = 1`; the same two migrations | `query returned no rows` |
| a new trigger that writes `(SELECT min(id) FROM warehouse)` into a `NOT NULL` column of `stock`, old or new | refused by that `NOT NULL`: "a write like it fails on every database the migration runs on" |

- *Why:* `insert_after` runs on a database with no rows and fills the tables once, in name order. So `item`'s trigger runs while `warehouse`, which sorts after it, is empty. And an `AFTER` trigger now meets rows that a duplicate key kept from it before, so its own error, which is right, is taken as the proof's failure. The pass runs whenever the database has a trigger, whatever the migration changes.
- *Way on:* none for the first two but changing a trigger that works.
- *Fix:* fill every other table first, as the main pass has it, before `item`'s rows are tried. Take a trigger's own error in this pass as the row's refusal, not the proof's failure, unless no row of the table goes in any more though some did before the up. Test all three, with a migration that has nothing to do with the trigger.

**S32-51. blocks. R-0593; `rows.rs` `trigger_breaks`, choice 56.** The way on the refusal names doesn't work. Misleads.

- *Evidence:* the refusal says "if it's there to refuse such a write, have it raise an error of its own", and choice 56 says the same. I did that, with `RAISE EXCEPTION`, for a trigger that copies a `NULL` price into a `NOT NULL` column, and, through the models, for one that makes a slug: both are refused again, now by the trigger's own error. Only `USING ERRCODE = 'check_violation'` passes, which nothing says.
- A `BEFORE INSERT` trigger that raises its own error for a made-up row is refused the same way, in the chain or new, and was on both older heads, so a chain with a validating trigger can take no further migration. The same fix covers it.
- *Fix:* as for S32-50, in `write_after` too: an error a trigger raises itself refuses the row, not the migration, while other rows of the table go in. Test the advice as the key's is tested.

**S32-52. blocks. R-0593, S32-36; choice 56.** A new constraint on a value the chain's trigger works out is refused for good, over made-up rows no one has. Behaves wrongly, and misleads. It takes back S32-36's answer for such tables.

- *Evidence:* `67b72981` left these rows out and wrote the migration.

| The chain's trigger | The migration | Row behind the refusal |
|---|---|---|
| `NEW.slug := lower(NEW.name)` | the models make `slug` unique | two made-up rows with one name |
| `NEW.slug := lower(regexp_replace(NEW.name, ...))` | `CHECK (slug <> '')` | an empty name |
| `NEW.margin := NEW.price - 1` | `CHECK (margin >= 0)` | price `0` |
| adds each price to a running balance | `CHECK (n >= 0)` on the balance | a negative price |

- *Why:* with the triggers off the row keeps its made-up `slug`, which the constraint takes, so the trigger is blamed, though it does what it should and the constraint refuses what it should.
- *What the user is told:* "a write like it fails on every database the migration runs on: change the trigger's function"; raise an error (S32-51); or put the trigger in the next migration, when the chain has it already. None helps.
- *Fix:* what check 4 recommended. Refuse when no row of the table the trigger is on passes the constraint; otherwise leave the row out and say, in a `NOT PROVEN:` line, that the constraint refuses what the trigger makes of some rows. Check 4's faults that hit every row stay refused. A trigger that copies a `NULL` price into a `NOT NULL` log becomes such a line, as it already is when the chain has the constraint. R-0593, the README and choice 56 change with it. If the coordinator takes choice 56 as settled, this is the owner's question: **(a, recommended)** the above; **(b)** keep the refusal, with a true message and a loud notice that such a constraint can't be added.

**S32-53. blocks. R-0593, README; `proof.rs` `written_in`.** A trigger that breaks a deferred constraint, or that is itself deferred, is still sealed, and nothing is said. Hides a fault: every write to the table fails at `COMMIT` in production. So it was on both older heads.

- *Evidence:* a new `log (who NOT NULL REFERENCES person DEFERRABLE INITIALLY DEFERRED)`, and an `AFTER INSERT` trigger on `item` that writes a person who isn't there: sealed, `left_out` empty. Without `DEFERRABLE` it's refused. The same with a `CONSTRAINT TRIGGER ... INITIALLY DEFERRED` that writes `NULL` into a `NOT NULL` column.
- *Why:* the rows are written in a transaction that's rolled back, so a deferred check never runs. R-0593 says "a broken trigger fails here and not in production", and the README that the run is refused.
- *Fix:* `SET CONSTRAINTS ALL IMMEDIATE` inside each row's savepoint, after its insert, and after each update. Test both.

**S32-54. blocks. R-0593; `rows.rs` `Triggers::silence`.** A role that may not turn a trigger off gets a bare error, and the migration can't be proven. Behaves wrongly; new in this round.

- *Evidence:* the scratch role is a `NOINHERIT` member of the role that owns the tables, which the migrations reach with `SET LOCAL ROLE`, and has `GRANT ALL` on them. With a trigger on the table that returns `NEW`, a migration by hand that adds a `CHECK`, or only a comment, stops with `must be owner of table item`. `67b72981` seals both; with no trigger the head does too.
- *Fix:* when turning them off is refused, don't fail the run: leave the row out and say in a `NOT PROVEN:` line that a trigger couldn't be told from the row, or turn them off as the table's owner. Test with such a role.

### Nits

**S32-55. nit. The PR body, question 10.** Its facts are short. It names `EXECUTE ON FUNCTIONS` and a hand-written migration. `ALTER DEFAULT PRIVILEGES REVOKE USAGE ON TYPES FROM PUBLIC` does the same to a migration that makes an enum, so it reaches further than functions. Correct it before the owner answers. Option (a) covers both.

**S32-56. nit. `rows.rs` `Ground::broken`.** No test covers a row that goes in only with a trigger's help and that the trigger then breaks: with every such row taken as refused itself, all the tests still pass.

## Questions 9 and 10

- **9:** true as written. The wrong-sign backfill and the `UPDATE` that matches nothing are both sealed, with 9 of 13 and every row left out, and a line that says to check the statement.
- **10:** true as far as it goes (S32-55). Added default rights, on tables and schemas, match.

## Checked and right

- **S32-42's trigger half:** check 4's trigger cases are each refused, naming the constraint and the trigger. So are a rule, a trigger on a partitioned table and one that writes through a view's `INSTEAD OF` trigger.
- **Triggers that work and are sealed:** an audit trigger with an identity key, `jsonb`, and a foreign key to the row; a counter with `ON CONFLICT`; a version number; ones that normalise the price and the name, in the chain or new, with new constraints on both columns; an `INSTEAD OF` trigger; an audit on a partitioned table; a statement trigger with a transition table; a deferred constraint trigger that does nothing; an `ENABLE ALWAYS` rule. Foreign keys' own triggers are never turned off.
- **S32-43:** a chain of six hand-written migrations, with renames of a table, an index, an enum and a function, drops, a view made again, and a grant on `public`, matches before and after each up, and before and after each down as R-0601 now says, on a fresh database, on one with `public` locked down, and on one with objects of its own. Nine hand-made changes to managed objects are each seen. A rebased chain matches in the new test.
- **S32-44:** a key to the same table, two keys to two dropped tables, and a required key column dropped with its table: each names the right cause, and the way on works.
- **S32-45 to S32-49:** fixed. The printed effects are true, and `--json`'s `effects` is the same list.
- **R-0595, R-0600, R-0601, R-0949:** say what the code does, and fit steps 33 and 34. **R-0593** does but for S32-50, S32-52 and S32-53. `manifest.json` matches the step files.
- **PR body:** accurate but for choice 56's way on (S32-51) and question 10 (S32-55).

## Ready to merge?

No. S32-50 to S32-54 block. S32-50 and S32-54 are new here and stop ordinary migrations on any chain with such a trigger; S32-52 stops some that the last head wrote; S32-51 gives advice that fails; S32-53 hides a fault. All are in `rows.rs` and `proof.rs`, and S32-43 and S32-44 need nothing more. I recommend one fix for all five, with the owner's answers to questions 9 and 10, and a check of those lines only. By the review cap, they go to the owner first.
