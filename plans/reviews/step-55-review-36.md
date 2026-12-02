# Step 55 independent review, thirty-sixth round

PR #3 (`step-55-enum-proofs`), head `52e0319`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 5ccf08c origin/step-55-enum-proofs`, two commits: FM1 in R-1288 with FM2 in `proofs.md` (`e784fbd`), and `proofs.md`'s record of the fix (`52e0319`). Only plan text changed: step 50, `proofs.md` and `manifest.json`. Because the round is small, I also made a last pass over the whole PR since `9066409` for the owner's three design changes: the read at open, option (c) and the `xmin` compare with its horizon and FK1(a).

## What I read

- **On the PR branch:**
  - `rules.md`, `contracts.md` (unchanged in this range) and `proofs.md`'s new section "The thirty-fifth review's fix, FM1 and FM2", with the FL2 sweep sentence it corrects.
  - **The changed ID in full:** R-1288 (step 50).
  - **For the sweep and the last pass:** R-0981, R-1270 (state table, procedure, "A pool that reaches several servers") and the rows A1 to D1 (step 14); R-0984, R-1271 and T-0319 (step 20); R-1116 (step 41); R-1249, R-1250, R-1268, R-1292 and R-1294 (step 50); R-1040 (step 59). I also read `coverage.md`'s row for R-1288.
- **On `origin/main`:** `reviews/step-55-review-35.md`, and `reviews/step-55-review-33.md` and `-34.md` where they word the crossing case. I read INDEX's Decisions from "The thirty-second review's FJ2 (2026-12-02)" to "The thirty-fifth review's fix (2026-12-03)".
- **The PR body** at the head: this round's section, the changed-IDs paragraphs, choices 330 and 337 to 346, "Open questions" and "End-to-end result".

I didn't read or run `plans/models/` or `plans/wip/`.

## What I checked and ran

- **CI on the head.** `52e0319` is green on push (run 46988984523) and on `pull_request` (run 46988996026): 36 check runs, all successful. The round's text head `e784fbd` is green too (push 46988614197, `pull_request` 46988624721).
- **The coverage checker,** on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `5ccf08c` to the head, only R-1288 changed, in `text` and `block`. No ID is new or gone (1,294 and 329 either side), and `master_sha256` and `frame` didn't change. That matches INDEX's entry "The thirty-fifth review's fix (2026-12-03)" and the PR body's changed-IDs paragraph for this round. `contracts.md` and `coverage.md` didn't change, and `coverage.md`'s row for R-1288 holds only its opening (choice 346).
  - **Whole PR,** `origin/main`'s manifest against the head's: 50 changed IDs (38 requirements, 12 test obligations) and 83 new (54 and 29), none gone, as the last round found.
- **FM1, read literally: fixed as recommended.** R-1288's spare (i) sentence reads "at its next stale-session error, stale statement inside a transaction or read at a transaction's end", the review's words.
  - **Its sweep holds for the bounds.** R-0981's churn sentence and R-1271's "Churn" name "row B2's `XX000`". R-0981's statement of the spares, R-1270's state table and `changed` comment and "A pool that reaches several servers", R-0984 ("besides the xid horizon's spares"), and T-0319's I4 ("each at a read on it") state no points. R-1288's spare (ii) and (iii) name them.
  - **The text beside it isn't free of a near error, though.** The new words name every stale statement inside a transaction, where only row B2's reads `<n>` (FN2). The same sentence also keeps an older slip of the kind FL1 fixed (FN1).
- **FM2, read literally: fixed as recommended.** `proofs.md` now says "R-1040, R-1249, R-1250 and R-1268 refer to "the xid horizon's spares" or "the transaction-id spares that notice states", and R-1292 and R-1294 to the notice beside `read_only`, each with no bound of its own". In the manifest at the head, R-1040 has "the xid horizon's spares". R-1249, R-1250 and R-1268 have "the transaction-id spares that notice states". R-1292 (twice) and R-1294 (once) have "the notice beside `read_only`", and neither has the word "spare".
  - **The quotation check:**
    - **The PR body's FL1 bullet** now says "R-0981, R-1270 and R-1271's "Churn" already gave the start as "at or above its open's lowest running xid"". All three have the phrase: R-0981 twice, R-1270 in "A pool that reaches several servers" and R-1271 in "Churn". R-1270's state table gives `C` and "the next xid when no transaction with an xid was running", as choice 344 says.
    - **The FL2 sweep in the body** now names R-1040, R-1249, R-1250 and R-1268 and, apart, R-1292 and R-1294.
    - **The size before the move** reads 235,617 bytes in `proofs.md`'s thirty-fourth record and in choice 337. No "235,618" is left in either.
- **Requirement by requirement, for R-1288.** The FM1 sentence agrees with R-1270: `on_error` runs `old` at row B2's `XX000` after its read, and `changed` is true there once the next xid passes `C`. Apart from FN1 to FN3, I found no contradiction with R-0981, R-1270, R-1271, T-0319 or the other README notices.
- **Loud notices and "use this when" lines.** R-1288 stays loud, with "When it's right", "How to proceed" and "What you give up". No opt-in call or setting is new in this range, so no "use this when" line is owed.
- **The PR body:**
  - Its section for this round, its changed-IDs paragraph ("the thirty-fifth review's fix changed R-1288 (step 50)"), "Open questions" ("None this round") and "End-to-end result" match the text, the manifest and CI. "End-to-end result" gives the checker totals, the four CI runs on `e784fbd` and `52e0319`, and "18 of 18 jobs each".
  - **Choices 344 to 346** say what the text and `proofs.md` do. Choice 330 says R-1288's first cost states the crossing "as R-0981 and R-1271 state it", which it doesn't quite (FN1).
- **The last pass since `9066409`,** over the read at open, option (c), and the `xmin` compare with its horizon and FK1(a):
  - **The one statement** is in R-0981 word for word. It runs on 17.11 and 18.6, primary and standby (probes Q1 and Q2), assigns no xid and returns the comment, the row's 32-bit `xmin` and the snapshot's 64-bit bounds.
  - **The proof that no committed write is missed holds** as R-0981 argues it. Any write the open didn't see has an xid at or above the open's lowest running xid `h0`, because the snapshot treats every xid below `h0` as ended. If its low 32 bits equal the open's `xmin`, that xid is at or above `C`. A later read that sees the write has a next xid above it, because Postgres's snapshot `xmax` is the latest completed xid plus one.
  - **The same argument holds where I tried to break it:**
    - **After `pg_upgrade`,** which sets the new cluster's next xid from the old one, so frozen catalog rows can carry raw `xmin`s above the counter's 32 bits. `C` is reckoned from `h0`, not from the `xmin`'s age, so a later write with those 32 bits is at or above `C` all the same.
    - **On a standby promoted with connections open.** Every xid assigned after promotion is above the standby's last completed xid, so it's at or above every open's `h0` there.
    - **On a standby holding a crashed primary's xids** until the next running-xacts record. `h0` stays low a little longer, which only widens spare (ii) for that time, and never hides a change.
  - **Option (c)'s paths:**
    - `session` sets the end read's mark only with no `call.n`, no hold and the epoch not suspended. `at_end` clears it and closes the connection on a changed server or a failed read. A held connection is closed at release, by the rule beside `db.hold()` in step 50.
    - R-0981, R-1270, R-1271 and R-1288 say the same of these paths, apart from R-1288's per-connection memory (FN3).
  - **FK1(a):** with no row at the open, `C = h0` and a missing `xmin` differs from every `xmin`. Every read that can find no row is closed as R-0981 says.
  - **What the last pass found** is FN1 and FN3. Both are in R-1288's loud notice, and both were added in earlier rounds that the reviews since didn't flag.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

I used throwaway clusters under the worktree's `.claude/scratch/`, TCP only, with no Unix sockets, `TMPDIR` set to the scratch, `lc_messages = C` and autovacuum off. Every read is R-0981's one statement, printed `description|xmin|snapshot xmin|snapshot xmax`. Each later read is judged as R-1270's `changed` says: `<n>` or `xmin` differs, or the next xid is above `C`, with `C = h0 + ((xmin − h0) mod 2^32)`. Results are 17.11's, with 18.6's in brackets.

- **Q1, primary and a streaming hot standby** (`pg_basebackup -R -X stream`; each standby read waits for replay of `pg_current_wal_insert_lsn()`):
  - **Case B:** session L runs `BEGIN; SELECT 1` with no xid. Then `COMMENT ON SCHEMA _morm IS '2'` commits at xid 740 [754], and only then does L take xid 741 [755]. A connection opened with L still running reads `2|740|741|741` [`2|754|755|755`], so `C` is 2^32 + 740 [2^32 + 754]. Its later read, `2|740|741|743` [`…|757`], is **unchanged**, on the primary and the standby alike. A transaction that began before a write but took its xid after it doesn't hold the horizon below the write.
  - **Case A:** L takes xid 743 [757] first, then the comment is written at 744 [758]. The open reads `3|744|743|745` [`3|758|757|759`], so `C` is 744 [758]. The later read, `…|746` [`…|760`], is **changed**, on both servers. That's spare (ii).
- **Q2, a real crossing of the comment's `xmin` alias, primary only.** The comment is written at xid 739 [753], then every database is frozen with `vacuumdb --all --freeze`, which keeps the raw `xmin`. Then `pg_resetwal -e 1 -x 719` [`733`] moves the counter round to 2^32 + 719 [2^32 + 733]. The comment still reads `1|739|…`. The alias, 2^32 + 739 [2^32 + 753], is "that point" in R-1288's first cost.
  - Session M runs `BEGIN; SELECT 1` before the crossing, with no xid. Session L takes xid 2^32 + 719 [2^32 + 733] before the crossing. Then 30 xids are burnt past the alias.
  - **O1,** opened with L running, reads `1|739|4294968015|4294968046` [`1|753|4294968029|4294968060`]. Its `C` is the alias, and its later read is **changed**. That's R-1288's crossing clause, as R-0981 states it.
  - **L commits, then M takes xid 4294968047 [4294968061],** after the crossing. M began before the crossing and is still running.
  - **O2,** opened while M runs, reads `1|739|4294968047|4294968047` [`1|753|4294968061|4294968061`]. Its `C` is 2^33 + 739 [2^33 + 753]. Its later read is **unchanged**, before M ends and after. So a connection opened "for as long as a transaction that began before that point still runs" doesn't count as changed at its first read when that transaction took its xid after the point (FN1).
- **Q3, stale statements inside a transaction.** One session prepares `p(st) AS SELECT $1::text` over an enum `st`, and `r AS SELECT * FROM t`. Another runs `DROP TYPE st; ALTER TABLE t ADD COLUMN v int`. Then, in the first session:
  - `BEGIN; EXECUTE p('a')` fails with `XX000` `cache lookup failed for type 16385`. That's row B2's signal.
  - `BEGIN; EXECUTE r` fails with `0A000` `cached plan must not change result type`. That's row B1's, a stale statement inside a transaction that reads no `<n>` (FN2).
  - The results are the same on both versions.

**Not run:**

- PgBouncer: nothing in this range reads `<n>` per connection behind it.
- Postgres 15 and 16.
- A coded model of my own. The fix changes wording only, and my findings rest on the procedure's text and the probes above.

## Findings

### FN1. Minor. R-1288 (loud): the crossing clause says "a transaction that began before that point", where the procedure counts only one that took its transaction id before it

- **Where:** R-1288 (step 50), "Three more costs, loudly", the first cost: "About once per 4.3 billion transaction ids on a server, each connection open there counts as changed … and is replaced or closed, once, and for as long as a transaction that began before that point still runs, every connection opened there counts as changed at its first such read, as below."
- **What's wrong:**
  - **The procedure** sets `C = h0 + ((xmin − h0) mod 2^32)`, with `h0` the open's lowest running xid. A connection opened after the crossing has its `C` at or below the open's next xid only when a running transaction's xid is below the alias. That's how R-0981 states it: "while a transaction that took its xid before the comment's last write, or before the last xid since with that `xmin`'s 32 bits, still runs". R-1271's "Churn" says the same.
  - **A transaction with no xid** doesn't hold `h0`. So one that began before the crossing and took its xid after it, or never took one, makes no connection count as changed.
  - **R-1288 says "began",** so the loud notice states a cost the procedure doesn't have, and it differs from R-0981 and R-1271. It's the same slip FL1 fixed in spare (iii)'s start ("since the oldest one running at its open began"). This clause came in with FK2's fix, in the thirty-third review's own wording, and choice 330 says it states the crossing "as R-0981 and R-1271 state it".
  - Spare (ii)'s sentence beside it already says "took its transaction id", so only this clause is short.
- **Evidence:**
  - Probe Q2 on 17.11 and 18.6: O2 was opened while M, begun before the crossing with its xid taken after it, still ran, and it reads unchanged.
  - Probe Q1 shows the same for spare (ii)'s write, on the primary and the standby: a transaction begun before the write with its xid taken after leaves the connection unchanged, and one that took its xid before makes it changed.
  - R-0981's spares sentence and churn sentence, R-1271's "Churn", and R-1270's `open` and `changed`.
- **Fix:** no owner choice is needed, because this words the decided procedure.
  - In R-1288, replace "for as long as a transaction that began before that point still runs" with "for as long as a transaction that took its transaction id before that point still runs".
  - Correct `proofs.md`'s record of choice 330 ("for as long as a transaction that began before the crossing still runs") in place with a note, as FL2's fix did. Choice 330 in the PR body ("as R-0981 and R-1271 state it") then holds as written.
  - Sweep the other statements of the crossing for "began", "started" or "older": R-0981, R-1270's `changed` comment and "A pool that reaches several servers", R-1271 and T-0319's I4. I found only R-1288's. Step 14's and T-0319's "a transaction older than … the last xid since with its `xmin`'s 32 bits" compare xids, which is right.

### FN2. Minor. R-1288 (loud): FM1's new words make spare (i) act at any "stale statement inside a transaction", but only row B2's, a cached statement whose type was dropped, reads `<n>`

- **Where:** R-1288 (step 50), the first cost as FM1 left it: "each connection open there counts as changed at its next stale-session error, stale statement inside a transaction or read at a transaction's end, and is replaced or closed, once".
- **What's wrong:**
  - **Spare (ii)'s sentence** in the same paragraph qualifies the point: "each stale statement inside a transaction on one, a cached statement whose type was dropped, closes it". Spare (iii)'s "once per such error, stale statement or transaction end" points back to it.
  - **Spare (i)'s new words carry no qualifier.** Straight to Postgres, the other stale statements inside a transaction, row B1's `0A000` and R-1245's second-row `22P02`, roll back, evict and make an entry. They run no `old`, so nothing counts the connection changed there. Inside a transaction, R-1270's `on_error` reads `<n>` itself only when `pooled or err is XX000`, and runs `old` only when `!pooled and err is XX000`. A `0A000`'s request may read `<n>` through the gate, but no `old` follows that read.
  - **So the sentence names a point where the procedure does nothing.** A connection past `C` whose next stale statement in a transaction is a `0A000` isn't replaced or closed there; that happens at its next stale-session error, row B2's `XX000` or read at a transaction's end. That's the third-round form of the error FM1 fixed: a list of points that doesn't match the procedure, this time by naming too much.
- **Evidence:**
  - R-1270's `on_error`, rows B1 and B2 in step 14's table, and R-1288's spare (ii) sentence.
  - Probe Q3 on 17.11 and 18.6. Inside a transaction a cached statement over a dropped type fails with `XX000` `cache lookup failed for type`, row B2's signal. A cached `SELECT *` over a table given a column fails with `0A000` `cached plan must not change result type`, a stale statement of row B1's.
- **Fix:** no owner choice is needed.
  - In R-1288, replace "at its next stale-session error, stale statement inside a transaction or read at a transaction's end" with "at its next stale-session error, stale statement inside a transaction from a cached statement whose type was dropped, or read at a transaction's end". That's spare (ii)'s qualifier, so the three spares name the same points.
  - Note it in `proofs.md`'s FM1 record, and in the PR body's FM1 bullet, which quote the unqualified words.

### FN3. Minor. R-1288 (loud): the per-connection cost reads "three words per connection", leaving out the end read's bit that R-1270 and R-1271 count

- **Where:** R-1288 (step 50): "It costs one more catalog read per connection opened and one at the end of each transaction in which such an error came as it is with no read, each assigning no transaction id, and three words per connection".
- **What's wrong:**
  - **The other texts count four things.** R-1270's state table has "three words per connection" for `<n>`, `xmin` and `C`, and a separate row, "The end read's mark", at "one bit per connection". R-1270's "A pool that reaches several servers" says "three words and one bit per connection", and so does R-1271's "Memory".
  - **R-1288 states the cost of that same read at a transaction's end,** which the bit exists for, but gives only the words. The bit came in with option (c). Its INDEX entry says "Cost: one read per such transaction and one bit per connection", and R-1288 then read "a word per connection" (`2d012b6`) and has read "three words per connection" since `db94975`. The loud notice states the memory cost a little short, and it differs from R-1270 and R-1271.
  - R-0981's "one catalog read per open and three words per connection" is the read at open's own cost, so it's right as it stands.
- **Evidence:** R-1270's state table rows "What a connection opened under" and "The end read's mark"; R-1270's and R-1271's "three words and one bit per connection"; R-1288 at `2d012b6`, `db94975` and the head.
- **Fix:** no owner choice is needed. In R-1288, replace "and three words per connection" with "and three words and one bit per connection".

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | FN1, FN2, FN3 |

No finding needs an owner choice.

- **FM1 and FM2 are fixed as the thirty-fifth review recommended, read literally.** The fix's sweep and quotation check hold: the bounds name row B2, the quotations match the text, and the body's size reads 235,617 bytes.
- **What's left is wording in R-1288's loud notice:**
  - **FN1:** the crossing clause counts a transaction that "began" before the crossing, where only one that took its xid before it counts. That's the same slip as FL1. Probe Q2 shows it across a real crossing on 17.11 and 18.6.
  - **FN2:** FM1's new words name every stale statement inside a transaction, where only row B2's reads `<n>`.
  - **FN3:** the per-connection cost leaves out the end read's bit.
- **The last pass found nothing else.** The read at open, option (c), and the `xmin` compare with its horizon and FK1(a) hold, and so does the argument that no committed write of the comment is missed, through `pg_upgrade`'s counter reset and a standby's promotion.
- **The checks agree:**
  - R-1288 is the only changed ID, matching INDEX's entry and the PR body.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `52e0319`, 18 of 18 jobs on push and on `pull_request`.
  - The PR body matches the text, choices 344 to 346 included; choice 330 depends on FN1.

**PR #3 isn't ready for the owner yet,** but only by three one-sentence wording fixes, all in R-1288 (step 50), with notes in `proofs.md` and the PR body, followed by a check of the edits, the checker and CI.
