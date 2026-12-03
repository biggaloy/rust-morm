# Step 55 independent review, fortieth round

PR #3 (`step-55-enum-proofs`), head `6d9f95c`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff ecc3553 origin/step-55-enum-proofs`, two commits: the thirty-ninth review's fix of FQ1 and FQ2 (`3f14228`) and the table's rows for that round's own statements (`6d9f95c`). Only `proofs.md` and the PR body changed. I also checked that nothing since `9066409` regressed: the step files, `manifest.json`, `contracts.md` and `coverage.md` are as the thirty-ninth review left them, and every changed line of `proofs.md` and of the PR body outside this round's new sections only appends a note.

## What I read

- **On the PR branch:** `rules.md`; `proofs.md`'s new record "The thirty-ninth review's fix, FQ1 and FQ2", the four notes it adds to earlier records, and the retitled section "The xid horizon's spares in one table: every statement in the steps, and every record that states a rule of them", in full; and `proofs.md`'s round records from the `<n>`-returns round to the thirty-ninth fix, sentence by sentence, for the completeness check.
- **The step text,** for the table's step rows and for statements with no row: R-0981, R-1270 (state table, `open`, `changed`, "A pool that reaches several servers", owner-decisions line) and T-0311 in step 14; R-0984, R-1271 (fourth case, "What the second row costs", "Churn", "Memory", owner-decisions line) and T-0319 (world, I4, fixed sequences) in step 20; R-1116 in step 41; R-1288, R-1249, R-1250, R-1268 and R-1294 in step 50; R-1040 in step 59. I searched steps 14, 20, 41, 50, 52 and 59, `contracts.md` and `coverage.md` for "spare", "horizon", 2^32, "lowest running", "crossing", `C`, "4.3 billion" and "transaction id".
- **On `origin/main`:** `reviews/step-55-review-39.md`, INDEX Decisions "The thirty-ninth review's fix (2026-12-03)", and `coordinator-briefs.md`.
- **The PR body** at the head, in full where it states the spares, and its edit history from GitHub (`userContentEdits`): the body as the thirty-eighth fix left it (03:52 UTC) against the live one (04:32 UTC).

I didn't read or run `plans/models/` or `plans/wip/`. I listed the file names under `plans/models/step-55/` only to confirm that choice 370's `probes/xmin_probe10.sh` and its results are on `main`.

## What I checked and ran

- **CI on the head.** `6d9f95c` is green on push (run 47035650141) and on `pull_request` (run 47035660308), 18 of 18 jobs each, and the PR's 36 check runs all pass. The round's first head `3f14228` is green too (push 47035357685, `pull_request` 47035366090). The PR body's "End-to-end result" cites these four runs.
- **The coverage checker,** on a `git archive` of the head: `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**, and the plain form gives the same.
- **What changed.** `git diff ecc3553 origin/step-55-enum-proofs --stat` lists `plans/plan-approved/proofs.md` alone. No requirement text, manifest entry, `contracts.md` or `coverage.md` changed, as choice 372, the PR body and INDEX's entry say.
  - **In `proofs.md`,** outside the new record and the table, four lines changed, each by an appended note: the `<n>`-returns round's "Vacuums and freezing never change it", FK1's "Its cost, spare (iii)", the FN sweep's "R-1294, the kept-type bound (fixed)" and the thirty-eighth round's opening.
  - **In the PR body,** outside the new section, choices 366 to 372 and the changed-IDs paragraph, every changed line appends a note (the thirty-eighth section's opening, the R-1294 bullet, the FL2 sweep, choices 328 and 363, the answered question on xid wraparound), apart from "Open questions", which names this round, and "End-to-end result", which cites this round's runs.
- **FQ1, the claim: fixed as recommended.** The heading is now "The xid horizon's spares in one table: every statement in the steps, and every record that states a rule of them", and the preamble says what each part covers. That is the review's option of a narrower claim, with the rows it asked for added.
- **The table's rows.** It has 121 rows under "Every statement and record, against it", as the record, choice 368 and the PR body say, beside the four rows of the source.
  - **Every quotation:** a script took every quoted string from the 121 rows, split at each "…", and looked for each in the step files, in `proofs.md` outside the table and in the live PR body. Every one is found, apart from line wraps in R-1270's pseudocode comment, markdown bold inside a quotation and a capital letter at a cell's start.
  - **Against the text it quotes, at its place,** column by column, well over the third the brief asks for:
    - every step row, 1 to 27;
    - most of the `proofs.md` records, 28 to 77, read beside the records themselves;
    - most of the PR body's rows, 78 to 121, read beside its sections and choices.

    Each row's quotations are from the place it names. Its columns say what that place says, and its "Result" matches the notes that place carries, apart from row 60 (FR1).
  - **FQ2's four rows and T-0311's:** the bounds are under "Bound". Spare (ii)'s stop is quoted under "Stops" in "The bounds". The two rows that name a standby say so under "Applies to". "The churn" gives spare (i)'s "at most 4 per server and crossing". T-0311's row names spare (ii) and its prepared case only, and its case with no comment is a change by a write, which it is: that replacement opened with no row, and the migration that made the row took its xid at or above its `C`.
- **Completeness, the step text: complete.** Every statement of the spares and of what `C` is in steps 14, 20, 41, 50 and 59 has its row. The statements left out are the ones the preamble excludes: uses of `C` in arguments that a write is caught (R-0981's "Nor is a migration followed by a removal", R-1270's and R-1271's "a next xid above its `C`" for a write, T-0311's and T-0319's cases of a write), the state table's per-connection paragraph and "Memory". Step 52 and `contracts.md` name no spare.
- **Completeness, the records:** read sentence by sentence from the `<n>`-returns round to the thirty-ninth fix, and the PR body against its edit history. Every rule-stating record has a row or is in the list after the table, apart from the PR body's FN model paragraph and choice 349 (FR1).
- **The notes the fix added: right.** The FP1 notes on the FN sweep's R-1294 record, FK1's cost sentence, the PR body's R-1294 bullet, its FL2 sweep, choice 328 and the answered question on xid wraparound each give the tail as R-0981, R-1271 and R-1288 now state it: one more read per connection opened while the transaction ran and still open at its end, on a standby once replayed, at most `max + 1` per server. The FK1 note and choice 328's add that spare (iii) has no tail, which the source table says. The answered question's note also gives choice 319's correction. The notes on the thirty-eighth round's opening, its PR body section and choice 363 name the new heading (choice 371).
- **The vacuum note's conclusion: right. Its list of which commands take an xid: too broad** (FR2). See the probe below.
- **The PR body,** against the text: this round's section, the changed-IDs paragraph, choices 366 to 372, "Open questions" and "End-to-end result" match `proofs.md`, the diff and CI, apart from the vacuum sentence (FR2) and choice 366's "a list after the table … so a review can check the claim both ways", which FR1's two records break.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

Throwaway primaries under the worktree's `.claude/scratch/`, TCP only (`unix_socket_directories = ''`), `TMPDIR` there, autovacuum off, `lc_messages = C`. Each cluster ran once at `wal_level = replica`, the default, and once at `wal_level = minimal` (`max_wal_senders = 0`). For each command the server's next xid, `pg_snapshot_xmax(pg_current_snapshot())`, was read in a new session before and after it. Results are 17.11's, with 18.6's in brackets; both versions behaved the same.

- **At `wal_level = replica`:**
  - A `VACUUM` with dead rows in the table's middle took no xid. So did a `VACUUM` of a table with no dead rows.
  - A `VACUUM` that truncates the table's end took one, 741 to 742 [755 to 756]. A `VACUUM (FREEZE)` after it, with nothing left to truncate, took none, as probe 10 found.
  - A `VACUUM (FREEZE)` that truncates the table's end took one, 751 to 752 [765 to 766]. So did a `VACUUM (FREEZE, TRUNCATE true)`.
  - A `VACUUM (TRUNCATE false)` with dead rows at the end took none.
  - `ANALYZE` of an empty table took none, 743 to 743 [757 to 757].
  - `ANALYZE` of a table with rows took one, and so did the same `ANALYZE` again with nothing changed. `VACUUM (ANALYZE)`, `VACUUM (FULL)`, `CLUSTER`, `VACUUM (FULL, FREEZE)` and `VACUUM (FULL)` of an empty table took one each.
- **At `wal_level = minimal`:** the same, except that a truncating `VACUUM` took none, 741 to 741 [755 to 755], and so did a truncating `VACUUM (FREEZE)`, 750 to 750 [764 to 764].
- **Reading:** truncation needs an `AccessExclusiveLock`. Postgres gives the transaction an xid to log that lock for standbys when `wal_level` is `replica` or `logical`, which fits truncation taking one there and not at `minimal`. `ANALYZE` takes one when it writes `pg_statistic` rows, and an empty table gives it none to write. The command's name doesn't decide it, so `VACUUM (FREEZE)` takes an xid exactly when a plain `VACUUM` would.

**Not run:**

- A standby. A vacuum's xid reaches a standby as any xid does, and nothing in this range turns on it.
- Autovacuum's and autoanalyze's own runs.
- PgBouncer.
- Postgres 15 and 16.
- A coded model of my own: no rule changed in this range.

## Findings

### FR1. Minor. `proofs.md`'s table of the spares, and the PR body: the PR body's FN model paragraph and choice 349 state a rule of the crossing and have no row, and row 60 marks the same words "Right" where their siblings carry FO1's note

- **Where:**
  - The PR body, "The thirty-sixth review's fix", its model paragraph; and choice 349.
  - `proofs.md`, the thirty-sixth round's model record, "FN1:". The table's row 60, "This file, FN's model record".
  - The list after the table, and choice 366.
- **What's wrong:**
  - **No row, and not in the list.** The PR body's FN model paragraph says "Its xid world holds the horizon back only by xids taken, so it already checks "took its xid before" (FN1); its `on_error` runs `old` only at row B2's `XX000` (FN2)". Choice 349 says "its horizon is held back only by xids taken, its `on_error` runs `old` only at row B2's `XX000`".
    - These are the PR body's twins of `proofs.md`'s FN model record. That record has a row (60), whose "Condition" is "its long transactions hold it back by the xid each took", so "took its xid before", and whose "Starts" is "Its `on_error` "runs `old` only at row B2's `XX000`"".
    - So by the table's own standard both state a rule of the crossing. Neither has a row, and neither is in the list of records that state none. That list names choices 340, 347, 351, 356, 363, 366 to 369, 371 and 372, but not 349.
    - Every other round's model paragraph in the PR body has a row: FL (98), FM (92), FO (85) and FP (81).
  - **Row 60's "Right", against its siblings.** "Took its xid before" is the crossing's condition as FN1 worded it, which FO1 found one xid short: the crossing counts a transaction that took its xid *at or before* the last xid with those 32 bits.
    - The other records of FN1's words carry FO1's note, and their rows say so: row 55 (FN1's record, "FO1, FO2 and FP2 notes"), row 57 (FN1's sweep, "noted by FO1"), row 86 (the PR body's FN1 bullet and its sweep, "Notes, FO1 and FO2, and FP2") and rows 31 and 40.
    - The FN model record (`proofs.md`, "FN1: … So what it checks is already "took its xid before"") has no note, and row 60 calls it "Right". So do the two PR body records above.
    - FO's own model record says the model, until FO, classed a connection opened while the alias's holder ran as spare (i), not the crossing. That's the slip the other notes record.
- **Severity.** The step text is right and no bound changes. But choice 366 says the list lets "a review … check the claim both ways", and two rule-stating records are in neither place. The FO1 note that choice 356 gave every other record of FN1's "before" is missing from three.
- **Evidence:**
  - The PR body at `6d9f95c`, line "**The model** (`plans/models/step-55/` on `main`) doesn't change and wasn't run again (choice 349)", and choice 349.
  - `proofs.md` at `6d9f95c`, "The thirty-sixth review's fix", "The model", "FN1:".
  - The table's rows 31, 40, 55, 57, 60 and 86, and the list after the table.
- **Fix:** no owner choice is needed.
  - Add a row for the PR body's FN model paragraph and choice 349, or fold them into row 60, which may hold several places that say the same.
  - Give `proofs.md`'s FN model record, the PR body's FN model paragraph and choice 349 a note naming FO1, as choice 356 did for the other records of FN1's "before". Row 60's "Result" and the new row then say "Right, as noted", as row 57 does. That note can say that the record's point, a transaction with an xid against one that merely began, stands, while "before" is one xid short.

### FR2. Minor. `proofs.md`'s vacuum note and the PR body: the list of which vacuums take an xid is too broad, since `VACUUM (FREEZE)` that truncates takes one, a truncating `VACUUM` takes none at `wal_level = minimal`, and `ANALYZE` of an empty table takes none

- **Where:**
  - `proofs.md`, the `<n>`-returns round's "Vacuums and freezing never change it", the note the thirty-ninth fix added.
  - The PR body, "The thirty-ninth review's fix", "One record the horizon made too broad".
  - The table's row 77, "Condition".
- **What's wrong:**
  - **The note says:** "a `VACUUM` that truncates a table's end, `ANALYZE`, `VACUUM FULL` and `CLUSTER` each take one on 17.11 and 18.6, while a `VACUUM` that truncates nothing and `VACUUM (FREEZE)` take none".
  - **The PR body says:** "a `VACUUM` that truncates a table's end, `ANALYZE`, `VACUUM FULL` and `CLUSTER` each take an xid, while a `VACUUM` that truncates nothing and `VACUUM (FREEZE)` take none".
  - **Row 77's "Condition"** lists the four commands as the ones that take an xid.
  - **What probe 10 saw:** its `VACUUM (FREEZE)` ran after the truncating `VACUUM` had left nothing to truncate. Its record says so ("A `VACUUM (FREEZE)` after it took none") and is right.
  - **The generalization doesn't hold.** On 17.11 and 18.6:
    - A `VACUUM (FREEZE)` that truncates a table's end takes an xid, as a plain one does.
    - At `wal_level = minimal` a truncating `VACUUM` takes none, with or without `FREEZE`, since the xid comes from logging its `AccessExclusiveLock` for standbys.
    - An `ANALYZE` of a table with no rows takes none.
    - What decides it is whether the command truncates (at `replica` or `logical`), writes statistics, or rewrites the table, not its name.
- **Severity.** No conclusion changes. The note's point holds: a vacuum or `ANALYZE` that takes an xid ends like any transaction, so it moves the next xid toward spare (i)'s `C` and starts spare (iii). So does the fix's reading that the step text needs nothing, since spare (iii) starts once "any transaction" with an xid at or above the open's lowest running xid has ended. But a reader who runs `VACUUM (FREEZE)` to avoid spare (iii) is told it takes no xid, and on a server with a table to truncate that isn't so.
- **Evidence:** this review's probe above, at `wal_level = replica`:
  - A truncating `VACUUM (FREEZE)` went from 751 to 752 [765 to 766].
  - At `minimal`, a truncating `VACUUM` stayed at 741 [755] and a truncating `VACUUM (FREEZE)` at 750 [764].
  - `ANALYZE` of an empty table stayed at 743 [757].
- **Fix:** no owner choice is needed. In the note, the PR body sentence and row 77, say what takes an xid by what the command does, with this probe as the evidence. For example:
  - Take an xid: "a vacuum that truncates a table's end, `VACUUM (FREEZE)` included, at `wal_level` `replica` or `logical`, which logs its lock for standbys; an `ANALYZE` that writes statistics; `VACUUM FULL`; and `CLUSTER`."
  - Take none: "a vacuum that truncates nothing, or any vacuum at `wal_level = minimal` that doesn't rewrite the table, and an `ANALYZE` of a table with no rows."
  - Neither the probe record of probe 10 nor choice 370 needs to change. INDEX's entry for the thirty-ninth fix names only the commands that take one, so it isn't wrong. That's the coordinator's to word, if at all.

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | FR1, FR2 |

No finding needs an owner choice.

- **FQ1 and FQ2 are fixed as recommended.**
  - The table's heading and preamble say exactly what it covers. Its 121 rows quote their places correctly; I checked every quotation by script, and every step row and most record rows column by column.
  - The step text's statements of the spares and of `C` are all in it.
  - FQ2's four rows and T-0311's row are right.
- **The notes the fix added are right,** the FP1 notes and choice 319's correction included. The vacuum note's conclusion is right, but its list of commands isn't (FR2).
- **What's left is in the records,** with nothing in a step file:
  - **FR1.** The PR body's FN model paragraph and choice 349 state a rule of the crossing and have neither a row nor a place in the list. Row 60 calls FN1's "took its xid before" right where every other record of those words carries FO1's note.
  - **FR2.** `VACUUM (FREEZE)` takes an xid when it truncates. A truncating vacuum takes none at `wal_level = minimal`. An `ANALYZE` of an empty table takes none.
- **The checks agree:**
  - Only `proofs.md` changed in this range, and only by notes outside the new record and table.
  - The PR body changed only by this round's section, choices and notes.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems, in both forms.
  - CI is green on `6d9f95c` and `3f14228`, 18 of 18 jobs on push and on `pull_request`.
  - Nothing since `9066409` regressed.

**PR #3 isn't ready for the owner yet,** but only by another small bookkeeping pass over `proofs.md` and the PR body: a row and three FO1 notes for FR1, and three rewordings for FR2. No requirement text, manifest entry or model changes.
