# Step 55 independent review, forty-first round

PR #3 (`step-55-enum-proofs`), head `8915697`. The review follows `rules.md`'s "Independent review" section. I didn't write the step, the design or any of the fixes.

This round covers `git diff 6d9f95c origin/step-55-enum-proofs`, one commit (`8915697`): the fortieth review's fix of FR1 and FR2. Only `proofs.md` and the PR body changed. I also checked that nothing since `9066409` regressed.

## What I read

- **On the PR branch:** `rules.md`, and `proofs.md`'s whole diff, in full:
  - the new record "The fortieth review's fix, FR1 and FR2";
  - the corrected vacuum note in the `<n>`-returns round's "Vacuums and freezing never change it";
  - the FO1 note on the thirty-sixth round's model record, "FN1:";
  - the table's changed and new rows and the list after the table.
- **Beside it:** the thirty-seventh round's record and its model bullets, for FO1 and for what the model classed before choice 355. Also the thirty-ninth round's record, its vacuum probe and the table's preamble and source.
- **On `origin/main`:** `reviews/step-55-review-40.md`, INDEX Decisions "The fortieth review's fix (2026-12-04)", and `coordinator-briefs.md`.
- **The PR body** at the head, against its edit history from GitHub (`userContentEdits`). That is the body as the thirty-ninth fix left it (04:32 UTC) against the live one (08:21 UTC). The live body is the last edit.

I didn't read or run `plans/models/` or `plans/wip/`.

## What I checked and ran

- **CI on the head.** `8915697` is green on push (run 47065428885) and on `pull_request` (run 47065437474), 18 of 18 jobs each. The PR's 36 check runs all pass. The PR body's "End-to-end result" cites these two runs.
- **The coverage checker,** on a `git archive` of the head. `check_coverage.py --step 55 --code crates tests benches fuzz .github` reports **1294 requirements, 329 test obligations, 0 problems**. The plain form gives the same.
- **What changed.** `git diff 6d9f95c origin/step-55-enum-proofs --stat` lists `plans/plan-approved/proofs.md` alone, 28 insertions and 8 deletions.
  - No requirement text, manifest entry, `contracts.md` or `coverage.md` changed, as choice 379, the PR body and INDEX's entry say.
  - Outside the new record, `proofs.md` changed in four places:
    - the vacuum note, corrected in place;
    - FN1's model record, with an appended note;
    - five table rows changed and three added;
    - the list's two bullets.
  - The PR body changed in these places:
    - the new section;
    - the thirty-ninth section's vacuum sentence, corrected in place;
    - notes appended to the FN model paragraph and choice 349;
    - the changed-IDs paragraph;
    - choices 373 to 379;
    - "Open questions";
    - "End-to-end result".
  - So nothing since `9066409` regressed. The step files, `manifest.json`, `contracts.md` and `coverage.md` are as the fortieth review left them.
- **FR1: fixed as recommended.**
  - The PR body's FN model paragraph and choice 349 have a row of their own, row 91. Its quotations are the body's words.
  - `proofs.md`'s FN model record, the body's FN model paragraph and choice 349 each keep their words and carry a note naming FO1. Each note states the crossing's condition as R-0981 now words it: "at or before the last xid since with that `xmin`'s 32 bits".
  - Row 60 and row 91 say "Right, as noted". Choice 349's note correctly keeps "held back only by xids taken" and corrects only "before".
  - The FO1 notes have one slip, in their account of what the model did before choice 355 (FS2).
- **FR2: fixed as recommended for every case the fortieth review named.** The note, the body sentence and rows 77, 78, 123 and 125 now say what takes an xid by what the command does. The note and the sentence each say FR2 corrected them in place. My probe below confirms every case they state.
  - It also finds one case the new wording gets wrong: a vacuum that tries to truncate and is refused its lock takes an xid, though it truncates nothing (FS1).
- **The table's claim: 125 rows,** as the record, the PR body and INDEX say. Counted by script under "Every statement and record, against it".
  - **Quotations:** I read every quotation in the eight changed or new rows (the `<n>`-returns row, rows 60, 77, 78, 91 and 123 to 125) against the place it names. Every one is found there, apart from a lower-case "a" at row 78's first quotation.
  - **Both ways, for the earlier rounds:** the body's "FQ2" now has a row (124), as its twin in `proofs.md` does (76). The body's "FM2" is in the list, as its twin is.
  - **Both ways, for this round's own records:** two places fall outside both the table and the list's description (FS3).
- **The PR body against the text.** I checked the fortieth section, choices 373 to 379, the changed-IDs paragraph, "Open questions" and "End-to-end result" against `proofs.md`, the diff and CI. They match, apart from FS1, FS2 and FS3, which each touch the body too.
  - **Choice 373**'s claim, that every other round's model paragraph has a row, holds: FL (100), FM (94), FO (86) and FP (82).
  - **Choice 376's 21 cases** are the 21 the `proofs.md` record lists.

### Postgres 17.11 (`/opt/pgsql-17`) and 18.6 (`/usr/bin`)

**Setup.** A throwaway primary for each version and `wal_level`, under the worktree's `.claude/scratch/`. TCP only (`unix_socket_directories = ''`), `TMPDIR` there, autovacuum off, `lc_messages = C`. Each version ran at `replica`, `minimal` (with `max_wal_senders = 0`) and `logical`.

**Method.** Each case used its own table of 2,000 rows of about 200 bytes, 59 pages. For each command, the server's next xid, `pg_snapshot_xmax(pg_current_snapshot())`, was read in a new session before and after it. The table's size in pages was read before and after too.

**Results.** Both versions gave the same counts. 17.11's values are given, with 18.6's in brackets, at `replica`. `logical` gave the same counts as `replica`.

| Case | `replica`, `logical` | `minimal` |
|---|---|---|
| `VACUUM`, dead rows in the middle | 0 (740 → 740 [754 → 754]) | 0 |
| `VACUUM`, dead rows at the end, truncates 59 → 12 pages | 1 (742 → 743 [756 → 757]) | 0, still truncates 59 → 12 |
| `VACUUM (FREEZE)`, dead rows at the end, truncates 59 → 12 | 1 (745 → 746 [759 → 760]) | 0, still truncates |
| `VACUUM (FREEZE)`, no dead rows | 0 | 0 |
| `VACUUM (TRUNCATE false)`, dead rows at the end | 0 | 0 |
| `ANALYZE`, a table with rows | 1 | 1 |
| `ANALYZE`, an empty table | 0 | 0 |
| `ANALYZE`, every row deleted | 0 | 0 |
| `ANALYZE`, a table with no columns and 2,000 rows | 0 | 0 |
| `VACUUM (ANALYZE)`, a table with rows | 1 | 1 |
| `VACUUM (FULL)`, and of an empty table | 1 each | 1 each |
| `CLUSTER` | 1 | 1 |
| **`VACUUM`, dead rows at the end, while another session holds `ACCESS SHARE` on the table (`BEGIN; LOCK … IN ACCESS SHARE MODE; SELECT pg_sleep(9)`): truncation refused, 59 → 59 pages** | **1 (766 → 767 [780 → 781])** | 0 |
| **The same with `VACUUM (FREEZE)`, 59 → 59 pages** | **1 (769 → 770 [783 → 784])** | 0 |

**Reading.**

- Every case the fix states holds, on both versions and at every level.
- An `ANALYZE` that writes no statistics takes none, even with rows. The zero-column table shows it. That fits "an `ANALYZE` that writes statistics" as the fix words it.
- The xid of a truncating vacuum comes from asking for the `AccessExclusiveLock` that truncation needs, at `replica` or `logical`, not from truncating. A vacuum that finds empty pages at the table's end asks for that lock. It gives up after about five seconds if another session holds a conflicting lock. When it gives up, it has taken an xid and truncated nothing.
  - The two refused cases show this: each took one xid at `replica` and at `logical`, with the table still 59 pages, and none at `minimal`.
  - This fits Postgres preparing the lock's standby record, and so taking an xid, when the lock is requested rather than when it's granted.

**Not run:**

- A standby. A vacuum's xid reaches a standby as any xid does.
- Autovacuum's and autoanalyze's own runs.
- PgBouncer.
- Postgres 15 and 16.
- A coded model of my own: no rule changed in this range.

## Findings

None of the three findings affects what a builder would build or what a user is told. No step text changed in this round. The step text needs no change for any of them: spare (iii) starts once "any transaction" with an xid at or above the open's lowest running xid has ended, and R-0981 says only that no vacuum, freeze or `VACUUM FULL` changes the row's `xmin`, which still holds. No README notice mentions vacuums. All three are slips in the records, `proofs.md` and the PR body, so all three are nits by the brief's standard.

### FS1. Nit. `proofs.md` and the PR body, FR2's wording: a vacuum that tries to truncate and is refused its lock takes an xid and truncates nothing, where the text says a vacuum that doesn't truncate takes none

- **Where:**
  - `proofs.md`, the `<n>`-returns round's "Vacuums and freezing never change it", the corrected note: "a vacuum that truncates a table's end, `VACUUM (FREEZE)` included, takes one at `wal_level` `replica` or `logical` … A vacuum that does none of those, `FREEZE` or not, takes none".
  - `proofs.md`, "The fortieth review's fix", "FR2, the wording" (same words), and its probe's "Reading": "truncation takes an `AccessExclusiveLock`, which Postgres logs …, and logging it takes an xid".
  - The PR body: the fortieth section's "FR2" bullet ("A vacuum that does none of those takes none, `FREEZE` or not") and the thirty-ninth section's "One record the horizon made too broad".
  - The table's rows 77, 78, 123 and 125, "Condition".
- **What's wrong.** The text decides by what the command does, which is FR2's point, but it takes the outcome, truncating, for the act that takes the xid.
  - It's the request for truncation's lock that takes the xid, at `replica` or `logical`. A vacuum that finds empty pages at the table's end and is refused that lock gives up after a few seconds. It truncates nothing and does none of the things the text lists, yet it takes an xid.
  - That's common on a table other sessions are reading. It's the case a reader who runs a vacuum to avoid starting spare (iii) would meet. FR2 named the same kind of reader.
  - The probe's "Reading" has the mechanism nearly right, since the lock is "logged for standbys". But the lock is logged, and the xid taken, when the lock is asked for, not only when truncation happens.
- **Evidence:** this review's probe above, on 17.11 and 18.6.
  - At `replica` and `logical`, a `VACUUM` with dead rows at the end, while another session held `ACCESS SHARE`, took one xid: 766 → 767 [780 → 781]. The table stayed at 59 pages.
  - A `VACUUM (FREEZE)` in the same case took one too: 769 → 770 [783 → 784].
  - At `minimal`, each took none.
- **Fix:** no owner choice is needed. In the note, "FR2, the wording", the probe's "Reading", the two PR body sentences and rows 77, 78, 123 and 125, say "a vacuum that truncates, or tries to truncate, a table's end". For example:
  - Take an xid: "a vacuum that truncates or tries to truncate a table's end, `VACUUM (FREEZE)` included, takes one at `wal_level` `replica` or `logical`, since it asks for an `AccessExclusiveLock` that's logged for standbys, even when the lock is refused and nothing is truncated."
  - Take none: "A vacuum that doesn't try to truncate and does none of the rest, `FREEZE` or not, takes none."
  - Cite this probe's two refused cases, or add them to the fix's own probe. Probe 10's record and choice 370 still need no change.

### FS2. Nit. `proofs.md` and the PR body, FR1's FO1 notes: what the model classed as spare (i) before choice 355 is stated too broadly, and choice 349 is said to say "took its xid before", which it doesn't

- **Where:**
  - `proofs.md`, the thirty-sixth round's model record "FN1:", the new note: "until the thirty-seventh round's fix the model classed a connection opened while the alias's holder ran as spare (i), not the crossing".
  - The PR body's FN model paragraph, its new note: "classed a connection opened while that xid's holder ran as spare (i)".
  - Choice 374: "`proofs.md`'s FO model record says the model classed a connection opened while the alias's holder ran as spare (i) until then".
  - `proofs.md`'s "The fortieth review's fix", its opening: "That record and its two twins also said "took its xid before"". The PR body's "FR1" bullet: "That record and both twins said "took its xid before"".
- **What's wrong:**
  - **The model's earlier classing.** `proofs.md`'s FO model record says something narrower: "a connection opened in the crossing while the alias and every later xid still ran … was spare (i) in the model and is the crossing in the text; once a later xid had ended, the next connection opened there was spare (ii) in both".
    - The old model classed by `C` against the open's next xid. That next xid passes the alias as soon as any later xid has ended, even while the alias's holder still runs.
    - So "while the alias's holder ran" takes in connections the old model already classed as spare (ii). Choice 374 credits the FO record with words it doesn't have.
    - The wording comes from the fortieth review's own summary of FR1. Read literally, it is wider than the record it cites.
  - **Choice 349's words.** Choice 349 says "its horizon is held back only by xids taken", not "took its xid before". Its new note handles this correctly: it keeps "held back only by xids taken" and corrects only "before". But the two sentences above say all three records said "took its xid before".
- **Evidence:**
  - `proofs.md` at `8915697`, "The thirty-seventh review's fix", "The model", "Its classing differed from the fixed text".
  - The FN1 note, the body's FN model note, choices 349 and 374, the fortieth record's opening and the body's FR1 bullet.
- **Fix:** no owner choice is needed.
  - In the three notes, say "a connection opened while the alias and every later xid still ran". Optionally add "once a later xid had ended, spare (ii) in both", as the FO record says.
  - In the fortieth record's opening and the body's FR1 bullet, say "said "took its xid before", or in choice 349's words that the horizon is held back only by xids taken".

### FS3. Nit. `proofs.md`'s table of the spares: two of this round's own records fall outside both the table and the list's account of them

- **Where:**
  - The PR body's fortieth section, its "**Postgres:**" paragraph and bullets.
  - `proofs.md`'s "The fortieth review's fix", "FR1, the notes", and choice 374.
  - The list after the table.
- **What's wrong:**
  - **The body's probe.** It states which commands took an xid, the results FR2's wording rests on. That includes "Truncation's lock is logged for standbys at `replica` and `logical`, which takes an xid, and not at `minimal`".
    - Its twin, `proofs.md`'s probe for this round, is in the table. Row 78 is "FR's "FR2, the wording" and its probe of vacuums", and the list says this record's "FR2 wording and its probe … are in the table".
    - The body's row 125 covers only ""FR2", and choice 375". The list says the rest of the body's fortieth section "says which records got a row, a note or a place in this list", which this paragraph doesn't.
    - So the twins differ, the asymmetry choice 377's both-ways check exists to catch. In the thirty-ninth section, the body's probe paragraph only pointed to the record above it, so the earlier precedent doesn't cover this one.
  - **The model's classing, restated.** "FR1, the notes" and choice 374 each say more than which records got a note. Each states the model's check of the crossing's condition: the model "has classed the crossing by the text's condition, "at or before" included, since the thirty-seventh round's fix" (in 374, "since choice 355").
    - The PR body's FO model paragraph and choice 355 state the same check, and they have rows (86 and 110).
    - The list describes the fortieth record's rest as saying "which records got a row, a note or a place in this list", and choice 374 as "on the table and the fortieth". Neither describes this.
- **Evidence:**
  - The PR body at `8915697`, the fortieth section's "**Postgres:**" paragraph.
  - `proofs.md` at `8915697`, "FR1, the notes", rows 78, 86, 110 and 125, and the list's two bullets.
  - Choices 355 and 374.
- **Fix:** no owner choice is needed.
  - Extend row 125 to "the fortieth review's section: "FR2" and its probe, and choice 375", as row 78 holds its probe.
  - Fold "FR1, the notes" and choice 374 into rows 60 and 91, which may hold several places that say the same.
  - Then drop 374 from the list's choices, or say there that it also restates the model's check.
  - If FS1's fix adds the refused cases to the probe, the same rows take them.

## Summary

| Severity | Findings |
|---|---|
| Blocks approval | None |
| Should fix | None |
| Minor | None |
| Nit | FS1, FS2, FS3 |

No finding needs an owner choice, and none affects the step text, a README notice, a requirement, a test or what a builder would build.

- **FR1 is fixed as recommended.** The row is added and the three FO1 notes are in place. The table has 125 rows, each changed or new quotation checked against its place. The body's FQ2 and FM2 are now in step with their twins. Two wording slips in the notes' account of the old model are left (FS2).
- **FR2 is fixed as recommended.** Every case the new wording states holds on 17.11 and 18.6 at `replica`, `logical` and `minimal`, in my own probe. Like the list it replaced, it misses a case, a vacuum refused its truncation lock, which takes an xid and truncates nothing (FS1).
- **The table's both-ways claim** holds for every earlier round. It slips on two of this round's own records, the body's probe paragraph and the restated model check (FS3).
- **The checks agree:**
  - Only `proofs.md` and the PR body changed.
  - The checker reports 1294 requirements, 329 test obligations and 0 problems in both forms.
  - CI is green on `8915697`, 18 of 18 jobs on push and on `pull_request`, 36 of 36 checks.
  - Nothing since `9066409` regressed.

**PR #3 is ready for the owner with these three nits noted.** They're in records only: a wording of which vacuums take an xid, the model's earlier classing in FR1's notes, and two rows' reach. The owner can have them fixed in one small pass before or after approval. None changes a requirement, the manifest or a model.
