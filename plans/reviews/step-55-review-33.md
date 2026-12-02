# Step 55 independent review, thirty-third round

PR #3 (`step-55-enum-proofs`), head `db94975`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 9066409 origin/step-55-enum-proofs`, thirteen commits: the thirty-second review's fix of FJ1 and FJ2(b) (`a678fc0` to `74ff319`), the owner's option (c) on the read at open's leftovers (`f150958` to `2d012b6`), the `<n>`-returns probes (`d4e23d9`), and the `xmin` compare with an xid horizon (`d8e0263` to `db94975`). I reviewed the three design changes as procedures, not only as wording, and checked that nothing earlier regressed on the paths they touch.

## What I read

- **On the PR branch:**
  - `rules.md`; `proofs.md`'s sections "The thirty-second review's fix", "The last round's model, carried on, with FJ2(b) put in", "The read at open's leftovers, option (c)", "The `<n>`-returns case, option (b)" and "The owner's option (b) on xid wraparound".
  - **Every changed ID in full:** R-0981, R-0982, R-1270 (state table, the seven things with no lock, the whole procedure, "A pool that reaches several servers") and T-0311 (step 14); R-0984, R-1271 and T-0319 (step 20); R-1116 (step 41); R-1249, R-1250, R-1268, R-1288, R-1292 and R-1294 (step 50); R-1040 (step 59).
  - **For coherence:** R-0718 and its rows, R-1245's rows, R-1234 (step 41), R-1244 (step 12), `contracts.md` line 20.
- **On `origin/main`:** `reviews/step-55-review-32.md`, and INDEX's Decisions from "The EZ fix round's five open questions (2026-11-25)" to "xid wraparound, written in (2026-12-02)".
- **The PR body** at the head: the xid horizon section, the `<n>`-returns section, the changed-IDs paragraphs, choices 288 to 325, "Open questions", "Answered" and "End-to-end result".

## What I checked and ran

- **CI on the head.** `db94975` is green: `ci` on push (run 46930334502), 18 of 18 check runs successful on head SHA `db94975919ce…`. No `pull_request` run exists for this head; the PR body says so ("green on it on push"), and the last pull-request run, 46905758741 on `4c946cb`, is green too. `db94975` changes only `proofs.md`.
- **The coverage checker,** run on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `9066409` to the head:
  - 13 requirements changed, each in `text` and `block`: R-0981, R-0982, R-0984, R-1040, R-1116, R-1249, R-1250, R-1268, R-1270, R-1271, R-1288, R-1292 and R-1294. 2 test obligations changed, in `text`: T-0311 and T-0319.
  - No ID is new or gone (1,294 and 329 either side), no `line` moved, and `master_sha256` and `frame` didn't change.
  - That's exactly the union of INDEX's three entries "The thirty-second review's fix", "The read at open's leftovers, written in" and "xid wraparound, written in", and of the PR body's three changed-IDs paragraphs for these rounds. `contracts.md` and `coverage.md` didn't change, and nothing in them needed to: `contracts.md` line 20 still holds the comment's form and "no such comment reads as `0`", and the per-connection words are R-1270's state.
- **FJ1, read literally.** R-0984's closing paragraph is now the general rule: stale sessions are taken for that text "only on a connection that isn't old: one opened between the start of the epoch in force and the change reaching that connection's server, until that epoch ends or a migration the pool learns lets the next session-class failure start a new one", with the savepoint, overlapping-read, held-connection and hand-made cases, the several-server case "only where no read of `<n>` on it exists … and then only until that transaction ends", and refused connections. The "never" is gone, and each case R-0981 and R-1271 state is in it. Its several-server clause matches option (c). Fixed.
- **FJ2, as the owner decided.** FJ2(b) is written in, then refined by option (c) and the xid horizon, each an owner decision recorded in INDEX:
  - Where a read on the connection exists, R-0981's read after the replay finds the connection's server changed, so it's old whatever the pool learned, and R-1271 says "the bounds above hold from `t0` there". I re-derived that from the procedure: `old` returns true when `call.n` is some and `changed` holds, with the epoch not suspended, and the failure needs the replay.
  - Where none exists (inside a savepoint, a held connection in the app's transaction, a failed read), the error returns as it is until that transaction ends, and only while the epoch in force lasts. That epoch started before the connection opened, or the connection would be old by its open time, and the connection opened before the replay, so it ends within `W` of the replay. R-0981, R-1271's fourth case, I8, R-1040, R-1292 and R-1288 each say this, with the held connection's "until a read outside the app's transaction or its release". The owner's option (c) decision chose this ("R-1292's savepoint time gains 'or until that transaction ends'").
  - The review's trace (`W` = 60 s, commit 0, C replays 0.1, the pool learns at 20, B replays 30): the connection opened on B at 25 reads (5, `xmin` of 5's row, `C`) at open, and its failure at 31 reads 6, so it's old and replaced, or discarded inside a transaction. Inside a savepoint at 31 it returns as it is and is marked; the transaction's end reads 6 and closes it. Nothing returns as it is past that transaction's end or 80.
- **Design change 1, the read at open (FJ2(b)).** Its own statement, no ticket, applied to nothing, a failed read failing the open: it can't race the read order, move the last-read `<n>` or start an epoch. A replacement's failed open suspends its epoch as before. I traced it through rows A2 to A4 and B3, B4, a held connection, overlapping reads, a lowering (the pool keeps its higher `<n>`; the connection's own server decides) and refused connections, and found no case it opens that the later changes don't state.
- **Design change 2, option (c).** `old` with `call.n`, the end read's mark, `at_end`:
  - The mark is set only with no `<n>` on the connection, not held, epoch not suspended, and `at_end` runs with no lock on a connection no other call holds, so it touches no pool state, as the seven-things list says.
  - Two reads in one call (the gate's read on row A1's path, or a confirming run's request, then R-0981's read): the first always comes after the session-class failure, so if the second fails, the first's `call.n` still reflects the server after the failure. That's sound, though the text's "when it fails, the open time alone decides" reads more strictly than the code; not raised.
  - The churn bound by a write: each connection open on a server when a committed write of its comment becomes visible there is replaced or closed at most once, so `max + 1` per write, and in a span `max + 1` plus `max + 1` per write in it. I re-derived it; the bound holds.
- **Design change 3, the `xmin` compare with the horizon `C`.**
  - **Sound, as a procedure.** A later row version not visible to the open's snapshot was written by an xid `Y` that was running at the open or assigned after it, so `Y ≥ H0`, the snapshot's xmin: every xid below a snapshot's xmin has ended. That holds on a standby too, because a standby counts every xid it has seen assigned, gaps filled, and not seen end as running, and its xmax is one past the latest it has seen end. A subtransaction's xid is above its parent's. With the same 32 bits, `Y ≥ C`; visible to the later read, `Y` is below that read's xmax, so `N > C`. The snapshot's xmax is `latestCompletedXid + 1`, not the counter, but the argument needs only that `Y` is below it. I found no way for a written row to look unchanged.
  - **Its spares** are as stated: (i) at each crossing of an alias of the comment's `xmin`; (ii) while an xid below the comment's last write, or below the alias since, is still running, `C` is below the open's `N`. Both only make connections count as changed; (ii)'s churn is one replacement or close per read on such a connection while it lasts, bounded by session-class failures, and a *replace* request a `42804` makes on such a connection passes R-0982's gate like any other, inside "Churn"'s `4 × max + 4`.
  - **It opens one case and leaves one cost unsaid:** FK1 (no row at the open) and FK2 (a prepared transaction, and the crossing in the loud notice).
- **Requirement by requirement, for the changed IDs.** Apart from FK1 to FK3, I found no contradiction among R-0718, R-0981, R-0982, R-0984, R-1116, R-1040, R-1245's rows, R-1270's procedure and state table, R-1271's guarantees, "Churn", "Size" and "Memory", T-0319's I1 to I9 and the README notices R-1249, R-1250, R-1268, R-1288, R-1292 and R-1294. "Three words per connection" (R-1270, R-0981, R-1271, R-1288) and "two more" (the PR body) agree. T-0311's standby cases (the read at open, the end read, `servers = "one"`, no xid assigned, the lowering and back, the long-transaction spare and the wraparound case) drive each changed path; the wraparound case needs throwaway clusters of its own in the `standby` job, which R-1244 doesn't forbid. T-0319's switches 47 to 51 and its fixed sequences cover each design change.
- **Loud notices and "use this when" lines.** R-1288's new paragraph is loud and has "When it's right", "How to proceed" and "What you give up"; R-1292's sentences point to it. No opt-in call or setting is new in this range, so no "use this when" line is owed. FK2 asks for two clauses in R-1288.
- **The PR body:**
  - **It matches the text, the manifest and INDEX's entries:** the xid horizon section, the `<n>`-returns section, the three changed-IDs paragraphs, choices 288 to 325, "Open questions" ("None this round"), "Answered" and "End-to-end result", which names `db94975` and its push run.
  - **Choices 288 to 325** say what the text and `proofs.md` do. Choice 316's "Its left join keeps the bounds when there's no row" is so, but nothing defines `C` then (FK1). Choice 323's "How to proceed" is FK2's. Choice 324 (R-1292 and `contracts.md` unchanged this round) holds.
  - **The body is 224,967 bytes,** under GitHub's 262,144.
- **The places the fix agents list as left as they are,** spot-checked:
  - **PgBouncer and single-server pools** (FJ2(b)'s "What else the read at open changes"): no read at open, nothing changes; holds, as R-1270's `open` runs only with `several`.
  - **Refused connections** (R-0981, R-1271, I8): the read is part of the open, so a refused open makes none; holds.
  - **R-1292 and `contracts.md` unchanged by the xid round** (choice 324): hold.
  - **R-1012 and R-1234 unchanged:** hold for the comment's form; R-1116 is where the startup statement's columns belong (FK3).
  - **"No vacuum, freeze or `VACUUM FULL` changes" the `xmin`** (`proofs.md`'s `<n>`-returns probes): not re-run; my wraparound probe below froze every database three times and the comment row kept its raw `xmin` through each.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway clusters under the worktree's `.claude/scratch/`, Unix sockets under `~/.claude/scratch/`, `TMPDIR` set to the scratch, `lc_messages = C`. Probes 1 to 4 on a primary and a streaming hot standby (`pg_basebackup -R -X stream`), probe 5 on a primary alone. Every read below is R-0981's one statement, printed as `description|xmin|snapshot xmin|snapshot xmax`. Both versions gave the same results, apart from xid values (18.6's first, 17.11's in brackets).

The setup in each database: `CREATE TYPE st AS ENUM ('a', 'b')`, `src (id int, txt text)` holding `(1, 'a')`, and `f(p int)` doing `DECLARE v st; BEGIN SELECT txt INTO v FROM src WHERE id = p; RETURN v::text`. A "migration" is one transaction: rename `st` to `_morm_retired_st`, rename each label to `_morm_retired_0123456789abcdef_<label>`, create a new `st ('a', 'b')`, and set the `_morm` comment.

**1. No `_morm` comment at the open (FK1).** A session opens and reads, calls `f(1)`; a migration creates `_morm` with `n=1`; then `DROP SCHEMA _morm` takes the database back to no comment; the same session reads again and calls `f(1)`.

| | 18.6 | 17.11 |
|---|---|---|
| primary, the session's read at open | `\|\|753\|753` | `\|\|739\|739` |
| after the migration | `morm statement generation 1\|753\|754\|754` | `…\|739\|740\|740` |
| after the removal | `\|\|755\|755` | `\|\|741\|741` |
| the same session (same pid): its later read | `\|\|755\|755`: no `<n>`, no `xmin`, as at its open | `\|\|741\|741` |
| its `f(1)` | `22P02` `invalid input value for enum _morm_retired_st: "a"` | the same |
| a new session's `f(1)` | answers `a` | answers `a` |
| standby session, opened before the migration's replay: open, later | `\|\|756\|756`, `\|\|758\|758`, then the same `22P02` | `\|\|742\|742`, `\|\|744\|744`, the same |

**2. A prepared transaction across the comment's write (FK2).** `max_prepared_transactions = 5`; `BEGIN; INSERT …; PREPARE TRANSACTION 'held'` (xid 760 [746]); then the comment set again (`xmin` 761 [747]).

| | 18.6 | 17.11 |
|---|---|---|
| a session opened after the write, primary | `…\|761\|760\|762`: `C` = 761, below its open's next xid 762 | `…\|747\|746\|748` |
| the same on the standby | `…\|761\|760\|762` | `…\|747\|746\|748` |
| 2 s later, with `idle_in_transaction_session_timeout = 1s` set and no session from that transaction left | `…\|761\|760\|762`, `pg_prepared_xacts` still 1 | the same |
| after `COMMIT PREPARED 'held'`, primary and standby | `…\|761\|762\|762`: no spare | `…\|747\|748\|748` |

**3. No xid assigned.** A hundred reads on the standby and a hundred on the primary left the primary's next xid at 762 [748].

**4. Xid wraparound (the horizon).** One cluster, `autovacuum = off`; `pg_resetwal -x 0x100000` before the first start; databases `w1` and `w2` each wrote their comment `n=2` at `xmin` 1048590 and 1048609 (the same on both versions); then every database frozen (`template0` included) and the counter moved by `pg_resetwal -x 0x55500000`, `-x 0xAAA00000` and `-e 1 -x 0x100000`, freezing between hops, to next xid 4296015872 (2^32 + 1048576). `w1`'s comment row read `…|1048590|…` after the wrap, its raw `xmin` kept through three freezes. Then xids burnt to one below 2^32 + the database's `xmin`; a session opened and called `f(1)` (answers `a`); a lowering to `n=1` took the next xid and a migration back to `n=2` took 2^32 + that `xmin`:

| | 18.6 | 17.11 |
|---|---|---|
| primary `w1`: open | `2\|1048590\|4296015885\|4296015885`, `C` = 4296015886 | the same |
| lowering, migration back | xids 4296015885, 4296015886 | the same |
| later read, same pid | `2\|1048590\|4296015887\|4296015887`: the `<n>` and `xmin` it opened under, next xid above `C` | the same |
| its `f(1)` | `22P02` naming `_morm_retired_st`; a new session answers | the same |
| standby `w2` (built after the wrap): open | `2\|1048609\|4296015894\|4296015894`, lagging the primary's 4296015904; `C` = 4296015905 | `…\|4296015898\|…`, `C` = 4296015905 |
| migration back's xid; later read | 4296015905; `2\|1048609\|4296015906\|4296015906`: same pair, next xid above `C` | the same |
| its `f(1)` | the same `22P02`; a new session answers | the same |

**5. No row at the open, the row made and removed by transactions that took their xids before it (FK1's option).** `_morm` with no comment. T1 and T2 each take an xid and stay open (753, 754 [739, 740]); T3 takes 755 [741] and commits. A session opens: `||753|756` [`||739|742`]. T1 sets the comment and commits (another session reads `morm statement generation 1|753|754|756`); T2 removes it and commits. The session's later read: `||756|756` [`||742|742`]. Its next xid equals its open's, so a `C` taken from the open's next xid misses the write, while one taken from the open's lowest running xid, 753 [739], catches it.

So the horizon catches a migration back whose write reuses the 32-bit `xmin` a connection opened under, on a primary and on a standby whose open lagged the primary, exactly as R-0981's soundness sentence says; and where the comment is absent at the open and absent again later, nothing the statement reads differs.

**Not run:**
- PgBouncer: nothing in this range reads `<n>` per connection behind it.
- Postgres 15 and 16.
- A coded model of my own. The findings rest on the procedure's text and the probes above.

## Findings

### FK1. Should fix. R-0981, R-1270 (`open`, `changed`), R-1271's fourth case, I8 and R-1288: with no comment row at the open, `C` is undefined and a removal of the comment returns the connection's server to what it opened under, unseen

- **Where:**
  - **R-0981** (step 14): "no row reads as `<n>` `0` with no `xmin`"; "The connection keeps the `<n>` and the `xmin` it opened under and `C`, the first full xid at or after that lowest running xid whose low 32 bits are that `xmin`"; "Every committed write of the comment gives a new `xmin`, so a lowering and a migration back or a restore that bring `<n>` back to the value a connection opened under, and the same text set again, count as changes".
  - **R-1270:** `open`'s `conn.C = h0 + ((conn.xmin - h0) mod 2^32)`, and `changed`'s `n != conn.n or x != conn.xmin or nx > conn.C`; the state table's "the comment row's `xmin` its read at open found".
  - **R-1271's fourth case** and **I8's new clause** ("no read on a connection … finds its server unchanged when its server's comment was written since it opened").
  - **R-1288** (loud): "Every migration, lowering or comment set by hand writes that row again, so one that brings `<n>` back to the value a connection opened under counts as a change".
  - **`contracts.md` line 20:** "a database with no `_morm` or no such comment reads as `0`", and R-1270's list of lowerings: "a database dropped and created again, which reads `0`, or a comment set by hand".
- **What's wrong:**
  - **`C` has no value when there's no row.** The open reads no `xmin` (probe 1, `||753|753`), and `C` is defined only from one. A builder has to guess: an `xmin` of `0`, say, gives `C` at the next multiple of 2^32 at or after `H0`, which the next xid doesn't pass for up to 2^32 xids.
  - **A lowering to no comment writes no row; it deletes one.** A connection opened while its database has no `_morm` comment, before the first migration or after one was removed, then a migration writes the comment, then the comment or the schema is removed again (`COMMENT ON SCHEMA _morm IS NULL` or `DROP SCHEMA _morm` by hand, both "a comment set by hand" lowering `<n>` to `0`). The connection's read then finds no `<n>` and no `xmin`, as at its open. `<n>` and `xmin` compare equal, so the server looks unchanged unless `C`, which nothing defines here, happens to catch it. Probe 1: the same backend holds code compiled before the migration and fails with the `22P02` holding `_morm_retired_`, on the primary and on a standby.
  - **What follows.** Straight to Postgres in a pool that reaches several servers, such a connection opened since `T` isn't old: row A3 or B4 returns the stale session's error as it is, `.retry(n)` included, until the epoch in force ends, and the lowering, which `<n>` only rising ignores, starts no new one. That's the `<n>`-returns case the owner's decision closed ("The `<n>`-returns case is closed and no longer stated"), open again for the value "no comment", and stated nowhere. It's bounded by the epoch, within `stale_cooldown` of the removal, as a change made by hand is, but R-0981, R-1271, I8 and R-1288 say it can't happen.
  - **How likely.** It needs a connection opened while the database has no `_morm` comment, so before its first migration, or after the comment was removed by hand, and the comment removed again later while that connection lives. Rare, but a stated guarantee fails, and the procedure leaves a value undefined.
- **Evidence:** probe 1 on 17.11 and 18.6, primary and standby, and probe 5 for the option's horizon; R-1270's `open` and `changed`; `contracts.md` line 20.
- **Fix:** options; recommendation (a).
  - **(a) With no row at the open, `C` is the open's lowest running xid, `H0`.** Then a later read whose next xid is above `H0` counts the server changed. It's sound by R-0981's own argument: to get from no row back to no row, some write created the row after the open, so its xid is at or above `H0`, and it committed before the later read, so that read's next xid is above it. In probe 1 that's 755 > 753 [741 > 739] on the primary and 758 > 756 [744 > 742] on the standby. Not the open's next xid: a write that took its xid before the open and committed after it can sit below that, and the later read's next xid needn't pass it, as probe 5 shows (`||753|756`, then `||756|756`). Its cost is a spare only while a database has no `_morm` comment: every connection opened then counts as changed at its first read once any xid at or above its `H0` has ended. Before a database's first migration there are no migrations' stale sessions to repair, and session-class failures are a client's data or hand-made changes, so that's one replacement or close per such failure on such a connection, as spare (ii). Text: R-0981's sentence on `C` and its spares, R-1270's `open` (`if no row: conn.C = h0`), its state-table row and its several-servers paragraph, R-1271's "Churn" and fourth case, I4's spares, R-1288's spares paragraph; T-0311 adds the removal (probe 1's sequence) to its standby case, and T-0319's world a comment removed and set again, with I8's clause covering it.
  - **(b) State it,** as a change made by hand is: in R-0981, R-1271, I8 and loudly R-1288, "a connection opened while its database had no `_morm` comment finds its server unchanged after the comment is removed again, so it's old only in an epoch started after it opened, within `stale_cooldown` of the removal". The owner's decision on the `<n>`-returns case says such a case goes back to the owner, never kept as stated.
  - **I recommend (a):** it closes the case within the owner's chosen design at a cost that exists only before the first migration. It adds a spare, so it's the owner's to approve.

### FK2. Minor. R-1288 (loud), R-0981, R-1271: spare (ii)'s "transaction still running" misses a prepared transaction, which `idle_in_transaction_session_timeout` doesn't end and a restart keeps; and R-1288 leaves out the crossing case R-0981 states

- **Where:**
  - **R-1288,** step 50: "And while a transaction that took its transaction id before the comment's last write is still running on a server, … every connection opened there counts as changed at its first such read …, so a long transaction or a session left idle in a transaction with a transaction id can bring back, for its length, the churn this read otherwise removes. … **How to proceed:** if those errors are frequent, keep long transactions and sessions idle in a transaction off the servers such a pool reaches, or end them, for example with `idle_in_transaction_session_timeout`."
  - **R-0981** and **R-1271's "Churn":** "while a transaction that took its xid before the comment's last write, or before the last xid since with that `xmin`'s 32 bits, still runs on its server".
- **What's wrong:**
  - **A prepared transaction holds the spare with no session.** A transaction prepared with `PREPARE TRANSACTION` keeps its xid in every snapshot's running list until `COMMIT PREPARED` or `ROLLBACK PREPARED`, with no session, across restarts, and on standbys. Probe 2: every session opened after the comment's write, on the primary and the standby, had `C` below its open's next xid, still so with `idle_in_transaction_session_timeout = 1s` and no session left, and not after `COMMIT PREPARED`. A prepared transaction forgotten by a transaction manager (`max_prepared_transactions` above `0`) brings spare (ii)'s churn back with no end. R-1288's "How to proceed" names a timeout that doesn't reach it, and no text names the case. Whether "a transaction … still running" covers it is unclear to a reader.
  - **R-1288 states spare (i) as once per connection per 2^32 xids, and spare (ii) by the comment's last write only.** R-0981 and R-1271 add "or before the last xid since with that `xmin`'s 32 bits" (choice 318): a transaction running across a crossing makes every connection opened after the crossing, while it runs, count as changed at its first read, replacements included, as spare (ii) does, not once. The loud notice is where users read the cost, and it says less than the requirement.
- **Evidence:** probe 2 on 17.11 and 18.6, primary and standby; R-0981 and R-1271's wording against R-1288's.
- **Fix:** no owner choice is needed; this states the decided procedure.
  - **R-0981 and R-1271's "Churn":** "still runs, or is prepared and not yet committed or rolled back, on its server".
  - **R-1288:** after "with a transaction id", add "or a prepared transaction left uncommitted, which lasts with no session and across restarts until `COMMIT PREPARED` or `ROLLBACK PREPARED`"; in "How to proceed", add "and resolve prepared transactions left in `pg_prepared_xacts`"; and in the first cost, "about once per 4.3 billion transaction ids … once, and for as long as a transaction that began before that point still runs, every connection opened there counts as changed at its first such read, as below".
  - **T-0311's** long-transaction case can use a prepared transaction for one of its runs, with `COMMIT PREPARED` as its end.

### FK3. Minor. R-1116 (step 41): the startup statement's columns for the first connection's read at open aren't stated

- **Where:** R-1116 says the startup statement "also reads the statement generation from the `_morm` schema's comment in `pg_description`, for step 14's pool's last-read `<n>` and, behind a pooler with the caches on, its marker", and this range adds that later connections cost "step 14's read at open, one catalog query of the `_morm` comment, its row's `xmin` and its snapshot's xid range". R-0981 says the read at open on the pool's first connection "is the start read step 41 folds into its startup statement", with "its columns folded into step 41's startup statement".
- **What's wrong:** R-1116 is what step 41 builds the startup statement from, and it says that statement reads the comment only. In a pool that reaches several servers straight to Postgres, the first connection's three words need the comment row's `xmin` and the snapshot's lowest running xid from the same statement; without them that connection has no `C` and no `xmin`, and its server's later writes can't be seen. R-0981 has the rule; R-1116, changed in this range for the read at open's cost, doesn't carry it.
- **Evidence:** R-1116's text at the head; R-0981's "Old connection" bullet.
- **Fix:** no owner choice is needed. In R-1116, after "its marker": "and, in a pool that reaches several servers straight to Postgres, step 14's read at open for that first connection: the comment row's `xmin` and the snapshot's lowest running xid and next xid, R-0981's columns, from which step 14 keeps that connection's `<n>`, `xmin` and `C`".

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | FK1 |
| Minor | FK2, FK3 |

FK1 has two options, with (a) recommended; (a) adds a spare, so it's the owner's choice. FK2 and FK3 need no owner choice.

- **FJ1 and FJ2 are fixed as the owner decided:** R-0984's clause is the general rule with every case R-0981 and R-1271 state; FJ2 went through (b), (c) and the xid horizon, and every time after a migration holds from the commit where a read on the connection exists, and within `stale_cooldown` of the standby's replay, until that transaction ends, where none does, as the owner's option (c) chose.
- **The three design changes are sound as procedures,** and I re-derived their bounds: the read at open can't race the read order; option (c)'s end read touches no pool state; the horizon's soundness holds on a primary and a standby, which probe 4 shows across a real wraparound on both versions. Two things are left:
  - **FK1:** with no comment row at the open, `C` is undefined, and a removal of the comment brings a connection's server back to what it opened under, unseen (probe 1).
  - **FK2:** a prepared transaction holds spare (ii) with no session and no timeout that ends it (probe 2), and R-1288 leaves out the crossing case.
  - **FK3:** R-1116 doesn't say the startup statement reads R-0981's extra columns for the first connection.
- **The checks agree:**
  - The changed IDs match INDEX's three entries exactly: R-0981, R-0982, R-1270, T-0311, R-0984, R-1271, T-0319, R-1116, R-1249, R-1250, R-1268, R-1288, R-1292, R-1294 and R-1040, with no change to `contracts.md` or `coverage.md`.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `db94975`, 18 of 18 jobs on push.
  - The PR body matches the text, choices 288 to 325 included, apart from what FK1 and FK2 change.

**PR #3 isn't ready for the owner yet.** FK1 needs the owner's choice, then FK1 to FK3 are a short fix in steps 14, 20, 41 and 50 and the records, followed by a check of the edits, the checker and CI.
