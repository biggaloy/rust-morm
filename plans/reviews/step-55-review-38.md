# Step 55 independent review, thirty-eighth round

PR #3 (`step-55-enum-proofs`), head `96cffad`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 5046398 origin/step-55-enum-proofs`, two commits: FO1 and FO2 with the sweep's R-1270 `changed` comment (`8a72854`), and `proofs.md`'s record of the fix (`96cffad`). Only plan text changed: steps 14, 20 and 50, `proofs.md` and `manifest.json`. I also checked that nothing since `9066409` regressed, by re-reading every statement of the xid horizon's spares, (i) to (iii) and the crossing, against R-1270's `open` and `changed`, and by probing the crossing and the comment's last write on real Postgres.

## What I read

- **On the PR branch:**
  - `rules.md`, `contracts.md` (unchanged in this range) and `proofs.md`'s new section "The thirty-seventh review's fix, FO1 and FO2", with the notes it adds to the records of choice 318, of choice 330 (FK2), and of FN1 and its sweep.
  - **The changed IDs in full:** R-0981 and R-1270 (step 14), R-1271 and T-0319 (step 20), R-1288 (step 50).
  - **For the sweep:** R-1270's state table row for `C`, `open`, `old` and `changed`; T-0311's long-transaction and no-comment cases; R-1271's "The fourth is in a pool that reaches several servers" and "Memory"; the pointers in R-0984, R-1249, R-1250, R-1268, R-1294 (step 50) and R-1040 (step 59); `proofs.md`'s records of the xid horizon round (its spares, "The scripts" and "The churn"). `coverage.md`'s rows for the five changed IDs.
- **On `origin/main`:** `reviews/step-55-review-37.md`, and INDEX's Decisions from "The thirty-second review's FJ2 (2026-12-02)" to "The thirty-seventh review's fix (2026-12-03)".
- **The PR body** at the head: this round's section, the changed-IDs paragraph for it, choices 352 to 357, the notes on choices 318 and 330 and on the FN1 bullet and its sweep, "Open questions" and "End-to-end result".

I didn't read or run `plans/models/` or `plans/wip/`.

## What I checked and ran

- **CI on the head.** `96cffad` is green on push (run 47024053894) and on `pull_request` (run 47024060556), 18 of 18 jobs each; the PR's 36 check runs are all successful. The round's text head `8a72854` is green too (push 46996558683, `pull_request` 46996568828, 18 of 18 each).
- **The coverage checker,** on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `5046398` to the head, R-0981, R-1270, R-1271 and R-1288 changed in `text` and `block`, and T-0319 in `text`. No ID is new or gone (1,294 and 329 either side), and `master_sha256` and `frame` didn't change. That matches INDEX's entry "The thirty-seventh review's fix (2026-12-03)" ("changed R-0981, R-1270 (step 14); R-1271, T-0319 (step 20); R-1288 (step 50)") and the PR body's changed-IDs paragraph. `contracts.md` and `coverage.md` didn't change; the five rows hold only their openings, which didn't change (choice 357).
  - **Whole PR,** `origin/main`'s manifest against the head's: 50 changed IDs and 83 new (54 requirements, 29 test obligations), none gone, as the last two rounds found.
- **FO1, read literally: fixed as recommended.** R-0981's spares and churn sentences and R-1271's "Churn" say "or at or before the last xid since with that `xmin`'s 32 bits"; R-1270's "A pool that reaches several servers" and T-0319's I4 say "or no newer than the last xid since with its `xmin`'s 32 bits"; R-1288 says "took its transaction id at or before that point". Each is the review's wording. The clause beside it, "before the comment's last write" or "older than" it, is exact as it stands, because that write has committed, so no running transaction holds its xid.
- **FO2, read literally: fixed as recommended.**
  - R-0981's spares sentence now gives each case its own `C`: "for the comment's last write `C` is that write's xid, below the open's next xid, so its first read counts it changed, and for the crossing `C` is that last xid itself, so its first read counts it changed once a transaction with an xid at or after it has ended there, which on a busy server is at once".
  - R-0981's churn sentence, R-1270's "A pool that reaches several servers" and R-1271's "Churn" add "for the crossing once a transaction with an xid at or after that last xid has ended there, which on a busy server is at once", and R-1288 "once any transaction that took its transaction id at or after that point has ended there, which on a busy server is at once", the review's words.
  - The start is exact: the snapshot's next xid is the latest completed xid plus one, so it passes `C = A` exactly when some xid at or after `A` has ended, a subtransaction's abort included, on a standby once that end is replayed.
- **Choice 352 is right.** The review asked to say `C` is at or above the alias; the text says it's the alias itself. With a transaction that took its xid at or before the alias `A` running, and none from before the comment's last write `W`, the open's lowest running xid `h0` is above `W` and at or below `A`, and `A − 2^32` is at or below `W`, so `h0 + ((xmin − h0) mod 2^32)` is `A`. Probe P1 below shows `C = A` on both versions. For the comment's last write, `C` is `W`, as the text now says.
- **Choice 353 is right.** R-1270's `changed` comment now lists the crossing beside the write's case, in the comment's short form ("or C the last xid with conn.xmin's 32 bits, once an xid at or after it ended, while one no newer than it ran or stayed prepared").
- **Choice 354 is right.** T-0319's I4 classes the crossing's spares by the condition at the open, "each at a read on it", and states no start or count of its own for them, so FO2's later start needs no change there.
- **The sweep: the conditions and starts.** Every statement of the spares in steps 14, 20 and 50 now agrees on the boundaries, read against R-1270's `open` and `changed`:
  - **Spare (i)** is `nx > C` itself everywhere, "once its server's next xid passes its `C`". Under the model's classing (choice 355) a spare (i) always has `C` at or above its open's next xid. If `C` were below it, `C` would be a completed or running xid with the comment row's 32 bits at or above `h0`: the write itself, with a transaction from before it running, or an alias already taken, with a transaction at or before it running. Those are spare (ii)'s two cases. So spare (i)'s bound of `max + 1` per server and value of `C` holds.
  - **Spare (ii)**, for the write "before" or "older than", for the crossing "at or before" or "no newer than", with the start above, everywhere.
  - **Spare (iii)**, "at or above its open's lowest running xid", its next xid if none ran, everywhere since FL1.
  - **Pointers.** R-0984, R-1249, R-1250, R-1268, R-1294 and R-1040 only point to the spares.
  - **What's left:** two things the sweep's wording leaves out, not its boundaries. The churn's end leaves out a tail after the transaction ends (FP1). R-1288's crossing leaves out a prepared transaction and a standby's replay (FP2).
- **R-1270's and I4's "on a server" and "on their server"** judge a transaction by that server's own snapshot, which on a standby counts it running until the standby replays its end, so neither needs a standby clause. R-1270's paragraph also points to R-0981 and step 20's "Churn".
- **Requirement by requirement, the five changed IDs.**
  - R-0981 and R-1270 are `code` rows for step 14, R-1271 a `code` row and T-0319 a `suite` row for step 20, R-1288 a `doc` row for step 50. None has a tagged test yet; T-0319's simulation and step 14's T-0311 are the tests that will prove them.
  - T-0319's I4 counts the spares apart and reports them, with no bound on spare (ii), so nothing in it contradicts FO2's later start.
  - Apart from FP1 and FP2, I found no contradiction with the procedure or the other README notices.
- **Loud notices and "use this when" lines.** R-1288 stays loud, with "When it's right", "What you give up" and "How to proceed", and says what it gives up, apart from FP1 and FP2. No opt-in call or setting is new in this range, so no "use this when" line is owed.
- **The PR body:** its section for this round matches the text, the manifest and `proofs.md`. So do the changed-IDs paragraph, choices 352 to 357, the notes on choices 318 and 330 and on the FN1 bullet and its sweep, "Open questions" ("None this round") and "End-to-end result" (checker totals, the four runs on `8a72854` and `96cffad`, "18 of 18 jobs each"). One sentence is loose but not wrong. "Break 130 fails the new spare (i) check and I4's spare (i) bound, 249 of 256 on R1's script" gives I4's count; `proofs.md` gives the spare (i) check's as 256 of 256.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway clusters under the worktree's `.claude/scratch/`, TCP only, no Unix sockets, `TMPDIR` set to the scratch, `lc_messages = C`, autovacuum off. Every read is R-0981's one statement, printed `description|xmin|snapshot xmin|snapshot xmax`, and each later read is judged as R-1270's `changed` says, with `C = h0 + ((xmin − h0) mod 2^32)`. As in the last two rounds, the comment is written at xid `X` (739 on 17.11, 753 on 18.6), every database is frozen with `vacuumdb --all --freeze`, and `pg_resetwal -e 1 -x X−20` moves the counter round, so the alias `A = 2^32 + X` is 4294968035 [18.6: 4294968049]. Xids are burnt one per transaction until the next xid is the one wanted. Results are 17.11's, with 18.6's in brackets; both versions behaved the same.

- **P1, the crossing on a quiet server.** Session L takes xid exactly `A` and stays open; nothing else runs.
  - O, opened while L runs, reads `morm 1|739|4294968035|4294968035` [`morm 1|753|4294968049|4294968049`], so `C = A`.
  - O's later read while L runs is **unchanged**, the next xid at `C`.
  - Then L commits and nothing else runs. O's next read is `morm 1|739|4294968036|4294968036` [`…|4294968050|4294968050`]: **changed**. So the connection opened in the crossing counts as changed only after the one transaction that held the crossing has ended.
- **P2, the comment's last write.** T takes xid 4294968036 [4294968050] and stays open, then another session sets the comment again, at xid 4294968037 [4294968051].
  - O2, opened while T runs, reads `morm 2|741|4294968036|4294968038` [`morm 2|755|4294968050|4294968052`], so `C` is the write's xid, below the open's next xid.
  - T commits, and O2's next read is **changed**, `…|4294968038|4294968038` [`…|4294968052|4294968052`].
  - O3, opened after T ended, gets `C` = 8589935333 [8589935347], the write's xid plus 2^32, and its read after one more xid is **unchanged**.

**Not run:**

- PgBouncer: nothing in this range reads `<n>` behind it.
- A hot standby: P1 and P2 only use the snapshot's bounds, which R-0981 already says a standby takes from the primary.
- Postgres 15 and 16.
- A coded model of my own. The findings rest on the procedure's text, R-1270's arithmetic for `C`, the probes above, and the model's counts that `proofs.md` records.

## Findings

### FP1. Minor. R-0981, R-1271 and R-1288: spare (ii)'s churn is said to last while the transaction runs, but each connection opened meanwhile and still open when it ends counts once more after, and in the crossing on a quiet server that's all of it

- **Where:**
  - R-0981's churn sentence (step 14): "… costs a replacement at each such failure there, and a stale statement inside a transaction a discard at its `XX000`, until that transaction ends, a prepared one at `COMMIT PREPARED` or `ROLLBACK PREPARED`, … and, on a standby, the standby replays its end, bounded by those failures and stale statements, not by `max + 1`".
  - R-1271's "Churn" (step 20): "… so one replacement at each session-class failure, or row B2's `XX000`, whose read is on such a connection, and one close at each transaction's end that reads on one, bounded by those failures and stale statements while it runs, not by `max + 1`".
  - R-1288 (step 50, loud), the cost for the comment's last write, which the crossing's cost points to with "as below": "once per such error, statement or transaction end, for as long as that transaction runs, so a long transaction, … can bring back, for its length, the churn this read otherwise removes".
- **What's wrong:**
  - **The tail after the transaction.** A connection opened while that transaction runs keeps its `C` until it's replaced or closed. After the transaction ends, its next session-class failure, row B2 `XX000` or transaction-end read still counts it changed, once. That's one more spare for each connection opened meanwhile that's still open when the transaction ends, at most the connections open on that server then, `max + 1`. Only after that do connections opened later stop counting. The three sentences end the cost when the transaction ends ("until that transaction ends", "while it runs", "for as long as that transaction runs"). So they leave the tail out, and with it the one connection per long transaction that `proofs.md`'s xid horizon record counts: "'(h) long transaction' passes, with 1,011 spare (ii) replacements while the transaction ran and 256 after it ended over 256 sequences, the connection opened just before its end, one per sequence", and "3,603 after it ended" in "The churn".
  - **FO2 makes this the whole cost in the crossing, not a tail.** A connection opened in the crossing counts as changed only once a transaction with an xid at or after the alias has ended. When the one transaction holding the crossing holds the alias itself and nothing later ends first, as on a quiet server, that's its own end. Then no spare comes while it runs, and every one comes after it ends, at the connections opened meanwhile. R-1288's crossing cost says "as below", and below says "for as long as that transaction runs", so the loud notice says the cost stops at the moment it actually starts.
  - **Severity.** It only affects spares, so no stale connection looks unchanged. The tail is at most `max + 1` per server, once per such transaction's end. But each bound is short, and the loud notice misstates when the cost comes.
- **Evidence:**
  - **Probe P1 on 17.11 and 18.6:** in the crossing with only the alias's holder running, a connection opened then reads unchanged while it runs and changed after it commits.
  - **Probe P2:** for the comment's last write, a connection opened while an older transaction ran reads changed after that transaction committed, and one opened after it doesn't.
  - **The procedure:** R-1270's `changed` (`nx > conn.C`) keeps no record of the transaction's end, and `C` is fixed at the open.
  - **The model's own counts** "after it ended", in `proofs.md`'s xid horizon record ("The scripts" and "The churn").
- **Fix:** no owner choice is needed, because this words the decided procedure.
  - **R-0981's churn sentence:** after "the standby replays its end", add "and then once more for each connection opened meanwhile and still open there, at its next such failure, stale statement or transaction end that reads, at most `max + 1` per server, which in the crossing, where nothing after that last xid has ended, is all of it".
  - **R-1271's "Churn":** "bounded by those failures and stale statements while it runs, plus one for each such connection still open when it ends, at most `max + 1` per server, not by `max + 1` alone".
  - **R-1288:** after "for as long as that transaction runs", add "and once more for each such connection still open when it ends". In the crossing's cost, say that on a quiet server, where no transaction after that point ends first, the whole cost comes when the transaction ends.
  - **T-0319's I4** may stay as it is, since it bounds no spare (ii). The fix should check that the model's count of spare (ii) "after it ended" stays at most `max + 1` per server per such end, and say what it found.
  - **Records:** note it in `proofs.md`, at the xid horizon round's record of its spares and this round's FO2 record, and in the PR body.

### FP2. Minor. R-1288: the crossing's condition says "still runs", leaving out a prepared transaction and a standby's replay, which R-0981, R-1271 and the next cost in R-1288 give

- **Where:** R-1288 (step 50, loud), the first of "Three more costs": "and for as long as a transaction that took its transaction id at or before that point still runs, every connection opened there counts as changed at its first such read once …, as below".
- **What's wrong:**
  - **R-0981 and R-1271 state the crossing's condition with the write's.** R-0981's spares sentence and churn sentence and R-1271's "Churn" say the transaction "still runs, or is prepared and not yet committed or rolled back, on its server, on a standby until the standby replays that transaction's end".
  - **R-1288 states them apart.** The very next sentence, the comment's last write, says "is still running, or is prepared and not yet committed or rolled back, on a server, and on a standby until the standby replays its end". The crossing sentence says only "still runs".
  - **So the notice reads as if a prepared transaction doesn't hold the crossing.** Set against its neighbour, "still runs" excludes a prepared transaction, which holds the open's lowest running xid until `COMMIT PREPARED` or `ROLLBACK PREPARED`, across restarts. A standby's lag after that transaction's end is left out too. "As below" points to how a connection counts, after the condition, not to the condition.
  - **History.** The gap dates from FK2's fix (`7743813`, choice 330), and none of the later rounds' changes to that sentence closed it.
  - **What it costs:** only spares, and "How to proceed" already says to resolve prepared transactions. But the loud notice is one of the statements of the crossing's condition this round's sweep set out to bring in line, and it doesn't agree with R-0981 and R-1271.
- **Evidence:** the texts quoted above. FK2's own record in `proofs.md`: "a prepared transaction keeps its xid running, with no session and across restarts, until `COMMIT PREPARED` or `ROLLBACK PREPARED`".
- **Fix:** no owner choice is needed.
  - **R-1288's crossing:** "for as long as a transaction that took its transaction id at or before that point is still running, or is prepared and not yet committed or rolled back, there, and on a standby until the standby replays its end, every connection opened there …".
  - **The records:** note it in `proofs.md`'s FK2 record of choice 330 and in the PR body's choice 330.
  - Do it with FP1, which touches the same sentences.

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | FP1, FP2 |

No finding needs an owner choice.

- **FO1 and FO2 are fixed as the thirty-seventh review recommended, read literally,** in R-0981, R-1270, R-1271, T-0319's I4 and R-1288, with R-1270's `changed` comment from the sweep. Choices 352 to 354 are right: the crossing's `C` is the alias itself, and I4 needs no start.
- **The sweep's boundaries agree everywhere:** spare (i) at `nx > C`, spare (ii) "before" the write and "at or before" the alias, the crossing's start once an xid at or after the alias has ended, and spare (iii) at or above the open's lowest running xid.
- **What's left:**
  - **FP1, the churn's end.** It's stated as the transaction's end, but each connection opened meanwhile and still open then counts once more after it. In the crossing on a quiet server that's the whole cost (probe P1 on 17.11 and 18.6).
  - **FP2, R-1288's crossing condition.** It leaves out a prepared transaction and a standby's replay, which R-0981, R-1271 and its own next sentence give.
- **The checks agree:**
  - The five changed IDs match INDEX's entry and the PR body.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `96cffad`, 18 of 18 jobs on push and on `pull_request`.
  - The PR body matches the text, choices 352 to 357 and the notes on choices 318 and 330 included.

**PR #3 isn't ready for the owner yet,** but only by one wording pass over the spare (ii) churn's end and R-1288's crossing condition: R-0981 in step 14, R-1271 in step 20 and R-1288 in step 50. The pass needs notes in `proofs.md` and the PR body and a check of the model's count after the transaction ends, followed by a check of the edits, the checker and CI.
