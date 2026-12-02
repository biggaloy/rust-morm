# Step 55 independent review, thirty-fifth round

PR #3 (`step-55-enum-proofs`), head `5ccf08c`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 7743813 origin/step-55-enum-proofs`, three commits: the thirty-fourth review's FL1 to FL3 in steps 14, 20 and 50 (`70e432d`), `proofs.md`'s corrected bounds (`77882c8`) and its record of the fix (`5ccf08c`). Only plan text changed: steps 14, 20 and 50, `proofs.md` and `manifest.json`. I also checked that nothing since `9066409` regressed on the paths the fix touches.

## What I read

- **On the PR branch:**
  - `rules.md`; `contracts.md` (unchanged in this range); `proofs.md`'s new section "The thirty-fourth review's fix, FL1 to FL3" and the three records it corrects in place.
  - **Every changed ID in full:** R-0981 and R-1270 (step 14), with R-1270's state table, procedure (`on_error`, `session`, `read`, `open`, `old`, `changed`, `at_end`, `expect_confirm`), its paragraph on reads and "A pool that reaches several servers"; R-1271 and T-0319 (step 20), with T-0319's world, I4, I8 and all six fixed sequences; R-1288 (step 50).
  - **For coherence:** R-0718's rows A1 to D1, R-1245's signal table, R-1116, R-1249, R-1250, R-1268, R-1292, R-1294 and R-1040 where they name the spares or the notice beside `read_only`, and `coverage.md`'s rows for the five changed IDs.
- **On `origin/main`:** `reviews/step-55-review-34.md`; INDEX's Decisions from "The thirty-second review's FJ2 (2026-12-02)" to "The thirty-fourth review's fix (2026-12-03)"; `reviews/step-55-pr-history.md` before and after `8b40835`.
- **The PR body** at the head, and its edit history through GitHub's GraphQL `userContentEdits`: the version of 2026-12-02 18:10 UTC (235,617 bytes, the body at `7743813`), the one of 18:28 (169,881 bytes, after the move) and the current one (22:32).

## What I checked and ran

- **CI on the head.** `5ccf08c` is green on push (run 46985618878) and on `pull_request` (run 46985635262): 36 check runs, 18 per event, all successful. The round's text heads are green too: `70e432d` (push 46942179405, `pull_request` 46942115266) and `77882c8` (push 46980169693, `pull_request` 46980185719).
- **The coverage checker,** on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `7743813` to the head:
  - 4 requirements changed, each in `text` and `block`: R-0981, R-1270, R-1271 and R-1288. 1 test obligation changed, in `text`: T-0319.
  - No ID is new or gone (1,294 and 329 either side), and `master_sha256` and `frame` didn't change.
  - That's exactly INDEX's entry "The thirty-fourth review's fix (2026-12-03)" and the PR body's changed-IDs paragraph for this round. `contracts.md` and `coverage.md` didn't change; `coverage.md`'s rows for the five IDs hold only their openings, which didn't change.
  - **Whole PR,** `origin/main`'s manifest against the head's: 50 changed IDs, 83 new, none gone, and every one is named in INDEX's Decisions.
- **FL1, read literally: fixed.** R-1288 now reads "once any transaction with a transaction id, in any database on that server, at or above that horizon has ended there, the oldest transaction id still running at its open, or the next one if none was", the review's words, with "that horizon" pointing back to the paragraph's own "sets that horizon at the oldest transaction id still running at its open, or the next one if none is".
  - **Its sweep:** R-0981's statement now says "the lowest running xid being the next xid itself when no transaction with an xid is running"; R-1270's state-table row for `C` and R-1271's "Churn" for spare (iii) say the same (choice 338). Every other statement of spare (iii)'s start, in R-0981's spares, R-1270's `changed` comment and "A pool that reaches several servers", R-1271's fourth case and T-0319's I4, says "at or above its open's lowest running xid", which R-0981's statement now defines for the case with none running. No text states the start as the old R-1288 wording did.
  - **The definition is exact on Postgres** (probes P1 and P2 below): with nothing running, the snapshot's lowest running xid equals its next xid, on the primary and the standby; a transaction below the horizon that ends doesn't start the spare, and the one at it does, as does a transaction in another database.
- **FL2, read literally: fixed as recommended.**
  - R-0981's churn sentence: spare (ii)'s connections are "replaced at each session-class failure, or row B2's `XX000`, whose read is on such a connection", stored text costs a replacement "and a stale statement inside a transaction a discard at its `XX000`", and both spares are "bounded by those failures and stale statements, not by `max + 1`".
  - R-1271's "Churn": the same for both spares.
  - `proofs.md`: the spare (iii) cost sentence and its line under "The bounds, re-checked" corrected in place, the xid horizon round's record of spare (ii) given a note (choice 340).
  - R-1288 names the stale statement among spare (ii)'s costs and in spare (iii)'s "same churn" (choice 339). "Closes it" is right: R-0981's "Discard" closes the connection and `.retry(n)`'s next attempt opens a new one.
  - **The bound is right.** R-1245's table says a cached statement's `XX000` "needs DDL", and a discarded connection takes its caches with it, so row B2's discards on spare connections are bounded by stale statements, which a client can't cause. Probe P4 shows a cached statement whose type was dropped failing with `XX000` `cache lookup failed for type` inside a transaction on both versions.
  - **Row B2's pool-wide request.** On a connection a spare makes count as changed, row B2's confirming run requests *replace* in place of *clear* (`expect_confirm`). That's a gated pool-wide action, within R-0982's one per window plus one per migration learned, which R-1268's "more pool-wide repairs, one per window, each a cache clear or, straight to Postgres, a replacement of every connection" and R-0981's `4 × max` bound already count, so no stated bound is short. Not a finding.
  - **One text beside the fix keeps FL2's omission:** R-1288's statement of spare (i) (FM1).
- **FL3, read literally: fixed.** T-0319's second new fixed sequence says "an xid burnt at 0.07 s, its end replayed on both servers at once". At the replacement's open at 0.1 s the second server's next xid is then one past the burnt xid and its lowest running xid the migration's, and its later read has the same next xid, so `C = H0` catches the write where `C` at the open's next xid doesn't, as choice 332 says. Probe P3 shows exactly this on a standby on both versions.
  - **The two other sequences the fix gave replay times** (choice 341): "a lowering and back" now replays its first migration on both servers at once, which its read at 0.1 s finding the new `<n>` needs; "a long transaction" replays the xid, its end and the migration on both servers at once, which "from the first one opened after it ended on, none is" needs. Both claims now hold as written. The thirty-second review's trace and "a comment removed" already gave every replay time, and nothing is burnt in the latter.
- **Requirement by requirement, for the changed IDs.** Apart from FM1, I found no contradiction among R-0981, R-1270, R-1271, T-0319's I-clauses and fixed sequences, and R-1288:
  - "Three spares" in R-0981, R-1270 and R-1271 and "three more costs" in R-1288 agree, and each statement of spare (iii)'s start is the procedure's `nx > C` with `C = H0`.
  - The spares' bounds in R-0981, R-1271 and `proofs.md` now all name row B2. T-0319's I4 counts the spares "each at a read on it", which covers row B2's read; the model's change (choice 342) counts them, and the text needs no new check for it.
  - R-1270's paragraph on reads already listed "on a session-class failure outside a savepoint or row B2's `XX000`", so the procedure and the bounds now agree.
- **Loud notices and "use this when" lines.** R-1288 stays loud, with "When it's right", "How to proceed" and "What you give up"; the stale statement it now names is a cost of the spares it already states, and "How to proceed" (end long transactions, resolve prepared ones, run the first migration, don't remove the comment) covers it. No opt-in call or setting is new in this range, so no "use this when" line is owed.
- **The PR body:**
  - Its section for this round, its changed-IDs paragraph ("R-0981 and R-1270 (step 14), R-1271 and T-0319 (step 20) and R-1288 (step 50)"), "Open questions" ("None this round") and "End-to-end result" (checker totals, CI runs on `70e432d`, `77882c8` and `5ccf08c`, "18 of 18 jobs each") match the text, the manifest and CI.
  - **Choices 337 to 343** say what the text and `proofs.md` do. Choice 328 now names row B2's stale statements, as choice 340 says.
  - **The moved sections, word for word.** At `8b40835` the history file gained the three round sections (the thirty-third review's fix, the owner's option (b) on xid wraparound, the owner's option (b) on the `<n>`-returns case), 18,148 bytes, and the answered questions of the rounds before the twenty-third review, 50,328 bytes, under a new heading of the file's own. Each is a byte-exact substring of the body at 18:10 UTC (the body at `7743813`), and neither is in the current body. The file's head now says so. The current body keeps a pointer to each under "The earlier rounds" and one under "Answered", and all 20 links into the history file resolve to its headings.
  - The body is 178,405 bytes, under GitHub's 262,144.
- **The places the fix agent lists as left as they are** (`proofs.md`, "The sweep", "The bounds" and "The other fixed sequences"), spot-checked:
  - **Only `session`, `on_error` (row B2) and `at_end` run the old-connection test:** holds. Rows C and D are behind PgBouncer, rows A1 and B1 read `<n>` only for a request, which judges no connection, and C1 only to apply.
  - **Spare (i)'s bound and the bound per committed write count each connection once, whatever row discards it:** holds; R-0981's "Each connection is one at most once" covers row B2's discard.
  - **T-0319's I4 covers row B2:** holds.
  - **"R-1040, R-1249, R-1250, R-1268, R-1292 and R-1294 refer to 'the xid horizon's spares' or 'the transaction-id spares that notice states', with no bound of their own":** holds in substance, not as quoted (FM2).
  - **"R-0981's churn sentence and R-1271's 'Churn' were the only bounds short of a term":** holds; but R-1288's spare (i) sentence, which isn't a bound but says when the spare acts, has the same omission (FM1).
  - **The thirty-second review's trace and "a comment removed" give every replay time:** hold.
  - **`contracts.md` and `coverage.md` unchanged** (choice 343): hold.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway clusters under the worktree's `.claude/scratch/`, TCP only, no Unix sockets, `TMPDIR` set to the scratch, `lc_messages = C`, autovacuum off. Each version had a primary and a streaming hot standby (`pg_basebackup -R -X stream`), and each read on the standby waited for replay of `pg_current_wal_insert_lsn()`. Every read is R-0981's one statement, printed `description|xmin|snapshot xmin|snapshot xmax`, and each later read is judged as written (`C = H0` with no row) and with `C` at the open's next xid. Results are 17.11's, with 18.6's in brackets; primary and standby gave the same rows in every case.

| Probe | Open, primary and standby | Event | Later read, primary and standby | As written | `C` at the open's next xid |
|---|---|---|---|---|---|
| P1, nothing running at the open, database `a` | `\|\|740\|740` [`\|\|754\|754`] | `SELECT 1`, no xid | `\|\|740\|740` [`754`] | unchanged | unchanged |
| | | then one `txid_current()` in database `b` | `\|\|741\|741` [`755`] | changed | changed |
| P2, A takes 741 [755], B 742 [756], A commits, B runs | `\|\|742\|742` [`\|\|756\|756`] | nothing more (A, below the horizon, ended before the open) | `\|\|742\|742` [`756`] | unchanged | unchanged |
| | | B, at the horizon, commits | `\|\|743\|743` [`757`] | changed | changed |
| P3, standby only: M 744, R 745 take xids and stay open, 746 burnt and replayed [758, 759, 760] | `\|\|744\|747` [`\|\|758\|761`] | M creates `_morm` with its comment and commits, R drops `_morm` and commits, both replayed | `\|\|747\|747` [`\|\|761\|761`] | changed | **unchanged** |

- **P1** shows R-0981's new clause: with no transaction with an xid running, the lowest running xid is the next xid, and the spare starts when any transaction at or above it ends, in any database.
- **P2** shows R-1288's new condition and not its old one: a transaction ended after the oldest running one began, below the horizon, doesn't start the spare.
- **P3** is T-0319's second new fixed sequence as FL3 words it: the standby, which learnt M and R only by filling the gap below the burnt xid, counts them running at the open, so `H0` is M's xid and the later read's next xid equals the open's.
- **P4:** in database `a`, `CREATE TYPE st AS ENUM ('a', 'b')`; a session runs `PREPARE p(st) AS SELECT $1::text` and `EXECUTE p('a')` (`a`); another runs `DROP TYPE st`; the first runs `BEGIN; EXECUTE p('a')`: `ERROR: XX000: cache lookup failed for type 16389` on both versions, row B2's signal, as R-1288 now names it.

**Not run:**

- PgBouncer: nothing in this range reads `<n>` per connection behind it.
- Postgres 15 and 16.
- A coded model of my own. The fix changes wording only; my checks rest on the procedure's text and the probes above.

## Findings

### FM1. Minor. R-1288 (loud): spare (i)'s sentence still says a connection counts as changed only at a stale-session error or a read at a transaction's end, leaving out row B2's stale statement that FL2 added beside it

- **Where:** R-1288 (step 50), "Three more costs, loudly": "About once per 4.3 billion transaction ids on a server, each connection open there counts as changed at its next stale-session error or read at a transaction's end, and is replaced or closed, once".
- **What's wrong:**
  - **FL2's finding** was that row B2's `XX000` also reads `<n>` on its connection and runs `old`, so a connection a spare makes count as changed is discarded there too. The fix wrote that into R-0981's and R-1271's bounds for spares (ii) and (iii), and into R-1288's sentence for spare (ii): "each stale-session error your data causes on such a connection replaces it, each stale statement inside a transaction on one, a cached statement whose type was dropped, closes it, and each transaction end that reads closes it".
  - **Spare (i) acts on the same paths.** Once a server's next xid passes a connection's `C`, `changed` is true at any read on it, so a stale statement inside a transaction there, row B2, discards it, possibly before any stale-session error or transaction end. The sentence names only the other two, so in the same notice spare (i) lists two of the three points spare (ii) now lists.
  - **No bound is short:** spare (i) counts each connection once, whatever row discards it, as the fix's sweep says. Only the statement of when it acts is incomplete, in the text users read.
- **Evidence:** R-1270's `on_error` (`if !pooled and err is XX000 and old(conn): discard(conn)`), `read` (sets `call.n`, `call.xmin` and `call.next`), `old` and `changed` (`nx > conn.C`), against the sentence quoted; R-1288's spare (ii) sentence after FL2's fix. Probe P4 shows row B2's signal on 17.11 and 18.6.
- **Fix:** no owner choice is needed; this words the decided procedure. In R-1288, replace "at its next stale-session error or read at a transaction's end" with "at its next stale-session error, stale statement inside a transaction or read at a transaction's end". R-0981's, R-1270's and R-1271's statements of spare (i) name no paths, so they can stay.

### FM2. Minor. `proofs.md`: the FL2 sweep quotes R-1292 and R-1294 as referring to "the xid horizon's spares" or "the transaction-id spares that notice states", which they don't say

- **Where:** `proofs.md`, "The thirty-fourth review's fix", "The bounds": "R-1040, R-1249, R-1250, R-1268, R-1292 and R-1294 refer to 'the xid horizon's spares' or 'the transaction-id spares that notice states', with no bound of their own."
- **What's wrong:** R-1040 ("the xid horizon's spares"), R-1249, R-1250 and R-1268 ("the transaction-id spares that notice states") say so. R-1292 and R-1294 don't name the spares at all: each refers to the cases "the notice beside `read_only`" says, R-1292 for a stale function's error inside a savepoint until a transaction ends, R-1294 for a connection whose server morm finds unchanged since it opened. The conclusion holds, since neither states a bound the spares could exceed and the spares only make connections count as changed, but the record quotes them wrongly. The thirty-fourth review's text says the same of them, and the record took it over.
- **Evidence:** `steps/50-readme-release.md`, R-1294's paragraph ("in a pool that reaches several servers one whose server morm finds unchanged since it opened, as the rename alone leaves it, as the notice beside `read_only` says") and R-1292's two paragraphs ("as the notice beside `read_only` says", "in the cases the notice beside `read_only` says"); no "spare" in either.
- **Fix:** no owner choice is needed. In that sentence of `proofs.md`, say "R-1040, R-1249, R-1250 and R-1268 refer to 'the xid horizon's spares' or 'the transaction-id spares that notice states', and R-1292 and R-1294 to the notice beside `read_only`, each with no bound of its own".

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | FM1, FM2 |

Neither finding needs an owner choice.

- **FL1 to FL3 are fixed as the thirty-fourth review recommended, read literally.**
  - **FL1:** R-1288 gives spare (iii)'s start as the procedure's, and R-0981, R-1270 and R-1271 say what the lowest running xid is with none running. Probes P1 and P2 show both on 17.11 and 18.6, primary and standby.
  - **FL2:** the spares' bounds in R-0981, R-1271 and `proofs.md` name row B2's `XX000` and stale statements, and the bound is right: that `XX000` needs DDL (probe P4).
  - **FL3:** T-0319's second new fixed sequence gives the burnt xid's replay, so it drives the case choice 332 names (probe P3), and the two other sequences now give the replay times their claims need.
- **What's left is wording:** R-1288's spare (i) sentence keeps the omission FL2 fixed beside it (FM1), and a `proofs.md` record misquotes two notices (FM2).
- **The checks agree:**
  - The changed IDs, R-0981, R-1270, R-1271, T-0319 and R-1288, match INDEX's entry and the PR body exactly, with no change to `contracts.md` or `coverage.md`; across the whole PR every changed or new ID is named in INDEX's Decisions.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `5ccf08c`, 18 of 18 jobs on push and on `pull_request`.
  - The PR body matches the text, choices 337 to 343 included, and the sections it moved to the history file are there byte for byte with pointers left.

**PR #3 isn't ready for the owner yet,** but only by two one-sentence wording fixes, in R-1288 (step 50) and `proofs.md`, followed by a check of the edits, the checker and CI.
