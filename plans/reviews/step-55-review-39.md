# Step 55 independent review, thirty-ninth round

PR #3 (`step-55-enum-proofs`), head `ecc3553`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 96cffad origin/step-55-enum-proofs`, two commits: FP1 and FP2 (`3496702`) and `proofs.md`'s record of the fix with its new table of the spares (`ecc3553`). Only plan text changed: steps 14, 20 and 50, `proofs.md` and `manifest.json`. I also checked that nothing since `9066409` regressed, by deriving the spares again from R-1270's `open` and `changed` and reading every statement of them against that, and by probing the tail after a long transaction ends on real Postgres, on a primary and a hot standby.

## What I read

- **On the PR branch:**
  - `rules.md`, `contracts.md` (unchanged in this range) and `proofs.md`'s new section "The thirty-eighth review's fix, FP1 and FP2", with the notes it adds to earlier records, and its new section "The xid horizon's spares: every statement in one table".
  - **The changed IDs in full:** R-0981 (step 14), R-1271 and T-0319 (step 20), R-1288 (step 50).
  - **The procedure:** R-1270's state table row for `C`, `open`, `old`, `changed`, `at_end`, `on_error` and "A pool that reaches several servers".
  - **Every other statement of the spares in the steps,** found by searching steps 14, 20, 41, 50 and 59 for the spares, the horizon, 2^32 and the prepared case: T-0311 (step 14); R-0984 and R-1271's "What the second row costs" (step 20); R-1116 (step 41); R-1249, R-1250, R-1268, R-1292 and R-1294 (step 50); R-1040 (step 59). No other step file names them.
  - **Every statement of the spares in `proofs.md`,** from the `<n>`-returns round's "When wraparound can do it" to this round's record, sentence by sentence.
  - `coverage.md`'s rows for the four changed IDs.
- **On `origin/main`:** `reviews/step-55-review-38.md`, and INDEX's Decisions from "The thirty-second review's FJ2 (2026-12-02)" to "The thirty-eighth review's fix (2026-12-03)".
- **The PR body** at the head, in full: this round's section, the changed-IDs paragraph, choices 358 to 365, the earlier rounds' sections still in it, every choice that names a spare, "Open questions", "Answered" and "End-to-end result".

I didn't read or run `plans/models/` or `plans/wip/`.

## What I checked and ran

- **CI on the head.** `ecc3553` is green on push (run 47030576568) and on `pull_request` (run 47030584485), 18 of 18 jobs each; the PR's 36 check runs all pass. The round's text head `3496702` is green too (push 47027638548, `pull_request` 47027646349).
- **The coverage checker,** on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `96cffad` to the head, R-0981, R-1271 and R-1288 changed in `text` and `block`, and T-0319 in `text`. No ID is new or gone (1,294 and 329 either side), and `master_sha256` and `frame` didn't change. That matches INDEX's entry "The thirty-eighth review's fix (2026-12-03)" ("changed R-0981 (step 14); R-1271, T-0319 (step 20); R-1288 (step 50)") and the PR body's changed-IDs paragraph. `contracts.md` and `coverage.md` didn't change; the four rows hold only their openings, which didn't change (choice 365).
  - **Whole PR,** `origin/main`'s manifest against the head's: 54 new requirements and 29 new test obligations, none gone, as the last rounds found.
- **FP1, read literally: fixed as recommended.**
  - **R-0981's churn sentence** adds "and then once more for each connection opened meanwhile and still open there, at its next such failure, stale statement or transaction end that reads, at most `max + 1` per server, which in the crossing, where no transaction with an xid at or after that last xid ends there before that transaction does, as on a quiet server, is all of it".
  - **R-1271's "Churn"** reads "bounded by those failures and stale statements while it runs, plus one for each such connection still open when it ends, at most `max + 1` per server, not by `max + 1` alone", the review's words, then the same remark on the crossing.
  - **R-1288** adds "and once more for each such connection still open when it ends" to the comment's last write, and to the crossing "while on a quiet server, where no such transaction ends before that one does, the whole cost comes after that transaction ends, as below".
- **FP2, read literally: fixed as recommended.** R-1288's crossing now reads "for as long as a transaction that took its transaction id at or before that point is still running, or is prepared and not yet committed or rolled back, there, and on a standby until the standby replays its end, every connection opened there counts as changed at its first such read once …", the review's words.
- **Choices 358 to 361 are right.**
  - **358.** By FO2 a crossing connection counts once an xid at or after the alias has ended, the alias's own holder included. So "no transaction with an xid at or after that last xid ends there before that transaction does" is the exact quiet case. The review's "nothing after that last xid has ended" left out the holder of the alias itself. Adding the remark to R-1271 keeps the three statements of the cost alike.
  - **359.** After the bound by failures, the new clause carries its own bound, so "not by `max + 1`" stays attached to the part it bounds.
  - **360.** R-1270 says "runs or stays prepared". T-0319's world says its long transactions stand for prepared ones. So I4's "ran or stayed prepared" changes what it says, not what it counts.
  - **361.** R-1271 now bounds the tail, and step 20's simulation asserts R-1271's bounds, so I4 has to state that bound. I4's "of which those after every such transaction there had ended are each of a connection open there at the last such end, at most `max + 1` per server and end" holds (see below).
- **The table's source, derived again from the procedure.** Write `h0` and `N0` for the open's lowest running xid and next xid, `W` for the comment's last write, and `A` for the last xid since with the row's 32 bits. Then `C = h0 + ((xmin − h0) mod 2^32)`, fixed at the open. A later read counts the connection changed with no write when `nx > C`. Since `nx` is the latest completed xid plus one, that means some xid at or after `C` has ended there.
  - **`C` below `N0`.** Then `C` is an xid already handed out, at or above `h0`, so a transaction at or before `C` runs. Either `C = W` with a transaction that took its xid before `W` running (spare (ii), the write's case), or `C = A` with one at or before `A` running (the crossing). If no row was found, `C = h0` (spare (iii)).
  - **`C` at or above `N0`.** Then either the crossing still holds, with `A` held and no xid at or after it ended yet, as in the review's P1 (`C = A = N0`), or it's spare (i). So spare (i) is "none of the three below" with `C` at or above `N0`, as the source says.
  - **Starts:** (i) at `nx > C`; (ii) the write's case at the first read, since `W < N0`; the crossing once an xid at or after `A` has ended; (iii) once an xid at or above `h0` has ended.
  - **Stops and tail:** `changed` keeps no record of the transaction's end, so a connection opened while one held keeps counting at its next read, once, and is replaced or closed then. A connection opened after every such transaction has ended reads an `h0` above `W` or `A`, so its `C` is about 2^32 on.
    - So spare (ii)'s tail is the connections open there at that end, at most `max + 1` per server and end. In the quiet crossing it's the whole cost.
    - Spare (i) has no tail: its replacement reads a new `C`, the alias only if the crossing holds at that open, which is the crossing's row.
    - Spare (iii) has no tail as a spare: once a write makes a row, the connections open then count by that write.
  - **Conclusion:** the source table's four rows match R-1270's `open` and `changed`, R-0981's and R-1271's statements, condition, start, stop and tail, bound and who, column by column.
- **The table's rows for the steps,** each against the text it quotes: R-0981 (its read, its three spares, "unless a spare applies" twice, its churn sentence), R-1270 (state table and `open`, `changed`'s comment, "A pool that reaches several servers" twice), T-0311, R-0984, R-1271 ("What the second row costs", "Churn"), T-0319 (the world, I4, "a long transaction"), R-1116, R-1249, R-1250, R-1268, R-1294, R-1040 and R-1288 (its pointer, spare (i), the crossing, the comment's last write, spare (iii), "When it's right" and "How to proceed"). Every quotation is the text's, and no statement of the spares in steps 14, 20, 41, 50 or 59 is missing. R-1292 names no spare and points only to the notice beside `read_only`, so leaving it out is right. One row names spare (iii) where its test doesn't drive one (FQ2).
- **The table's rows for `proofs.md` and the PR body:** each row's quotation is the text's, but about thirty statements of the spares in those two documents have no row, and two records the fix's own rule should have noted aren't (FQ1). Four rows put the bound under "Stops" or "–" where their text speaks (FQ2).
- **Requirement by requirement, the four changed IDs.**
  - R-0981 is a `code` row for step 14, R-1271 a `code` row and T-0319 a `suite` row for step 20, and R-1288 a `doc` row for step 50. None has a tagged test yet; step 14's T-0311 and step 20's T-0319 are the tests that will prove them.
  - T-0319's long-transaction sequence already drives the tail ("each connection opened while that transaction runs is replaced at its first failure, and from the first one opened after it ended on, none is"), and I4 now bounds it.
  - Read against R-1270's procedure, R-0984, R-1249, R-1250, R-1268, R-1292 and R-1294, the four contradict nothing. R-1288's "can bring back, for its length, the churn this read otherwise removes" follows the tail's sentence, and the tail is one per connection, not the churn, so it stands.
- **Loud notices and "use this when" lines.** R-1288 stays loud, with "When it's right", "What you give up" and "How to proceed", and now says when the crossing's cost comes on a quiet server. No opt-in call or setting is new in this range, so no "use this when" line is owed.
- **The PR body:** its section for this round matches the text, the manifest and `proofs.md`. So do the changed-IDs paragraph, choices 358 to 365, "Open questions" ("None this round") and "End-to-end result" (checker totals and the four runs on `3496702` and `ecc3553`, "18 of 18 jobs each"). The notes it lists (choice 364) are all there. Choice 363's "every statement" is FQ1.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway clusters under the worktree's `.claude/scratch/`, a primary and a streaming hot standby (`pg_basebackup -R`), TCP only (`unix_socket_directories = ''`), `TMPDIR` set to the scratch, `lc_messages = C`, autovacuum off, `max_prepared_transactions = 5`. Every read is R-0981's one statement, printed `description|xmin|snapshot xmin|snapshot xmax`. Each later read is judged as R-1270's `changed` says, with `C` from the read at open. Before each read on the standby the script waited until the standby had replayed the primary's WAL insert position, which also covers the end of a transaction that wrote nothing. Results are 17.11's, with 18.6's in brackets; both versions behaved the same.

- **T1, the tail after a long transaction ends.** T takes xid 740 [754] with an insert and stays open. The comment is set at xid 741 [755]. Four sessions open, two on the primary and two on the standby. Each reads `…|741|740|742` [`…|755|754|756`], so `C` 741 is below `N0` 742.
  - One on each server reads after a burnt xid while T runs: **changed** on both.
  - T commits, and both servers' snapshots read `743:743` [`757:757`].
  - The connection that read during T reads again: **changed** on both, since `C` is fixed at the open.
  - The other connection on each server, opened during T, makes its first read only now: **changed** on both. That's the tail.
  - Sessions opened after the end on each server read `C` 4294968037 [4294968051], the write plus 2^32. After two more xids they read **unchanged** on both.
- **T2, the same with T prepared.** T takes xid 745 [759] with an insert, runs `PREPARE TRANSACTION 'p1'` and its session ends, leaving one row in `pg_prepared_xacts`. The comment is set at 746 [760].
  - Sessions opened then read `C` 746, below `N0` 747 [760 below 761]. On both servers, the read during the prepared transaction is **changed**.
  - After `COMMIT PREPARED 'p1'`, both connections opened during it read **changed**, the one that hadn't read before included.
  - Sessions opened after it read `C` 2^32 + 746 [2^32 + 760], and **unchanged** after two xids.
- **T3, the crossing on a quiet server, on the primary and the standby.** The comment is written at xid 740 [754]. Every database is frozen, and `pg_resetwal -e 1 -x 720` [`-x 734`] moves the counter round. The standby is built after the wrap. Xids are burnt until the next is the alias `A` = 4294968036 [4294968050].
  - L takes exactly `A` with an insert and stays open, the only transaction. Both servers' snapshots read `A:A`.
  - Sessions opened on the primary and the standby read `…|740|4294968036|4294968036` [`…|754|4294968050|4294968050`], so `C = A = N0`. Their read while L runs is **unchanged** on both.
  - L commits, and the snapshots read `A+1:A+1`. Both connections' next read is **changed**. The whole cost comes after L ends, on the standby too.
  - Sessions opened after it read `C` = 8589935332 [8589935346], the alias plus 2^32, and **unchanged** after one more xid.

So the text's tail, its stop and the quiet crossing hold on a primary and a hot standby, for a running and a prepared transaction.

**Not run:**

- PgBouncer: nothing in this range reads `<n>` behind it.
- Postgres 15 and 16.
- A standby read in the moment between the primary's end and the standby's replay of it, which T1 to T3 waited out.
- A coded model of my own. The findings rest on the texts quoted, R-1270's arithmetic and the probes above.

## Findings

### FQ1. Minor. `proofs.md`'s table of the spares, and the PR body: about thirty statements of the spares in `proofs.md` and the PR body have no row, and two of them state spare (ii)'s bound without the tail and got no FP1 note

- **Where:**
  - `proofs.md`, "The xid horizon's spares: every statement in one table". It says it sets out "every statement of spares (i), (ii), (iii) and the crossing in steps 14, 20 and 50, in this file and in the PR body". The FP record says the same, and so do choice 363 and the PR body's section for this round.
  - The records named below.
- **What's wrong:**
  - **Two records state the spares' bound as by failures alone, with no FP1 note and no row.** Under choice 364, every record that ends spare (ii)'s cost with its transaction gets a note naming FP1. Both of these do so, and neither was noted:
    - `proofs.md`, the FN round's sweep, "R-1294, the kept-type bound (fixed)": "R-0981's churn sentence and R-1271's "Churn" add one per connection open on a server at each committed write of its comment, and the spares, bounded by failures, not by `max + 1`".
    - The PR body, the FN section's sweep, "R-1294's kept-type bound (fixed, choice 347)": "R-0981 and R-1271 add one per connection open on a server at each committed write of its comment, and the spares, bounded by those failures, not by `max + 1`".
  - **One more record is a twin of a noted one but has no note of its own.** The PR body's FL2 sweep ends "So R-0981 and R-1271 were the only bounds short of a term". In `proofs.md` the same sentence in FL2's "The bounds" got its own FP1 note ("found one more term short in both, spare (ii)'s tail"). In the body only the FL2 bullet above the sweep got one.
  - **Statements of the spares with no row,** each right as written, as far as I read them:
    - **The question round:** "Spare (ii) can't be told apart from SQL without a race".
    - **The xid horizon round:** "Checks" (spare (i) checked at most `max + 1` per server and `C`, and spare (ii) counted "while an older transaction ran and after it ended"). "The scripts": "(h) long transaction" passes with "256 after it ended …, the connection opened just before its end, one per sequence", which is the tail itself.
    - **The thirty-third round:** FK2's Postgres probe of a prepared transaction ("changed at their later read with nothing written: spare (ii)"; after `COMMIT PREPARED`, "unchanged"), and the round's checks and churn counts for spare (iii).
    - **The thirty-fourth round:** FL1's record of spare (iii)'s start in R-1288, R-0981, R-1270 and R-1271 (choice 338); FL3's "From the first one opened after it ended on, none is" needs the end replayed; and the model's classing of row B2's discards into the three spares, with its counts.
    - **The thirty-fifth and thirty-sixth rounds:** FM1's record and FN2's record of R-1288's spare (i) and its points.
    - **The thirty-seventh round:**
      - FO1's quotations of R-0981, R-1271, R-1270 and I4. Only its quotation of R-1288 has a row.
      - FO2's records of R-0981's spares sentence and of the crossing's start in R-0981, R-1270 and R-1271.
      - Four lines of its sweep have no row: R-1270's `changed` comment (fixed), spare (i) and spare (iii) "right as written", and "Definitions and pointers". The sweep's line on the comment's last write has one.
    - **In the PR body:**
      - The FO section's FO1 and FO2 bullets and its model paragraph, and the FN2 bullet.
      - The FM1 bullet and its sweep.
      - The FL1 bullet, the FL2 sweep (above), the FL1 probe and the FL model paragraph.
      - Choices 320, 323, 331, 335, 338, 339, 342, 352 to 355, 361 and 362.
      - The answered FK1 question ("closing the case at a spare replacement or close while a database has no comment").
  - **Severity.** The step text is right, and none of the missing statements is wrong except the two un-noted records above, which are records of earlier rounds. But the table exists so a review can check every statement in one place, after four rounds of slips, and it says it's complete when it isn't. The two un-noted records are what a complete table would have caught.
- **Evidence:** the table, set against a sentence-by-sentence search of `proofs.md` and the PR body for "spare", "crossing", "alias", "bounded by", "while it runs", "for as long as", "after it ended" and 2^32. The quotations above are from the head `ecc3553` and the live PR body.
- **Fix:** no owner choice is needed.
  - **Notes:** give the two FN-sweep records and the PR body's FL2 sweep a note naming FP1, as choice 364 does for their siblings.
  - **Rows:** add a row for each statement listed above, with its result: "Right" or "Record; FP1 note".
  - **Or narrow the claim:** if the table is meant to hold only statements of a rule, not probe results, model counts or choices, say so in its preamble, the FP record, choice 363 and the PR body, and still add the rule-stating records above that it leaves out: FL1's record, FM1's and FN2's records, FO1's and FO2's quotations, the FO sweep's lines and the FN sweep's two R-1294 records.

### FQ2. Minor. `proofs.md`'s table of the spares: four rows put a bound under "Stops" and "–" in columns their text speaks to, and T-0311's row names spare (iii) where T-0311 drives a write

- **Where:** `proofs.md`, "The xid horizon's spares: every statement in one table", the second table. Its preamble: "'–' where it doesn't speak to that column".
- **What's wrong:**
  - **"This file, the `<n>`-returns round, "Its spares"".** "Stops" holds "bounded by those failures while it runs", which is spare (ii)'s bound, and "Bound" is "–". The text also bounds spare (i), "at most once per 2^32 − 3 xids".
  - **"This file, the xid horizon round, "Its spares" (choice 318)".**
    - "Stops" holds "bounded by those failures, not by `max + 1`", which is a bound.
    - "Applies to" is "–", though the text says "still runs on its server, and on a standby until the standby replays that transaction's end".
  - **"This file, the same round, "The bounds": spare (ii)".**
    - "Stops" holds "by the reads on such connections while the transaction runs", the bound, and "Bound" is "–".
    - The text's stop, "once it has ended, and a standby has replayed its end, a connection opened then isn't one", isn't quoted.
    - "Applies to" is "–", though the text names the standby.
  - **"This file, the same round, "The churn"".** "Bound" is "–", though the text gives spare (i) "at most 4 per server and crossing".
  - **"T-0311 (step 14)".** It lists spare (iii) under "Spares" and "no comment row" under "Condition". T-0311's no-row case, a migration and then `DROP SCHEMA _morm` or `COMMENT ON SCHEMA _morm IS NULL`, is FK1's change by a write: the connection is old because its server's comment was written since it opened, not a spare. T-0311 drives no spare (iii).
- **Severity.** No conclusion changes: each row's "Result" stays as it is. But a row that says a text doesn't speak to a column, when it does, is the kind of mismatch the table is there to rule out.
- **Evidence:** the rows and the texts quoted above, at `ecc3553`: the `<n>`-returns round's "Its spares", the xid horizon round's "Its spares", "The bounds" and "The churn", and T-0311's standby case.
- **Fix:** no owner choice is needed.
  - Move each bound to "Bound", quote spare (ii)'s stop in "Stops", and put "Its server; standby until it replays the end" in "Applies to" for the two rows that name the standby.
  - Give "The churn" spare (i)'s "at most 4 per server and crossing" under "Bound".
  - In T-0311's row, drop spare (iii), or say its no-row case is a change by a write, not a spare.

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | FQ1, FQ2 |

No finding needs an owner choice.

- **FP1 and FP2 are fixed as the thirty-eighth review recommended, read literally,** in R-0981, R-1271 and R-1288. Choices 358 to 361 are right, and T-0319's I4 now states the tail's bound, `max + 1` per server and end.
- **The step text is right.** Derived again from R-1270's `open` and `changed`, the source table matches the procedure, and every statement of the spares in steps 14, 20, 41, 50 and 59 has its row and agrees with it. The probes T1 to T3 on 17.11 and 18.6 show the tail, its stop and the quiet crossing on a primary and a hot standby, for a running and a prepared transaction.
- **What's left is in the table and the records,** with nothing in a step file:
  - **FQ1.** The table leaves out about thirty statements in `proofs.md` and the PR body. Two FN-sweep records state the spares' bound without the tail and weren't noted under choice 364, and the PR body's FL2 sweep has no note of its own.
  - **FQ2.** Four rows mislabel their columns, and T-0311's row names a spare its test doesn't drive.
- **The checks agree:**
  - The four changed IDs match INDEX's entry and the PR body.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `ecc3553` and `3496702`, 18 of 18 jobs on push and on `pull_request`.
  - The PR body matches the text, choices 358 to 365 included, apart from choice 363's "every statement".

**PR #3 isn't ready for the owner yet,** but only by a bookkeeping pass over `proofs.md`'s table and records and the PR body: rows added or the table's claim narrowed, three notes, and five rows corrected. No requirement text, manifest entry or model changes, so after the pass only a check of the table, the notes and CI remains.
