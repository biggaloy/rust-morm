# Review backlog (the next version's queue)

Owner decision, 2026-12-04 (INDEX Decisions "The review cap (2026-12-04)"). A step gets at most three full reviews. Every nit, and anything still open after a step's last review, is queued here instead of holding the step. After the whole build (after step 50), the queue runs as a next-version hardening pass: each entry gets fixed and checked, then removed from this file.

An entry that would make the library behave wrongly, lose data or mislead a user is never queued without the owner's say; the owner decides whether it's fixed in the step or queued with a loud README notice, and that's recorded in the entry.

Each entry: where it came from (review file and finding), what's wrong, the recommended fix, its grade (`nit` or `blocks`, and the owner's decision if `blocks`), and the step or file it touches.

## Queue

### From PR #5's review 2 (`reviews/context-budget-review-2.md`, 2026-12-04), all nits

- **CC1** (`tools/check_step_refs.py`): finds only mentions written with a step number; steps 10, 29, 33, 42 and 59 name step 50's `sslmode` notices by topic. Fix: also match the notices' topics, or list them by hand. Nothing lost against `main`.
- **CC2** (PR #5's body): line numbers one or two out for steps 14 and 20; `rules.md` given as 2,196 tokens, now 2,200. Records only.
- **CC3** (`tools/decisions_by_step.md`): after merging `main`, missing the two newest Decisions. The coordinator regenerates it on `main` right after PR #5's merge.
- **CC4** (every step's reading line; the step-agent brief): "the sections under Reads" and "whole or one part" should say "the files and sections under Reads" and "whole or by part".
- **CC5** (step 50's `####` headings): say they're grouping headings for reads, not README headings.
- **CC6** (CI, the fix-round brief): the new tools (`check_proofs_split.py`, `check_moves.py`, `decisions_by_step.py`, `check_step_refs.py`, `budget.py`) aren't run in CI, and the fix-round brief names only `check_coverage.py`.
