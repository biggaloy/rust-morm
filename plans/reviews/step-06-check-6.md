# Step 06, focused check 6 (fix 5)

PR #17, branch `step-06-bases-indexes`, head `07cde0d`. Scope: `git diff c172982 origin/step-06-bases-indexes`, fix 5's answer to S6-19 (`plans/reviews/step-06-check-5.md`, brief `plans/briefs/step-06-fix-5.md`). Independent checker; I didn't write the fix.

## Verdict

S6-19 is fixed as recommended. Nothing blocks. One nit, S6-20, for the backlog. PR #17 is ready to merge.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-20 | nit | R-0367 (fraction clause); `int_range_check`'s doc comment | "One with digits after the point" now reads as always refused on any `numeric`. Read literally, that covers `1.0`, which the code counts as the integer 1. On `numeric(20,0)` and on a `numeric` with no scale, that default compiles and inserts. |

## What fix 5 changed

Three files, 7 lines added and 6 removed:

- `plans/plan-approved/steps/04-model-core.md`: R-0367's fraction clause.
- `plans/plan-approved/tools/manifest.json`: R-0367's `text` and `block`.
- `crates/morm-macros/src/model_core.rs`: the doc comment on `int_range_check`, only `///` lines.

No code, test or other ID changed. The code is the same as at `c172982`, which check 5 found ready.

## S6-19: fixed

The new clause is word for word the one check 5 recommended, in all four places:

> one with digits after the point is left to Postgres, where an integer column rounds it; on a `numeric` column with a scale R-0775 refuses it at compile time, and on one with no scale the range CHECK refuses the row.

The four places are the step file, the `manifest.json` `text` (the same sentence without the `**R-0367**` prefix), the `manifest.json` `block`, and the doc comment on `int_range_check`. The PR body says the same in its fix 4 S6-18 bullet and its fix 5 S6-19 bullet.

The clause agrees with R-0775 and with the code:

- **An integer column.** `int_range_check` returns early when the literal has a fraction (`!n.fraction.is_empty()`), so Postgres's assignment cast rounds it. That is a settled choice, unchanged here.
- **A `numeric` with a scale.** R-0775 says "a literal its `numeric(p, s)` column would store rounded is a compile error". In the code, `Stores::Numeric(scale)` with `!fits_scale(n, scale)` refuses it at compile time (`model_core.rs` line 616), on any field. R-0201 allows an integer field only on a scale of 0 or below. Check 5's probe showed `1.5` on `numeric(20,0)` refused.
- **A `numeric` with no scale.** Nothing at compile time refuses a fraction, and the range CHECK's `"c" = trunc("c")` (`crates/morm/src/infer.rs` line 727) refuses the row. Check 4 confirmed this on Postgres 18.6 and 17.11.

The old wording ("if a fraction is left after the column's scale") is gone everywhere: neither the PR head nor the PR body has it.

## Findings

### S6-20 (nit): "digits after the point" covers `1.0`, which the code counts as an integer

- **IDs:** R-0367's fraction clause, its `manifest.json` text, and `int_range_check`'s doc comment.
- **What's wrong:** the clause's subject is "one with digits after the point", and it now says flatly that a `numeric` column refuses it. The code's `Number` parser goes by value: it drops trailing zeros from the fraction and moves the point by the exponent. So `1.0` and `1.5e1` count as integers (1 and 15). They go through `int_range_check`'s range check, `fits_scale` takes them on `numeric(20,0)`, and on a `numeric` with no scale `1.0 = trunc(1.0)` passes the CHECK. Read literally, the clause says `default = "1.0"` on `numeric(20,0)` is a compile error and on `numeric` is refused at insert, and neither is true. Fix 4's wording ("if a fraction is left after the column's scale") was accurate here. Check 5's suggested sentence, which fix 5 copied, dropped that condition.
- **Why only a nit:** the code is right, and R-0367 already reads literals by value: its "An integer one, written in decimal (`100000`, `-1`, `1e10`)" counts `1e10` as an integer. So "digits after the point" naturally means a value with a fraction. Nothing gets built differently.
- **Impact:** it wouldn't make the library behave wrongly or lose data, since the code only accepts what Postgres stores exactly. It wouldn't mislead a user either, since R-0367 isn't README text.
- **Suggested wording, for the backlog:** "one whose value has a fraction (`1.5`, not `1.0` or `1.5e1`) is left to Postgres, …", in the same four places.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 06 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py`, plain (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap |
| `decisions_by_step.py` (PR head) | 264 Decisions, 794 bindings, 0 gaps |
| CI on `07cde0d` | Green: push run 51297120173 and pull_request run 51297133532, 19/19 jobs each |
| Merge with `origin/main` (`0938b5f`) | Clean (`git merge-tree --write-tree` gives tree `47d8705` with no conflicts). GitHub showed `mergeable: UNKNOWN` while computing |
| Code behaviour or tests | Unchanged: the only change to `.rs` is in `///` lines, and no test file is in the diff |

## Is PR #17 ready to merge?

Yes. S6-19 is fixed as recommended, CI is green on `07cde0d` (both runs), the checkers show 0 problems, and the PR merges cleanly with `origin/main`. S6-20 is a nit and goes to `plans/backlog.md`.
