# Step 55 independent review, thirty-seventh round

PR #3 (`step-55-enum-proofs`), head `5046398`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 52e0319 origin/step-55-enum-proofs`, two commits: FN1 to FN3 in R-1288 with the sweep's two R-1294 changes (`6557ae7`), and `proofs.md`'s record of the fix (`5046398`). Only plan text changed: step 50, `proofs.md` and `manifest.json`. I also checked that nothing since `9066409` regressed, by re-reading every statement of the xid horizon's spares against the procedure and probing the crossing case on real Postgres.

## What I read

- **On the PR branch:**
  - `rules.md`, `contracts.md` (unchanged in this range) and `proofs.md`'s new section "The thirty-sixth review's fix, FN1 to FN3", with the notes it adds to the FK2 and FM1 records.
  - **The changed IDs in full:** R-1288 and R-1294 (step 50).
  - **For the sweep:** R-1249, R-1250, R-1268 and R-1292 (step 50); R-0981, R-1245, R-0718's rows A1 to D1, and R-1270 (state table, `open`, `old`, `changed`, `on_error`, "A pool that reaches several servers") (step 14); R-1271's "Churn" and "Memory" and T-0319's I4 (step 20). `coverage.md`'s rows for R-1288 and R-1294.
- **On `origin/main`:** `reviews/step-55-review-36.md`, and INDEX's Decisions from "The thirty-second review's FJ2 (2026-12-02)" to "The thirty-sixth review's fix (2026-12-03)".
- **The PR body** at the head: this round's section, the changed-IDs paragraph for it, choices 330 and 347 to 351, "Open questions" and "End-to-end result".

I didn't read or run `plans/models/` or `plans/wip/`.

## What I checked and ran

- **CI on the head.** `5046398` is green on push (run 46993219157) and on `pull_request` (run 46993227111), 18 of 18 jobs each; the PR's 36 check runs are all successful. The round's text head `6557ae7` is green too (push 46992755319, `pull_request` 46992764942).
- **The coverage checker,** on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `52e0319` to the head, only R-1288 and R-1294 changed, each in `text` and `block`. No ID is new or gone (1,294 and 329 either side), and `master_sha256` and `frame` didn't change. That matches INDEX's entry "The thirty-sixth review's fix (2026-12-03)" and the PR body's changed-IDs paragraph ("the thirty-sixth review's fix changed R-1288 and R-1294 (step 50)"). `contracts.md` and `coverage.md` didn't change; both rows hold only their openings (choice 350).
  - **Whole PR,** `origin/main`'s manifest against the head's: 50 changed IDs (38 requirements, 12 test obligations) and 83 new (54 and 29), none gone, as the last round found.
- **FN1, read literally: fixed as recommended.** R-1288's first cost now reads "for as long as a transaction that took its transaction id before that point still runs". `proofs.md`'s record of choice 330 in the FK2 bullet now says "took its transaction id before the crossing", with an in-place note. The sweep's claim holds: R-0981 and R-1271 say "took its xid before", R-1270's "A pool that reaches several servers" and T-0319's I4 say "older than". But the condition all of them share is one xid short, and the timing they give for the crossing case isn't always so (FO1, FO2).
- **FN2, read literally: fixed as recommended.** Spare (i) now reads "at its next stale-session error, stale statement inside a transaction from a cached statement whose type was dropped, or read at a transaction's end", spare (ii)'s qualifier. It agrees with R-1270's `on_error`, which reads `<n>` for `old` only when `pooled or err is XX000` and runs `old` only when `!pooled and err is XX000`, and with rows B1 and B2. The FM1 record in `proofs.md` and the FM1 bullet in the body have their notes.
- **FN3, read literally: fixed as recommended.** R-1288 reads "three words and one bit per connection", as R-1270's state table, its "A pool that reaches several servers" and R-1271's "Memory" count it. R-0981's "three words per connection" is the read at open's own cost and is right.
- **The sweep's two R-1294 changes:**
  - **The kept-type bound (choice 347).** The new clause is R-1249's word for word, placed before "so up to twice that" as in R-1249. It's right against R-0981 and R-1271: an old label's `22P02` names `_morm_retired_byhand_st` and no bound parameter's text holds `_morm_retired_`, so R-1245's seventh row makes it session class, and in a pool that reaches several servers a connection whose server changed since it opened is old beyond the `max` per epoch, one per connection per committed write, with the spares on top. The 4 × `max` term R-1249 has for stored text that changes doesn't apply here: the new connection's run of the same call fails the same way, so it never confirms.
  - **The rename without the reset (choice 348).** "after the rename, or, on a standby in such a pool, after that standby's replay of it" is right against R-0981 ("a change made by hand moves no `<n>`, so it counts from its replay on the connection's server … within `stale_cooldown` of that replay") and R-1270. A connection that fails this way was opened before the rename reached its server, since one opened after prepares against the new type, and it isn't old only in an epoch that started before it opened, which ends within `stale_cooldown` of the replay. It uses the words R-1288's "What you give up" uses.
  - **History.** `proofs.md` says the FJ2(b), option (c) and xid-horizon rounds changed only R-1294's sentence on the rename without the reset. Comparing R-1294's manifest text across every commit since `9066409` confirms it: `7b66fff`, `2d84e33` and `d8e0263` change that sentence and nothing else, and only `6557ae7` touches the kept-type bound.
- **The two things choice 351 leaves, rightly.** R-1288's opening sentence says how the read judges a connection; the three spares that follow name where they act, and "replaced or closed" covers a discard inside a transaction. A suspended epoch only removes replacements and reads, so every bound that leaves it out is still an upper bound, and R-1249, R-1250 and R-1268 say that refused connections pause replacements.
- **Requirement by requirement, R-1288 and R-1294.** Both are `doc` rows for step 50's README, with no test of their own yet. Apart from FO1 and FO2, I found no contradiction with R-0981, R-1270, R-1271, T-0319, R-1249, R-1250, R-1268, R-1292 or the other README notices.
- **Loud notices and "use this when" lines.** R-1288 and R-1294 stay loud, each with "When it's right", "What you give up" and "How to proceed". No opt-in call or setting is new in this range, so no "use this when" line is owed.
- **The PR body:** its section for this round, the changed-IDs paragraph, "Open questions" ("None this round"), "End-to-end result" (checker totals, the four CI runs on `6557ae7` and `5046398`, "18 of 18 jobs each") and choices 347 to 351 match the text, the manifest and CI. Choice 330 and the FN1 bullet ("only one that took its xid before the crossing makes a connection opened after it count as changed") depend on FO1.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway clusters under the worktree's `.claude/scratch/`, TCP only, no Unix sockets, `TMPDIR` set to the scratch, `lc_messages = C`, autovacuum off. Every read is R-0981's one statement, printed `description|xmin|snapshot xmin|snapshot xmax`, and each later read is judged as R-1270's `changed` says, with `C = h0 + ((xmin − h0) mod 2^32)`. As in the last round's Q2, the comment is written at xid `X` (739 on 17.11, 753 on 18.6), every database is frozen with `vacuumdb --all --freeze`, and `pg_resetwal -e 1 -x X−20` moves the counter round, so the alias `A = 2^32 + X` is 4294968035 [18.6: 4294968049]. Xids are burnt one per transaction until the next xid is the one wanted. Results are 17.11's, with 18.6's in brackets; both versions behaved the same.

- **R1, a transaction holding the alias itself.** Session L takes xid exactly `A` and stays open; no other transaction runs.
  - O, opened while L runs, reads `1|739|4294968035|4294968035` [`1|753|4294968049|4294968049`], so `h0 = A` and `C = A`.
  - After one more xid is burnt, O's later read is `1|739|4294968035|4294968037` [`…|4294968051`]: next xid above `C`, so **changed**. L took its xid at the alias, not before it.
  - After L commits, O2 opens with `h0` past `A`, so its `C` is `A + 2^32`, and its later read is **unchanged**.
- **R2, the crossing case's first read.** L1 takes xid `A − 1` and L2 takes `A`; both stay open.
  - O, opened while both run, reads `1|739|4294968034|4294968034` [`1|753|4294968048|4294968048`]: `h0 = A − 1`, `C = A`, and the snapshot's next xid is `A − 1`, below `C`, because Postgres's snapshot `xmax` is the latest completed xid plus one.
  - O's first later read, with nothing ended since, is `1|739|4294968034|4294968034` [`…|4294968048`]: **unchanged**.
  - After one more xid is burnt and ends, O's next read is `1|739|4294968034|4294968037` [`…|4294968051`]: **changed**.

**Not run:**

- PgBouncer: nothing in this range reads `<n>` behind it.
- A hot standby: R1 and R2 only use the snapshot bounds, which R-0981 already says a standby takes from the primary. The last round's Q1 covers the standby for the same statement.
- Postgres 15 and 16.
- A coded model of my own. The findings rest on the procedure's text, R-1270's arithmetic for `C` and the probes above.

## Findings

### FO1. Minor. R-0981, R-1270, R-1271, T-0319 and R-1288: the crossing case counts a transaction that took its xid before the alias, but the one holding the alias itself counts too

- **Where:**
  - R-0981 (step 14), its spares sentence and its churn sentence: "a transaction that took its xid before the comment's last write, or before the last xid since with that `xmin`'s 32 bits".
  - R-1270 (step 14), "A pool that reaches several servers": "while a transaction older than the comment's last write, or than the last xid since with its `xmin`'s 32 bits, runs or stays prepared".
  - R-1271's "Churn" (step 20): "took its xid before the comment's last write, or before the last xid since with that `xmin`'s 32 bits".
  - T-0319's I4 (step 20): "connections opened while a transaction older than the comment's last write, or than the last xid since with its `xmin`'s 32 bits, ran on their server".
  - R-1288 (step 50, loud), the first cost as FN1 left it: "for as long as a transaction that took its transaction id before that point still runs".
- **What's wrong:**
  - **`C` is `A` whenever the open's lowest running xid `h0` is at or below `A`,** the last xid since with the `xmin`'s 32 bits. So a connection opened while a transaction holding `A` itself runs has `C = A`, and counts as changed once its next xid passes `A`. That transaction didn't take its xid "before" `A`, and isn't "older than" it.
  - **For the comment's last write there's no such gap:** that write has committed, so no running transaction holds its xid. Only the crossing clause is short.
  - **What it costs:** while that one transaction runs, every connection opened on the server, its replacements included, is a spare, at each session-class failure, row B2's `XX000` or transaction end that reads on one, beyond spare (i)'s `max + 1` per server per about 2^32 xids. None of the stated conditions covers it, so R-0981's and R-1271's bounds and R-1288's loud cost miss a case, and T-0319's I4, which classes spares by these conditions, has no class for it: its connections all share one value of `C`, and can pass `max + 1`.
  - Only spares are affected: no stale connection looks unchanged.
- **Evidence:** probe R1 on 17.11 and 18.6. With only L running, holding the alias xid itself, a connection opened then has `C = A` and its later read counts it changed; one opened after L ends doesn't. R-1270's `open` (`conn.C = h0 + ((conn.xmin - h0) mod 2^32)`) and `changed` (`nx > conn.C`).
- **Fix:** no owner choice is needed, because this words the decided procedure.
  - **The wording:** in R-0981's two sentences and R-1271's "Churn", "or before the last xid since with that `xmin`'s 32 bits" becomes "or at or before the last xid since with that `xmin`'s 32 bits". In R-1270 and T-0319's I4, "or than the last xid since with its `xmin`'s 32 bits" becomes "or no newer than the last xid since with its `xmin`'s 32 bits". In R-1288, "took its transaction id before that point" becomes "took its transaction id at or before that point".
  - **The records:** note it in `proofs.md`'s FN1 record and its FK2 record of choice 330, which quote the condition, and in the PR body's FN1 bullet and choice 330.
  - **The model:** the fix should check that the model's I4 classing counts a long transaction holding the alias xid itself as this spare, and say what it found.

### FO2. Minor. R-0981, R-1270, R-1271 and R-1288: the crossing case is said to count a connection changed "at its first read", but not until a transaction at or after the alias has ended

- **Where:**
  - R-0981's spares sentence: "… on its server, on a standby until the standby replays that transaction's end, where `C` is below the open's next xid, so its first read counts it changed".
  - R-0981's churn sentence and R-1271's "Churn": "every connection opened there meanwhile, a replacement included, is one", with replacements and closes at each failure or transaction end "whose read is on such a connection".
  - R-1270's "A pool that reaches several servers": "every connection opened there at its first read".
  - R-1288 (loud): "every connection opened there counts as changed at its first such read, as below".
- **What's wrong:**
  - **For the comment's last write, the statement is right.** That write committed before the open saw its row, so the open's snapshot next xid is above it, and `C`, the write's xid, is below the open's next xid.
  - **For the crossing, it isn't always.** `C` is the alias `A`, and the snapshot's next xid is the latest completed xid plus one. So while `A` and every later xid are still running, or none has been assigned, the open's next xid is at or below `C`. The connection then reads unchanged until a transaction with an xid at or after `A` has ended on its server. That's the same kind of start that spare (iii) already states: "once any transaction with an xid at or above its open's lowest running xid has ended there".
  - **What it costs:** the spare comes later, or not at all on a connection closed first, so it never hides a stale session and the bounds still hold. But the mechanism R-0981 gives ("where `C` is below the open's next xid") is false in that case, and the loud notice says when a cost starts, not quite rightly.
  - On a busy server some later xid ends at once, so this is narrow. It's a statement of the procedure that the procedure doesn't match, though, and FO1's fix touches the same words.
- **Evidence:** probe R2 on 17.11 and 18.6. With L1 at `A − 1` and L2 at `A` both running, a connection opened then reads next xid `A − 1` with `C = A`. Its first later read, with nothing ended, is unchanged; after one later xid ends, it's changed.
- **Fix:** no owner choice is needed.
  - **R-0981's spares sentence:** for the crossing, say that `C` is at or above the alias, so the first read counts the connection changed once a transaction with an xid at or after the alias has ended there, which on a busy server is at once. "where `C` is below the open's next xid" stays for the comment's last write.
  - **R-0981's churn sentence, R-1270's "A pool that reaches several servers", R-1271's "Churn" and R-1288's first cost:** give the crossing case the same start, in the words spare (iii) uses, such as R-1288's "counts as changed at its first such read once any transaction that took its transaction id at or after that point has ended there, which on a busy server is at once".
  - **T-0319's I4** ("each at a read on it") already allows a later read and needs no change.
  - Do it with FO1, as one sweep of every statement of the crossing, and note it in `proofs.md` and the PR body.

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | FO1, FO2 |

No finding needs an owner choice.

- **FN1 to FN3 are fixed as the thirty-sixth review recommended, read literally,** and their records and notes in `proofs.md` and the PR body say what the text does.
- **The sweep's two R-1294 changes are right** against R-1249, R-0981, R-1270 and R-1271, and the two things choice 351 leaves are right to leave.
- **What's left is the crossing case's exact condition and start,** in every statement of it, not only the clause FN1 fixed:
  - **FO1:** the transaction holding the alias xid itself holds the horizon too, so "before" needs to be "at or before".
  - **FO2:** the first read counts a connection changed only once a transaction at or after the alias has ended. Probes R1 and R2 show both on 17.11 and 18.6.
  - Both only affect spares: no stale connection looks unchanged.
- **The checks agree:**
  - R-1288 and R-1294 are the only changed IDs, matching INDEX's entry and the PR body.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `5046398`, 18 of 18 jobs on push and on `pull_request`.
  - The PR body matches the text, choices 347 to 351 included; choice 330 and the FN1 bullet depend on FO1.

**PR #3 isn't ready for the owner yet,** but only by one wording sweep of the crossing case: R-0981 and R-1270 in step 14, R-1271 and T-0319 in step 20, and R-1288 in step 50. The sweep needs notes in `proofs.md` and the PR body and a check of the model's I4 classing, followed by a check of the edits, the checker and CI.
