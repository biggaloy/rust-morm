# Step 55 independent review, thirty-fourth round

PR #3 (`step-55-enum-proofs`), head `7743813`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff db94975 origin/step-55-enum-proofs`, three commits: the thirty-third review's fix of FK1 as the owner decided (option (a)), FK2 and FK3 (`cc00818`, `d6b02e0`), and its record in `proofs.md` (`7743813`). Only plan text changed: steps 14, 20, 41 and 50, `proofs.md` and `manifest.json`. I reviewed FK1(a) as a procedure, not only as wording, and checked that nothing since `9066409` regressed on the paths it touches.

## What I read

- **On the PR branch:**
  - `rules.md`; `proofs.md`'s new section "The thirty-third review's fix, FK1 to FK3", with its sweep and its bounds.
  - **Every changed ID in full:** R-1270 (state table, the seven things with no lock, the whole procedure, the read order, "A pool that reaches several servers") and R-0981, with its rows and churn paragraph, and T-0311 (step 14); R-1271 (its stale-session bullet and "Churn") and T-0319 (its world, I4, I8, the switches and the fixed sequences) (step 20); R-1116 (step 41); R-1288 (step 50).
  - **For coherence:** R-0984 and its closing paragraph, R-1040, R-1249, R-1250, R-1268, R-1292 and R-1294 where they name the spares or the lowerings, `contracts.md` line 20, and `coverage.md`'s rows for the changed IDs.
- **On `origin/main`:** `reviews/step-55-review-33.md`, and INDEX's Decisions from "The thirty-second review's FJ2 (2026-12-02)" to "The thirty-third review's fix (2026-12-03)".
- **The PR body** at the head: "The thirty-third review's fix" section, the changed-IDs paragraph for this round, choices 326 to 336, "Open questions", "Answered" and "End-to-end result".

## What I checked and ran

- **CI on the head.** `7743813` is green: `ci` on push, run 46935729140, 18 of 18 check runs successful on head SHA `77438130600e…`. The round's text heads are green too: `cc00818` (run 46934122642) and `d6b02e0` (run 46934185450). No `pull_request` run exists for these heads; the PR body says so, and the last one, 46905758741 on `4c946cb`, is green.
- **The coverage checker,** run on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `db94975` to the head:
  - 5 requirements changed, each in `text` and `block`: R-0981, R-1116, R-1270, R-1271 and R-1288. 2 test obligations changed, in `text`: T-0311 and T-0319.
  - No ID is new or gone (1,623 entries either side), and `master_sha256` and `frame` didn't change.
  - That's exactly INDEX's entry "The thirty-third review's fix (2026-12-03)" and the PR body's changed-IDs paragraph for this round. `contracts.md` and `coverage.md` didn't change; `coverage.md`'s rows for the seven IDs hold only their openings, which didn't change, and `contracts.md` line 20's "no such comment reads as `0`" still holds (choice 336).
- **FK1(a), read literally.** R-0981 now says no row reads as `<n>` `0` "with no `xmin`, which differs from every `xmin`", and `C` is "or, when the read found no row, that lowest running xid itself"; R-1270's `open` has `if there's no row: conn.C = h0`, its state-table row and its several-servers paragraph say the same, and `changed` is unchanged, so a missing `xmin` against a present one counts as changed and none against none falls to `nx > conn.C`. The owner's decision is written in as decided.
- **FK1(a) as a procedure: sound.** A connection opened with no row keeps `C = H0`, the open's snapshot xmin. If its later read finds no row again but a write made the row since, that write wasn't visible to the open's snapshot, so its xid `Y` was running at the open or assigned after it, `Y ≥ H0` (on a standby too: an xid it hasn't seen is above everything it has seen end, and one it has seen, or gap-filled, and not seen end is in its running list). The later read sees the write, so `Y` is below that read's xmax, `N > Y ≥ H0 = C`. With a row at one read and none at the other, the `xmin` differs. `C = H0` is 64-bit, so wraparound doesn't touch it. The new branch only makes connections count as changed, so it misses nothing the old procedure caught. My probe A below shows it on both versions, primary and standby, for all three ways to remove the comment.
- **FK1(a)'s sweep: every read that can find no row.** I checked each against R-1270:
  - **The read at a failure** (`session`, and row B2's `XX000` in `on_error`) and **the end read** (`at_end`) all go through `changed`, the same statement as the read at open. Holds.
  - **The startup statement** is the first connection's read at open (R-1116, FK3), and with `check_schema = "off"` step 14's own query is that same statement. Holds.
  - **The pool's start read** sets only the last-read `<n>`; a removal is a lowering to `0`, which R-1270's read order now names. Holds.
  - **Behind PgBouncer and with one server** no connection reads for itself. Holds.
  - **A failed read isn't no row:** the statement's `(SELECT) AS o LEFT JOIN` always returns one row; every read in my probes, with `_morm` absent or present, returned exactly one. Holds.
  - **A comment not in morm's form** is a row with an `xmin`. Holds.
  - So the open was the only read that left a value undefined, and FK1(a) closes the missing-row case at every read without opening a new one. Its cost, spare (iii), is stated, but two of the texts that state it aren't exact (FL1, FL2).
- **FK2, read literally.** R-0981's spares and churn sentence, R-1271's "Churn" and R-1288 now say "still runs, or is prepared and not yet committed or rolled back". R-1288 adds the prepared transaction with no session and across restarts, `pg_prepared_xacts` to find it and `COMMIT PREPARED` or `ROLLBACK PREPARED` to end it, and its first cost states the crossing. R-0981's churn sentence gains the crossing clause. T-0311's long-transaction case runs again prepared. Fixed as recommended. R-1288's query `SELECT gid, prepared, owner, database FROM pg_prepared_xacts` runs on 17.11 and 18.6, on a standby too.
- **FK3, read literally.** R-1116's startup statement now reads, for the first connection in a pool that reaches several servers straight to Postgres, "the comment row's `xmin` and the snapshot's lowest running xid and next xid, the columns of step 14's one statement for every read of `<n>`", with `C` at that lowest running xid when there's no comment row, and the `check_schema = "off"` case. Fixed as recommended.
- **Requirement by requirement, for the changed IDs.** Apart from FL1 to FL3, I found no contradiction among R-0981, R-1270, R-1271, T-0311, T-0319's I-clauses, R-1116 and the README notices:
  - "Three spares" in R-0981, R-1270 and R-1271, "three costs" in R-1288, and each statement of spare (iii) agree in substance. Step 59's R-1040 and step 50's R-1249, R-1250, R-1268, R-1292 and R-1294 refer to "the xid horizon's spares" or "the transaction-id spares that notice states", so they needn't count them.
  - T-0311's new standby case drives FK1(a) on real Postgres, both removals, on a connection opened after an epoch's start, so only its read decides it. T-0319's world, I4's spare (iii) count, I8's new clause, switch 52 and the two new fixed sequences cover it in the simulation; the second sequence leaves one timing open (FL3).
  - The first fixed sequence holds whether the simulation counts the removal as a change made by hand or not: with switch 52 the connection's read finds its server unchanged at 0.9 s, which I8's new clause fails on its own.
- **Loud notices and "use this when" lines.** R-1288's new paragraph is loud. It has "When it's right", which now names a comment written and removed again, "How to proceed", with running the first migration first and not removing the comment by hand, and "What you give up". No opt-in call or setting is new in this range, so no "use this when" line is owed. FL1 corrects the condition the notice gives for spare (iii).
- **The PR body:**
  - It matches the text, the manifest and INDEX's entry: the round's section, its changed-IDs paragraph, "Open questions" ("None this round"), "Answered" and "End-to-end result", which names `7743813` and its push run.
  - **Choices 326 to 336** say what the text and `proofs.md` do. Choice 332's "T-0319's second new fixed sequence drives that case" holds only once FL3 fixes the replay time of its burnt xid.
  - **The body is 235,618 bytes,** under GitHub's 262,144.
- **The places the fix agent lists as left as they are** (`proofs.md`, "The sweep" and "The bounds, re-checked"), spot-checked:
  - **The read at a failure, the end read, the startup statement, the start read, PgBouncer and one server, a failed read, a comment not in morm's form:** each holds, as above.
  - **"A removal is a committed write" within `max + 1` per write** (choice 327): holds. A connection open with a row when it's removed finds no `xmin`, once.
  - **I3 unchanged:** holds.
  - **`contracts.md` and `coverage.md` unchanged** (choice 336): hold.
  - **"A read happens only at a session-class failure, outside a savepoint, or at the end of a transaction in which one returned as it is"** (spare (iii)'s cost): doesn't hold. Row B2's `XX000` reads and judges too (FL2).

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway clusters under the worktree's `.claude/scratch/`, TCP only, `TMPDIR` set to the scratch, `lc_messages = C`, `max_prepared_transactions = 5`, autovacuum off. Each version had a primary and a streaming hot standby (`pg_basebackup -R -X stream`). Every read is R-0981's one statement, printed `description|xmin|snapshot xmin|snapshot xmax`. Each later read is judged three ways: as written (`C = H0` with no row), "the gap" (`C` as for an `xmin` of `0`), and `C` at the open's next xid.

The probes wait for replay with `pg_current_wal_insert_lsn()`. A first run waited on `pg_current_wal_lsn()`: a transaction that only takes an xid commits asynchronously, so its commit record can sit unwritten for up to `wal_writer_delay`, and that run read the standby before the record was there. Both versions gave the same results, apart from xid values (18.6's first, 17.11's in brackets).

The setup in each database: `CREATE TYPE st AS ENUM ('a', 'b')`, `src (id int, txt text)` holding `(1, 'a')`, and `f(p int)` doing `DECLARE v st; BEGIN SELECT txt INTO v FROM src WHERE id = p; RETURN v::text`. A "migration" is one transaction: rename `st` to `_morm_retired_st`, rename its labels to `_morm_retired_0123456789abcdef_<label>`, create a new `st ('a', 'b')`, and set the `_morm` comment.

**A. FK1(a): no comment at the open, a migration, then a removal by hand.** For each removal, a fresh database, and sessions on the primary and on the standby open, read and call `f(1)` (`a`). Then the migration and the removal run on the primary, replayed, and each session reads again and calls `f(1)`.

| Removal | Open, primary and standby | Later read | As written | Gap | Open's next xid | The session's `f(1)`; a new session's |
|---|---|---|---|---|---|---|
| `DROP SCHEMA _morm` | `\|\|754\|754` [`\|\|740\|740`] | `\|\|756\|756` [`\|\|742\|742`] | changed | unchanged | changed | `22P02` `invalid input value for enum _morm_retired_st: "a"`; `a` |
| `COMMENT ON SCHEMA _morm IS NULL` | `\|\|759\|759` [`745`] | `\|\|761\|761` [`747`] | changed | unchanged | changed | the same |
| `COMMENT ON SCHEMA _morm IS ''` | `\|\|764\|764` [`750`] | `\|\|766\|766` [`752`] | changed | unchanged | changed | the same |

The standby rows match the primary's in every case. So FK1(a) catches the case, and the gap misses it. An empty comment removes the row too, and FK1(a) catches that the same way.

**B. Spare (iii)'s trigger.** A database with no `_morm` comment.
- A takes 768 and B takes 769 [754, 755], both left open. Then A commits, after B began, and B keeps running. Sessions open on the primary and the standby: `||769|769` [`||755|755`] on both, so `H0` = 769.
  - 0.3 s later, with nothing else run, both read `||769|769`: **unchanged** all three ways.
  - After B commits, both read `||770|770` [`756`]: changed as written.
- Sessions opened with no transaction running read `H0` = next xid, 770 [756]:
  - With nothing ended since, they read unchanged.
  - After one `txid_current()` in another database, the primary reads `771` [`757`] and the standby the same: changed as written.

So the spare starts when a transaction with an xid at or above `H0` ends, in any database, exactly as R-0981 says. A transaction below `H0` that ended after the oldest running one began doesn't start it (FL1).

**C. Writers that take their xids before a standby's open, and a burnt xid (T-0319's second new sequence).** A database with no comment. M and R take xids and stay open, and a third xid is burnt (`SELECT txid_current()`, committed). Then a session opens on the standby. After that, M creates `_morm` with its comment and commits, R drops `_morm` and commits, and the standby replays both.

| | Standby open | Later read | As written | Gap | Open's next xid |
|---|---|---|---|---|---|
| burnt xid's end replayed before the open: M 807, R 808, burnt 809 [759, 760, 761] | `\|\|807\|810` [`\|\|759\|762`] | `\|\|810\|810` [`\|\|762\|762`] | changed | unchanged | **unchanged** |
| replay paused (`pg_wal_replay_pause()`) from before M took its xid to after the open: M 813, R 814, burnt 815 [764, 765, 766] | `\|\|813\|813` [`\|\|764\|764`] | `\|\|816\|816` [`\|\|767\|767`] | changed | unchanged | **changed** |

So `C` at the open's next xid is told apart from `C = H0` only when the standby has replayed the burnt xid's end before the open (FL3).

**Not run:**
- PgBouncer: nothing in this range reads `<n>` per connection behind it.
- Postgres 15 and 16.
- A coded model of my own. The findings rest on the procedure's text and the probes above.

## Findings

### FL1. Minor. R-1288 (loud): spare (iii)'s trigger is stated wrongly, and says nothing when no transaction runs at the open

- **Where:** R-1288 (step 50): "And while a database has no `_morm` comment, … every connection opened on a server counts as changed at its first such read once any transaction with a transaction id, in any database on that server, has ended there **since the oldest one running at its open began**, which on a busy server is at once".
- **What's wrong:**
  - **The condition in the procedure** (R-0981, R-1270's `changed`, R-1271's "Churn") is that a transaction with an xid at or above the open's lowest running xid, `H0`, has ended: the later read's next xid passes `C = H0`.
  - **The notice's condition is a different one:** that any transaction ended after the oldest running one began. A transaction with an xid below that oldest one, which ended after it began and before the open, meets the notice's condition. It doesn't start the spare.
  - **When no transaction runs at the open,** "the oldest one running at its open" doesn't exist, so the notice gives no condition. `H0` is then the next xid, as the notice's own sentence before it says ("or the next one if none is").
  - The notice is where users learn the cost, so its condition should be the procedure's.
- **Evidence:** probe B on 17.11 and 18.6, primary and standby. A (768) commits after B (769) began, then a session opens with B running: `H0` = 769, and its later read is `||769|769`, unchanged, though the notice's condition is met. It turns changed only when B, at `H0`, ends. With nothing running at the open, the trigger is the next xid's transaction, or any later one, ending.
- **Fix:** no owner choice is needed; this states the decided procedure. In R-1288, replace "has ended there since the oldest one running at its open began" with "at or above that horizon has ended there, the oldest transaction id still running at its open, or the next one if none was". The rest of the sentence stays as it is.

### FL2. Minor. R-0981's churn sentence, R-1271's "Churn" and `proofs.md`: spares (ii) and (iii) are said to cost replacements only at session-class failures and closes at a transaction's end, but row B2's `XX000` also judges `old` and discards a connection a spare makes changed

- **Where:**
  - **R-0981's churn sentence** (step 14): spare (ii) connections are "replaced at each session-class failure whose read is on such a connection and closed at each transaction's end that reads on one, … bounded by those failures, not by `max + 1`". Spare (iii) connections are "replaced or closed as above, bounded by those failures, not by `max + 1`".
  - **R-1271's "Churn"** (step 20): for each of spares (ii) and (iii), "one replacement at each session-class failure whose read is on such a connection, and one close at each transaction's end that reads on one, bounded by those failures".
  - **`proofs.md`,** "Its cost, spare (iii)": "A read happens only at a session-class failure, outside a savepoint, or at the end of a transaction in which one returned as it is, so that's one replacement or close per such failure".
- **What's wrong:**
  - **R-1270's procedure judges `old` on one more path.** Row B2 is a statement-class `XX000` inside a transaction: a cached statement whose type was dropped. Its `on_error` runs `mv = read(conn)`, which sets `call.n`, `call.xmin` and `call.next`. Then `if !pooled and err is XX000 and old(conn): discard(conn); expect_confirm(call, Replace)`, as R-1270's paragraph on reads lists ("on a session-class failure outside a savepoint or row B2's `XX000`").
  - **So a spare makes it discard.** On a connection that spare (ii) or (iii) makes count as changed, `old` is true, so that connection is discarded. Its next attempt opens a new connection, which a spare can make changed again. The confirming run then requests *replace*, not *clear*.
  - **That's not a session-class failure or an end read,** so the bound "by those failures" leaves these discards out. They're bounded by stale statements, cached statements failing with `XX000` after a type is dropped, which a schema change causes and a client can't. So the stated totals are short by one term, and nothing is unbounded.
  - Spare (ii) has had this omission since `db94975`. This round copies it into spare (iii) and writes it into `proofs.md`'s cost argument.
  - T-0319's I4 counts spares "each at a read on it", which covers the B2 path, so only the text is affected, not the simulation.
- **Evidence:** R-1270's `on_error` (`if pooled or err is XX000: mv = read(conn)` … `if !pooled and err is XX000 and old(conn): discard(conn)`), `read`'s definition (it sets `call.n`, `call.xmin` and `call.next` on every read in such a pool), `old`'s `changed(conn, call.n, call.xmin, call.next)`, against the three sentences quoted.
- **Fix:** no owner choice is needed; this words the decided procedure's cost.
  - **R-0981 and R-1271:** for spares (ii) and (iii), "at each session-class failure, or row B2's `XX000`, whose read is on such a connection", and "bounded by those failures and stale statements" (or "by those failures, and by stale statements for row B2").
  - **`proofs.md`:** correct the cost sentence the same way.
  - R-1288's notice speaks of errors "your data causes", which a B2 `XX000` isn't, so it can stay as it is, or add "and a stale statement inside a transaction" if the fix prefers the notice to list it.

### FL3. Minor. T-0319 (step 20): the second new fixed sequence doesn't say when the burnt xid's end reaches the second server, and its claim and its purpose depend on it

- **Where:** T-0319's fixed sequences: "And the same with the migration and the removal taking their xids at 0.05 s and 0.06 s, an xid burnt at 0.07 s, and both committing after the replacement's open, at 0.12 s and 0.13 s: its later read's next xid is its open's next xid, above its `C`, so it's old and replaced". "The same" carries the first sequence's replay times: the migration and the removal are "replayed on the first server at once and on the second at 0.85 s and 0.86 s". The replacement opens at 0.1 s on the second server. Choice 332: "`C` at the open's next xid … is the model's `FK1_OPT=n0` alone …; T-0319's second new fixed sequence drives that case".
- **What's wrong:**
  - **The claim needs the burnt xid's end on the second server before 0.1 s.** "Its later read's next xid is its open's next xid" holds only if the second server has replayed the burnt xid's end before the replacement opens there. Then that server's snapshot at the open has next xid one past the burnt xid, with the migration's and the removal's xids running below it, so `H0` is the migration's xid. Its later read, after both commits replay, has the same next xid. That's the case that tells `C = H0` from `C` at the open's next xid.
  - **The text doesn't say so.** If the burnt xid's end replays on the second server later, as the migration's and the removal's do, the open's next xid is at or below the migration's xid, and both horizons catch the write. The sequence then doesn't drive the case choice 332 says it drives, and its stated "its later read's next xid is its open's next xid" is false.
  - A builder writing the sequence from the text has to guess this replay time.
- **Evidence:** probe C on 17.11 and 18.6. With the burnt xid's end replayed before the standby's open, the open reads `||807|810`, and the later read `||810|810` is unchanged by `C` at the open's next xid. With replay paused until after the open, the open reads `||813|813`, and the later read `||816|816` is changed both ways.
- **Fix:** no owner choice is needed. In T-0319's second new sequence, say "an xid burnt at 0.07 s, its end replayed on both servers at once". Its later read's next xid is then its open's next xid, one past the burnt xid, as the sequence says. The PR body's choice 332 needs no change once the sequence says it.

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | FL1, FL2, FL3 |

None of the findings needs an owner choice.

- **FK1 to FK3 are fixed as decided and recommended.**
  - **FK1(a)** is written in as the owner chose. It's sound as a procedure: a write that made the row after an open that found none has an xid at or above `C = H0`, and any later read that sees it has a next xid above that. It closes the missing-row case at every read that can find no row and opens no new one. Probe A shows it on 17.11 and 18.6, primary and standby, for `DROP SCHEMA`, `COMMENT … IS NULL` and `COMMENT … IS ''`.
  - **FK2** and **FK3** say what the review recommended.
- **What's left is wording:**
  - **FL1:** R-1288 states spare (iii)'s trigger as a different condition from the procedure's (probe B).
  - **FL2:** the spares' churn bounds leave out row B2's `XX000`, which also judges `old`.
  - **FL3:** T-0319's second new fixed sequence needs the burnt xid's replay time to drive the case it's there for (probe C).
- **The checks agree:**
  - The changed IDs, R-0981, R-1270, T-0311, R-1271, T-0319, R-1116 and R-1288, match INDEX's entry and the PR body exactly, with no change to `contracts.md` or `coverage.md`.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `7743813`, 18 of 18 jobs on push.
  - The PR body matches the text, choices 326 to 336 included, apart from choice 332's dependence on FL3.

**PR #3 isn't ready for the owner yet,** but only by a short wording fix of FL1 to FL3 in steps 14, 20 and 50 and `proofs.md`, followed by a check of the edits, the checker and CI.
