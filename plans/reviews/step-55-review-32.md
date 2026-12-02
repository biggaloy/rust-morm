# Step 55 independent review, thirty-second round

PR #3 (`step-55-enum-proofs`), head `9066409`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 77c3d50 origin/step-55-enum-proofs`, three commits: the thirty-first review's fix of FI1 and FI2 (`9592ceb`), its `proofs.md` record (`012557e`) and the model's record (`9066409`). I also checked that nothing earlier regressed on the paths these commits touch.

## What I read

- **On the PR branch:**
  - `rules.md`; `proofs.md`'s new sections "The thirty-first review's fix" and "The last round's model, carried on", and every earlier record they amend in place (EQ5, the `53300` rule, EW7 and its model, FF1's list and model, the thirtieth round's quotations and list, FI3's world sentence).
  - **Every changed ID in full:** R-0984, R-1271 and T-0319 (step 20).
  - **For coherence:** step 14's R-0718, R-1245's rows and "A confirmation", R-1270's procedure (the read order, "A pool that reaches several servers", line 371's held-connection and savepoint paragraph), R-0981 in full with rows A2 to B4, R-0982; step 50's R-1249, R-1250, R-1253, R-1268, R-1272, R-1288 and R-1292; step 59's R-1040.
- **On `origin/main`:** `reviews/step-55-review-31.md`, and INDEX's Decisions from "The EZ fix round's five open questions (2026-11-25)" to "The thirty-first review's fix (2026-12-02)".
- **The PR body** at the head: the thirty-first section, the changed-IDs paragraph, choices 281 to 287 and 143, the thirtieth section's amended quotations, "Open questions" and "End-to-end result".

## What I checked and ran

- **CI on the head.** `9066409` is green: `ci` on push (run 46794174672) and on the pull request (run 46794182527), 18 of 18 jobs each, both on head SHA `9066409e0aad…`.
- **The coverage checker,** run on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **The manifest against INDEX.** From `77c3d50` to the head:
  - 2 requirements changed, each in `text` and `block`: R-0984 and R-1271. 1 test obligation changed, in `text`: T-0319.
  - No ID is new or gone (1,294 and 329 either side), no `line` moved, and `master_sha256` and `frame` didn't change.
  - That's exactly INDEX's entry "The thirty-first review's fix" and the PR body's changed-IDs paragraph. Only `proofs.md`, step 20 and `manifest.json` differ; `contracts.md` and `coverage.md` didn't change and didn't need to.
- **FI1, read literally.**
  - **"Churn"** reads "`4 × max + 4` stale-driven opens, plus `2 × max + 2` per migration that the pool learns, by a move of its last-read `<n>`, from `W` before the span to its end, whenever it was committed, because each such move lets a new epoch of up to `max` replacements and `max + 2` opens start, and one *replace* of up to `max` through a closed window". **I4** reads "plus `2 × max + 2` per move of the pool's last-read `<n>` …". Both are the recommendation word for word.
  - **I re-derived the bound** from the text's own rules. Epochs whose replacements can fall in a span `[s, s + W)` start in `(s − W, s + W)`; starts that no move allows are at least `W` apart, so at most two, and each move allows one more, once (the next failure's epoch takes the new `<n>`). Each replaces at most `max` and opens at most `max + 2`. Per slot, an action's replacements in the span are at most one carried from before plus one per action taken in it, and actions in it are at most one plus one per move, so `(2 + m) × max`. Total `4 × max + 4 + m × (2 × max + 2)`. The review's trace (21 in a span, six moves) is within 32, as `proofs.md` says.
  - **The text beside it** holds: the per-epoch `max + 2` and the role-limit sentence are unchanged and consistent, and the sweep's list (R-0981's `2 × max` plus `max` per migration, `4 × max` plus `2 × max`, one action, adoption or salt per move) counts replacements or actions, not opens. I searched every step file, `contracts.md`, `coverage.md`, the README requirements and the code for `2 × max`: "Churn" and I4 are the only bounds on opens.
  - **The records** amended in place (EQ5, the `53300` rule, EW7, its model, FF1's list and model, the thirtieth round's quotations) each now add "`2 × max + 2` per move since the thirty-first review's FI1". The PR body's choice 143 and the thirtieth section's quotations say the same. No other record in the body states the opens term per migration.
- **FI2, read literally.** R-0984 reads the review's words but for "as step 14 and R-1271 say", which choice 283 explains. I checked the reason: `check_coverage.py` places an ID in every step file whose text holds it (lines 48 to 53) and errs when it's in more than one (lines 92 to 95), so step 20 can't name R-0981. The wording is still wrong in two cases the text states elsewhere, and its "until then" list misses two more (FJ1).
- **FI3.** `proofs.md` now reads the review's sentence word for word, and it matches T-0319's "a third of the time each" and choices 275 and 279. The record beside it ("two times in five, and `NULL`, no row and a failing value one time in five each") adds up.
- **The places the fix lists as left as they are,** spot-checked:
  - **The per-epoch bounds, T-0311, I1 and I3, R-1258, "a migration it sees":** each holds for the reason `proofs.md` gives.
  - **FH1's list (R-0981, R-1040, T-0318):** states the same-SQLSTATE case; holds.
  - **R-0981's "`stale_cooldown` after the change at the latest", R-1040's "within `stale_cooldown` of the migration" and R-1292's "for up to `stale_cooldown` after a migration" and "from `stale_cooldown` after the migration at the latest":** the re-check says they "are times from the commit" and hold because "any later epoch … starts after the commit, so every connection holding older code is old in it". In a pool that reaches several servers that reason fails: a connection opened on a standby after the commit, before the standby replays it, holds older code and isn't old in an epoch started after the commit. Measured from the commit, these times don't hold there (FJ2).
- **Requirement by requirement, for the changed IDs.** Apart from FJ1 and FJ2, I found no contradiction among R-0718, R-0984, R-1245's rows, R-1270's procedure, R-1271's guarantees and costs, T-0319's I-clauses, and the README notices R-1249, R-1250, R-1253, R-1268, R-1272, R-1288, R-1292 and R-1294. "Churn"'s new term is asserted by I4; R-0984's new clause restates R-0981 and R-1271 and is driven by T-0319's savepoint and overlapping-read settings.
- **Loud notices and "use this when" lines.** No notice changed in this range, and no opt-in call or setting is new; R-1263 to R-1266 still give each stale-session setting its line. FJ2 asks for one loud sentence.
- **The PR body:**
  - **It matches the text, the manifest and INDEX's entry:** the thirty-first section, the changed-IDs paragraph, choices 281 to 287, "Open questions" ("None") and "End-to-end result", which names `9066409` and its two runs.
  - **Its quotations** of "Churn", I4 and R-0984 are word for word, and its numbers match `proofs.md`: 21 against 20 and 32, 224 of 256 seeds, 1.5 and 3.25 against 2 and 8, 89 settings, 39 switches in 69 to 256 of 256 and 422 to 2,048 of 2,048.
  - **Choices 281 to 287** say what the text and `proofs.md` do. Choice 284's "R-0981's, R-1040's and R-1292's times after a migration are times from the commit and hold for a migration the pool hasn't learned" is FJ2's.
  - **The body is 238,632 bytes,** under GitHub's 262,144.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway clusters under the worktree's `.claude/scratch/`, Unix sockets under `~/.claude/scratch/`, `TMPDIR` set to the scratch, `lc_messages = C`, `log_error_verbosity = verbose`, psql with `VERBOSITY verbose`. Both versions gave the same results, apart from source lines.

The setup: `CREATE TYPE st AS ENUM ('a', 'b')`, a table `src (id int, txt text)` holding `(1, 'a')`, and `f(p int)` doing `DECLARE v st; BEGIN SELECT txt INTO v FROM src WHERE id = p; RETURN v::text`. The cutover, in one transaction: rename `st` to `_morm_retired_st`, rename each label to `_morm_retired_7c1e9a04b52fd386_<label>`, create a new `st ('a', 'b')`, and set a schema comment from `n=5` to `n=6` as a stand-in for `<n>`.

**1. A session compiled before the cutover, inside savepoints (R-0984's new clause, R-1271).** One session calls `f(1)` (answers `a`), then the cutover commits.

| Then, in the same session | 17.11 and 18.6 |
|---|---|
| `BEGIN; SAVEPOINT s1; SELECT f(1)` | `22P02` `invalid input value for enum _morm_retired_st: "a"`, `enum_in`, `enum.c:129` |
| `ROLLBACK TO SAVEPOINT s1; SELECT 1` | answers: the savepoint cleared it |
| `SAVEPOINT s2; SELECT f(1)` | the same `22P02` again |
| after `COMMIT`, outside a transaction | the same `22P02` again |
| a new session, `SELECT f(1)` | answers `a` |

**2. A role limit (FI1's trace).** A role with `CONNECTION LIMIT 1` holding one connection: a second connection gets `FATAL 53300 too many connections for role "lim"`, `InitializeSessionUserId` (`miscinit.c:872` on 17.11, `:877` on 18.6).

**3. A hot standby that replays after the commit (FJ1, FJ2).** A primary and a streaming hot standby (`pg_basebackup -R -X stream`), the same setup. On the standby, `pg_wal_replay_pause()`; the cutover commits on the primary, whose `f(1)` answers `a` and whose comment reads `n=6`. Then a new standby session, `k2`, opened after the commit:

| `k2`, step by step | 17.11 and 18.6 |
|---|---|
| before replay: `SELECT f(1)`, the comment | answers `a`, reads `n=5` |
| `pg_wal_replay_resume()` from another session; `k2` reads the comment | `n=6`, the value a pool that already read `6` elsewhere holds |
| `SELECT f(1)` | `22P02` `invalid input value for enum _morm_retired_st: "a"`, `enum_in` |
| `BEGIN; SAVEPOINT s; SELECT f(1)` | the same `22P02` |
| a new standby session after replay, `SELECT f(1)` | answers `a` |

So a connection opened after a migration commits can hold code compiled before it, on a standby that hadn't replayed it, and after the replay it fails with R-1245's seventh-row signal while its read of `<n>` finds nothing new.

**Not run:**
- PgBouncer: nothing in this range is about it, and there's no build on this machine.
- Postgres 15 and 16.
- A coded model of my own. FJ1 and FJ2 rest on a hand trace of the text's own rules, given in full below, and probe 3 above.

## Findings

### FJ1. Minor. R-0984 (step 20): FI2's new clause still says "never" where the text it points to says otherwise, and its "until then" list is short

- **Where:** R-0984's closing paragraph (step 20, line 90): "and a migration the pool learns lets the next session-class failure start a new epoch, so once it's learned its stale sessions are never taken for that text; until then, inside a savepoint or after a read that overlapped another, a connection opened since the epoch's start returns such an error as it is, as step 14 and R-1271 say".
- **What's wrong:**
  - **"Once it's learned … never" fails in a pool that reaches several servers.** R-1270's "A pool that reaches several servers" says standbys replaying one migration at different times give "straight to Postgres one new epoch". That epoch starts when the pool first learns the migration, from the first server to replay it. A connection opened afterwards on a standby that replays later holds code compiled before the change reaches it (probe 3). After that replay its failure reads `<n>` equal to the last-read `<n>`, so no new epoch starts; it was opened after the epoch's start, so it isn't old, and row A3 or B4 returns its error as it is until that epoch ends. That's a stale session of a migration the pool had learned, taken for that text.
  - **A trace.** `W` = 60 s, a `read_only` pool on standbys B and C (`servers = "auto"`, so several). At 0 a migration commits, `<n>` 5 to 6. C replays at 0.1; B's replay waits on a conflicting query, as `max_standby_streaming_delay` (30 s by default) lets it, and replays at 30. At 20 a connection to C opened before 0 fails with the `22P02` holding `_morm_retired_`; its read finds 6, so the pool learns it, epoch E starts at `T` = 20 under 6, and row A2 replaces the connection. The new connection's run answers, which confirms, so a *replace* action is taken and every connection is replaced at its next checkout. At 25 one of those replacements opens on B, which hasn't replayed, and its first call compiles `f` against the old type and answers, which is no failure and requests nothing. At 31 that connection fails the same way; its read finds 6, unmoved; E is in force and the connection was opened after 20, so it isn't old: row A3 returns the error as it is, requesting nothing, and inside a transaction B4 does, so `.retry(n)` stops. That repeats at each call on it until E ends at 80; the next failure after that starts a new epoch, in which it's old.
  - **"Never" also fails while Postgres refuses connections.** R-0984's own "As it is" bullet lists "with the epoch suspended, B4", and R-0981 says "When Postgres refuses connections, a failed replacement suspends the epoch and the error returns as it is until the epoch ends", which holds for an epoch started after the pool learned the migration too. R-1271 sets this case apart ("apart from those and from refused connections").
  - **The "until then" list misses cases the text states.** Besides a savepoint and an overlapping read, a migration stays unlearned on a held connection inside a transaction the app opened (R-1271: "its read gets `25P02`, so a migration first seen there doesn't restart the epoch"), and in a pool that reaches several servers after a lowering, where "a migration raising `<n>` back to a value the pool has read counts as no move … it starts no epoch, so an epoch in force runs to its end" (R-1270).
  - **Why it's this round's.** FI2's fix wrote the clause, word for word as the thirty-first review recommended. It's the same error FI2 named, a "never" that R-0981 and R-1271's own cases break, in the text beside it.
- **Evidence:** R-1270's "A pool that reaches several servers" ("one new epoch"); R-0981's "Old connection" bullet (the epoch test, "a connection opened after a change can't hold code compiled before it") and its refused-connections sentence; R-0984's "As it is" bullet; R-1271's "Stale sessions straight to Postgres" ("the only other visible case is a connection opened between an earlier epoch's start and `t0`, until that epoch ends") and its held-connection bullet; probe 3.
- **Fix:** no owner choice is needed; this words the decided procedure. Recast the clause as the general rule R-1271 states, so it doesn't need its own list:
  - **R-0984:** "… and a migration's stale sessions are taken for that text only on a connection opened between the start of the epoch in force and the change reaching that connection's server, until that epoch ends or a migration the pool learns lets the next session-class failure start a new one, as inside a savepoint, after a read that overlapped another, on a held connection inside a transaction the app opened, or in a pool that reaches several servers, on a standby that replays the migration after the pool learned it from another server; and while Postgres refuses connections, as step 14 and R-1271 say, …". This leans on FJ2's per-server change; if FJ2 is fixed otherwise, keep "the change" in its sense there.
  - **The records:** `proofs.md`'s FI2 bullet and the PR body's FI2 bullet and choice 283 follow.

### FJ2. Should fix. R-0981, R-1271, T-0319's I8, R-1040 and R-1292 time a stale session's end from the commit, but on a standby that replays later it can outlast that by the replay's lag; `proofs.md`'s FI2 re-check reasons from the commit and says they hold

- **Where:**
  - **R-1271** (step 20): "A change is a schema change committed at `t0` …; something is stale when it was prepared or compiled before `t0`"; "From `t0 + W` on, never visible outside a transaction or inside a savepoint, …".
  - **R-0981** (step 14, closing paragraph): "A real stale session stops reaching callers outside a transaction, and inside a savepoint, …, `stale_cooldown` after the change at the latest, because any epoch in force by then started after the change, and every connection holding code compiled before it is old in it". R-0981's "Old connection" bullet: "a connection opened after a change can't hold code compiled before it".
  - **T-0319's I8:** "from the last change, or the end of the last refusal, plus `stale_cooldown`, a stale session straight to Postgres is never visible outside a transaction, inside a savepoint, or under `.retry(n)` …".
  - **R-1040** (step 59): "so every stale session stops reaching callers within `stale_cooldown` of the migration".
  - **R-1292** (step 50, loud): "for up to `stale_cooldown` after a migration, a stale function's error inside a savepoint can reach you as `Error::Postgres`" and "from `stale_cooldown` after the migration at the latest, the same failure gives `SchemaChanged` instead and morm closes that connection".
  - **`proofs.md`,** "FI2's re-check": "are times from the commit. They hold for an unlearned migration too: the epoch in force at the commit started before it and ends within `stale_cooldown` of it, and any later epoch … starts after the commit, so every connection holding older code is old in it"; choice 284 says the same.
- **What's wrong:**
  - **On a standby, "after the commit" isn't "after the change".** Probe 3: a session opened on a standby after the primary's commit, before the standby replays it, compiles against the old type, and after the replay it fails with the stale-session `22P02` while a new session answers. By R-1271's definition, keyed on the commit, it isn't even stale, yet its error is visible; by every other reading it's a stale session whose code predates the change on its server.
  - **The times fail when read from the commit.** In FJ1's trace (`W` = 60 s, commit at 0, the pool learns at 20, B replays at 30), the connection on B returns its error as it is, in or out of a transaction and inside savepoints, until 80: 20 s past R-1292's "from `stale_cooldown` after the migration at the latest", R-1040's "within `stale_cooldown` of the migration", R-0981's "after the change at the latest" and R-1271's `t0 + W`. The overrun is the time from the commit to the pool's first session-class failure after the first replay, so it has no fixed bound. R-0981's reason, "any epoch in force by then started after the change, and every connection holding code compiled before it is old in it", is false here: E started after the commit, and that connection isn't old in it.
  - **What holds instead.** Measured from the change reaching the connection's server, a standby's replay, every one of these holds. The epoch that leaves such a connection not old started before that replay (the connection was opened after the epoch's start and before the replay), so it ends within `W` of it, and any epoch started later finds the connection old. I traced this through R-0981's test, R-1270's one epoch per staggered replay and R-1270's lowering rule, and found no other case.
  - **Where users read it.** R-1288's loud notice on pools that reach several servers says what `<n>` only rising gives up after a lowering, but not this: that a connection opened on a lagging standby after the pool learned the migration from another server returns a stale-session error as it is, and `.retry(n)` doesn't hide it, because B4 returns it as it is.
  - **Is it older than this round?** The sentences predate it. But this round's re-check lists them as checked and holding, for the reason above, so the places the fix lists as left as they are don't all hold.
- **Evidence:** probe 3 on 17.11 and 18.6; R-1270's "A pool that reaches several servers" ("one new epoch"); R-0981's epoch test (`T`, "opened before `T`"); rows A3 and B4; T-0172 (step 59), which already asserts that a standby's `DECLARE v the_enum` function fails with the retired type's `22P02` until the refresh replays.
- **Fix:** options, recommendation (a).
  - **(a) Word the time per server.** No owner choice is needed; this words the decided procedure (one epoch per staggered replay).
    - **R-1271's definition:** "A change is a schema change committed at `t0`, by a migration or by hand; on a standby `t0` is when it replays the change, so in a pool that reaches several servers one change has a `t0` per server, and each bound below that counts from `t0` counts, for a connection, from its own server's".
    - **R-0981:** "… `stale_cooldown` after the change reaches the connection's server at the latest, on a standby its replay, because any epoch in force by then started after that, …"; in "Old connection", "a connection opened after a change reached its server can't hold code compiled before it"; and after "Before then, …", one sentence: "In a pool that reaches several servers, a standby that replays a migration after the pool learned it from another server leaves a connection opened there between that epoch's start and the replay not old, until that epoch ends."
    - **T-0319's I8:** "from the last change on the connection's server, a standby's replay of it, or the end of the last refusal, plus `stale_cooldown`, …".
    - **R-1040 and R-1292:** "within `stale_cooldown` of the migration, on a standby of its replay there", and "for up to `stale_cooldown` after a migration, or after a standby replays it", "from `stale_cooldown` after the migration, or after a standby replays it, at the latest".
    - **R-1288's loud notice,** under "What you give up": "Straight to Postgres, a connection opened on a standby after the pool learned of a migration from another server, but before that standby replayed it, returns a stale-session error as it is, `.retry(n)` included, for up to `stale_cooldown` after that replay. It's right when standbys replay within a small part of `stale_cooldown`; a shorter `stale_cooldown` shortens it, at the churn R-1268 states."
    - **The records:** `proofs.md`'s FI2 re-check and choice 284 say why these hold per server, not from the commit.
  - **(b) Close it in the procedure.** In a pool that reaches several servers, read `<n>` when a connection opens, and count a connection old in an epoch whose `<n>` is above the one it opened under. That ends the case, at one more catalog read per open and a word per connection, and changes R-0981, R-1270's state table and T-0319. It's a design change, the owner's to make.
  - **I recommend (a):** the bound per server is what the decided procedure gives, the case needs a standby that replays well after another, and (a) states it where users read it. (b) is there if the owner wants the case gone.

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | FJ2 |
| Minor | FJ1 |

FJ2 has two options, with (a), wording, recommended; (a) needs no owner choice, and (b) would be a design change for the owner.

- **FI1 to FI3 are fixed as recommended, read literally:**
  - "Churn" and I4 add `2 × max + 2` opens per move, which I re-derived from the text's rules, and every earlier record says so in place;
  - R-0984 takes the review's words, with the checker's one-step rule explained;
  - `proofs.md` says two thirds.
- **Two things remain:**
  - **FJ1:** R-0984's new "once it's learned its stale sessions are never taken for that text" fails on a standby that replays after the pool learned the migration from another server, and while Postgres refuses connections, and its "until then" list misses the held-connection and several-server cases.
  - **FJ2:** the times after a migration in R-0981, R-1271, I8, R-1040 and R-1292, which this round's re-check says hold from the commit, hold only from the change reaching the connection's server; on a lagging standby the error lasts past them, and R-1288's loud notice doesn't say so.
- **The checks agree:**
  - The changed IDs match INDEX's entry exactly: R-0984, R-1271 and T-0319, with no change to `contracts.md` or `coverage.md`.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `9066409`, 18 of 18 jobs on push and on the pull request.
  - The PR body matches the text, including choices 281 to 287, apart from choice 284's FJ2 reason.
- **The probes on 17.11 and 18.6** show a stale session's `22P02` repeating inside savepoints and cleared by each, the role limit's `53300`, and a standby session opened after the commit, before replay, failing as a stale session after it.

**PR #3 isn't ready for the owner yet.** FJ1 and FJ2(a) are wording in steps 14, 20, 50 and 59 and the records, followed by a check of the edits, the checker and CI; FJ2(a) also changes I8's wording, and so what the simulation's I8 check counts from.
