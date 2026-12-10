# Step 04, review 2 (a check)

Draft, in progress. PR #8, branch `step-04-model-core`, head `dc2ddc4`; scope `git diff d398a2b origin/step-04-model-core` (fix rounds 1 and 2).

## Checks so far

- `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain: 1301 requirements, 337 test obligations, 0 problems.
- `check_step_refs.py`: 0 gaps. `budget.py`: 0 over the cap.
- `decisions_by_step.py`: 0 gaps on the branch; 4 with origin/main's INDEX (all the record's `OrDefault::Default`, question 5).
- CI on `dc2ddc4`: 36/36 green.
