# Step 10, review 2 (a check): PR #9 at `89443c0`

Draft, in progress. Scope: `git diff ba6329b f15ee2c` (the fix round, without the merge of main).

- Checks on `89443c0`: `check_coverage.py --step 10 --code ...` and plain, 0 problems; `check_step_refs.py` 0 gaps; `budget.py` 0 over; `decisions_by_step.py` 23 gaps, all step 04's (26 with main's INDEX at `706392a`, all step 04's). CI green, push and pull-request runs.
