# Review backlog (the next version's queue)

Owner decision, 2026-12-04 (INDEX Decisions "The review cap (2026-12-04)"). A step gets at most three full reviews. Every nit, and anything still open after a step's last review, is queued here instead of holding the step. After the whole build (after step 50), the queue runs as a next-version hardening pass: each entry gets fixed and checked, then removed from this file.

An entry that would make the library behave wrongly, lose data or mislead a user is never queued without the owner's say; the owner decides whether it's fixed in the step or queued with a loud README notice, and that's recorded in the entry.

Each entry: where it came from (review file and finding), what's wrong, the recommended fix, its grade (`nit` or `blocks`, and the owner's decision if `blocks`), and the step or file it touches.

## Queue

(empty)
