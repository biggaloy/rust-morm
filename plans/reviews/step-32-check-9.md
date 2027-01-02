# Step 32, focused check 9 (check 8's findings): branch `step-32-nits`

- **Branch:** `step-32-nits`, head `2d94dfa9`. Scope: `git diff b4d852a2 2d94dfa9`. No PR yet.
- **Read:** the diff: code, tests, the README notice, R-0593 and `manifest.json`. `plans/models/` not read.
- **Checker:** independent, and checks 5's to 8's; I didn't write any of it.

**Ready to merge after #41: yes.** Nothing blocks. One nit, the case left open, with a small fix that I tried.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 502 Decisions, 0 gaps |
| CI on `2d94dfa9` | green, 26 of 26 jobs, one run, on push (53299223460); there's no PR for a second |
| Merge with `origin/main` | no conflict, at `de3a8ac1` and at `9405194f`. At `de3a8ac1` the plan tools give 0 problems and every `morm-migrate --all-features` test passes on 18.6 |
| Servers | Postgres 15.20, 16.16, 17.11, 18.6; the probes' results are the same on all four |

**Would the tests catch each defect?** Yes, each of S32-67 to S32-71. I broke the new code 14 ways on 18.6, one at a time, and a test failed every time.

Probes: checks 7's and 8's 52 cases on these lines, and 12 new ones, in throwaway tests, never committed.

## Findings

### Blocking

None.

### Nits

**S32-72. nit. `rows.rs` `Known::switches`.** The case left open is real: when a key's `CASCADE` reaches a second table that shares the guard function, and the first table has a trigger of its own on that function for another event, the line names the first table's trigger.

- *Evidence,* two shapes, the same on 15 to 18. `item` is guarded against `DELETE` and `line` against `UPDATE`, by one function, `line` follows `item`'s key with `ON UPDATE CASCADE`, and the up changes `item.id`. Or `item` is guarded against `UPDATE` and `line` against `DELETE`, with `ON DELETE CASCADE`, and the up deletes from `item`. Both lines say to turn off `ro` on `public.item`. It's `line`'s that raised.
- *Effect:* small, and it takes three things at once. Following it on the first shape changes nothing: the run prints the same line again, so the user isn't told that it's solved. The trigger it turns off needlessly is on a table the up writes itself, in the same `tx` step.
- *Would matching the event close it?* Not simply. The error doesn't say which event fired the trigger, so the up's statements would have to be read for it, and one inside a function the up calls shows none.
- *What does, tried:* the error's context holds the key's own statement, such as `SQL statement "UPDATE ONLY "public"."line" SET ..."`, always with the table's full, quoted name. When the context has `"UPDATE `, `"UPDATE ONLY `, `"DELETE FROM ` or `"DELETE FROM ONLY ` followed by the quoted name of a table that has a trigger on that function, take that table's triggers; otherwise do as now. It's about ten lines in `switches`. With it, both shapes and a partitioned `line` get the right `ALTER TABLE public.line ...` statements on 18.6, my other cases of this kind come out as before, and every `morm-migrate` test passes. Turning `line`'s trigger off is then sealed.

## Checked and right

- **S32-67:** with one function on three tables, the line names `public.log`'s trigger alone. For a partition it names the parent's trigger. Where the trigger is on another table and the first has none on that function, it says "which isn't on public.item itself" and gives no statement.
- **S32-68:** the line and the README say "in the same `tx` step", and give both statements, `ENABLE ALWAYS` where that's the state. Both are right when followed.
- **S32-69:** the comment's string, the function that's made and not called, and the function named as the column are sealed again, with a line. So is an up that only alters, grants or comments on such a function. A `DO` block that writes another table is still refused, as the README says. Still counted: a `DO` block, a function the up calls, makes and calls, or calls through an `EXECUTE`'s string, one a trigger the up makes runs, and a procedure.
- **The extra:** a `BEGIN ATOMIC` function's body is read for the calls it makes, and the test fails without it.
- **S32-70:** both texts name the two limits, and they're true: the joined string isn't seen, and the run's line says to check the statement.
- **S32-71:** both parts are held by tests.
- **Changed text:** R-0593, `manifest.json` and the README agree with each other and with the code, but for S32-72.

## Ready to merge after #41?

Yes. S32-72 can go in before the PR opens or stay for the next change to this file.
