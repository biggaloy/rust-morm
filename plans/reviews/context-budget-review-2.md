# The context-budget PR: second review

PR #5, branch `plan-context-budget`, head `d91c121`, against `origin/main` at `9fa64f1` (merge base `c84efb1`). Review 2 under the review cap (`plans/briefs/context-budget-review-2.md`): it checks review 1's blocking findings and looks for anything blocking that remains. Findings are graded as `coordinator-briefs.md` "Review process" says. **Nothing blocks.** Six nits, CC1 to CC6, for `plans/backlog.md`. **PR #5 is ready for the owner,** with its open question 1.

## What was run, and what it showed

Everything ran read-only on a detached checkout of `d91c121`. Python ran with `-I` where it read the repo's files from my own scripts.

| Check | Result |
|---|---|
| CI on `d91c121` | Green, every job: push run 47139577366, pull_request run 47139601177 |
| `check_proofs_split.py` | 3254 sentences before; 689 in `proofs.md`, 2584 in `proofs-history.md`; 0 lost, 0 doubled, 19 added; 1 REWORDED (CB10). Exit 0. Both files are unchanged since review 1's head `43cfcad` apart from CB10's sentence, and `origin/main`'s `proofs.md` is still `905623d`'s, the script's baseline |
| `check_moves.py origin/main` | 1294 R and 329 T IDs with the same text and block hash; 0 moved; the frame differs only in step 50, by the 11 `####` headings; every step file's IDs in the same order. Exit 0 |
| `check_coverage.py`, plain and `--code crates tests benches fuzz .github` | 0 problems each |
| `check_coverage.py --step NN --code ...`, all 60 | 0 problems for 01, 02, 03 and 55; every other step reports only "has no test tagged with it" |
| `decisions_by_step.py` | 155 Decisions, 529 bindings, 0 gaps; the `.md` it writes is byte-identical to the committed one |
| `check_step_refs.py` | 198 pairs: 95 read, 103 explained; 0 gaps |
| `budget.py --before 905623d` | 60 steps, 0 over the 180,000 cap; reproduces the PR's table. `--step 14` gives 178,534 |
| `write_reads.py`, on a scratch copy | Rewrites all 60 step files byte for byte as committed |
| Every step file against `origin/main`, my own diff | Each differs only in its reading line and its "Reads" section, and step 50 also in 11 `#### Notices on …` lines. No other line is added, lost or changed |
| The merge with `origin/main`, simulated | INDEX merges with no conflict (`git merge-file`). On the merged copy: `decisions_by_step.py` 157 Decisions, 535 bindings, 0 gaps; `check_step_refs.py` and `budget.py` unchanged (CC3) |

### Reading the checks' code: do they prove what the PR says?

- **`check_moves.py`** compares the committed manifest with `origin/main`'s. That proves the step text only because `check_coverage.py` ties the manifest to the text: every block must sit whole in its step file, and each step's frame (its non-requirement lines under "Requirements", sorted) must equal the manifest's. A heading put inside a block would break the block. The new order check covers what the sorted frame can't. So "no requirement's text, block or order changes" is proven; my line diff above agrees.
- **`check_proofs_split.py`** proves sentence conservation as a multiset, as review 1 found. The 19 added sentences are headings and pointers; the one that reads like a rule ("Step 14's test of stale sessions straight to Postgres moves the xid counter round with `pg_resetwal` the way these probes did") restates T-0311's own text, which cites the section.
- **`decisions_by_step.py`** now checks each binding step's own reading set, through `budget.py`'s `reads` and `item_text`, so it counts exactly what a session reads. A span missing there passes only if another step the same Decision binds holds it, or `SPANS`/`ELSEWHERE`/`UNHELD` explains it, and unused explanations fail. A Decision with no code spans passes on the binding alone, as its docstring says. I checked every span-less binding of my ten sampled steps by hand (below).
- **`check_step_refs.py`** sees mentions of another step by its number. Its labels are not verified by the code, so I checked them: all 64 `ctx` mentions sit in "Context from other steps"; every `own`, `hist`, `proof` and custom reason reads true against its line; each `proof` one's section is in that step's list. What it can't see is a mention without a number (CC1).
- **`budget.py`** reads each item from its heading to the next heading of any level, as the step files' Reads sentence tells a session to. None of the parts any step names has a sub-heading that would cut it short.

## Review 1's findings

| Finding | Status |
|---|---|
| CB1 (blocks) | Gone with the splits: 0 IDs moved against `origin/main`, steps 61 to 68 don't exist, and no step names an ID another holds (the old placing rule). The older 14/20 reliance is now read both ways, as the owner chose |
| CB2 (blocks) | Gone: `check_coverage.py` is `origin/main`'s, unchanged in the diff |
| CB3 (blocks) | Gone: R-1262 is in step 14 (line 561), with the machine |
| CB4 (blocks) | Gone: no test-only parts remain |
| CB5 (blocks) | Gone: R-1085 follows R-1250 in step 50, both under "Notices on managed functions" |
| CB6 (blocks) | Fixed: the window went to the owner first (1M, INDEX "The context budget, after PR #5's review"); `rules.md` "Keeping sessions small" and `budget.py`'s notes say the margin covers the unmeasured session overhead and that step 03 calibrates bytes per token |
| CB7 (nit) | Fixed as above |
| CB8 (nit) | Fixed: `rules.md` line 3 and the step-agent brief say "sections of `proofs.md` and `INDEX.md`" |
| CB9 (nit) | Fixed: no `__pycache__` tracked and it's ignored; `budget.py` exits 0; `check_moves.py` compares the frame |
| CB10 (nit) | Fixed: the spares' table is said to be frozen at `0bcad8d`, and `check_proofs_split.py` lists the reword |

## Nothing a builder must follow is lost

I sampled ten steps, 10, 13, 14, 20, 33, 39, 41, 50, 59 and 60, each with only its reading set, and also ran checks over all 60:

- **Other steps' text.** For each mention of another step in 10, 14 and 20 that leans on step 50, I found the notice it means and checked it's in a part the step reads: 10's line 152 on R-1288; 14's lines 469 and 580 on R-1288, 545 on R-1258, 597 on R-1253 and R-1294; 20's line 117 on R-1293, 122, 123 and 147 on R-1253 and R-1294, 124 and 125 on R-1268 and R-1272, 131 on R-1258. The notices those lean on in turn ("the notice beside `read_only`", "on stale functions behind PgBouncer", "the next notice") are in the same parts. The other parts hold what is relied on: 41's R-1116 is in "Migrations / Rolling deploys" (line 85); 59's R-1256 and R-1038 are in "Migrations / Managed enums / Dependents"; 14's R-1245, R-1270, R-0981, R-1246, R-1262 and the xid spares are in 14's "Managed enums" (lines 110 to 581); 20's "Churn" is in 20's "Managed enums". The machine's rows are named only in 14 and 20.
- **`proofs.md`.** Every "proof N" and "as `proofs.md` says" in every step names a section its list holds. The restored sections are there (14: "Step 55: proofs 13 to 18", 13 and 15; 59: "Step 55: proofs 13 to 18"). `contracts.md`'s citations (proofs 3 to 11, DJ3) are all in `proofs.md`.
- **`proofs-history.md`.** Every owner-decision code recorded there (EG1 to EQ2, MA to ME) is cited in a step's text or held by an INDEX Decision whose rule is in the step text; EG2's rule, superseded by MA, is R-0981's memory. No step text points at the history file, a review file or the frozen plan beyond the old "section 8" line. A scan of the history's forward-looking sentences ("must", "left to", "step N builds") found only records whose rules are in step text.
- **Owner decisions.** For the ten steps, every binding Decision with no code span was checked against the text: "Stale connections recover in morm apps" (R-0981's `does not match that when preparing the plan`, in 14 and 59), "Stale plpgsql, one general rule" and "The source search covers every schema" (R-1038's walk, every schema), "The thirty-sixth review's fix" (R-1288's wording), "Five large steps split" (placing only). The spans `decisions_by_step.md` places in a sibling step (14, 20 and 50 sampled) are each that sibling's part of a multi-step Decision.
- **Terms owned by another step** (`check_schema`, `.retry(n)`, `_morm_retired_`, the `pooler` job, the with-data proof, …) used without reading their step: each use is in "Context from other steps", which states the need, or names the thing while the step's own text states its rule. Step 50, which reads only 03, states each notice in full.

What this can't prove is that a whole file read in place of a narrower one holds nothing extra a session needs; that only costs tokens.

## Step 50's headings

Eleven `#### Notices on …` lines, each before a run of notices; my diff finds no other change in the file but the Reads section and the reading line. No notice's antecedent is cut off by a heading: every "beside that notice" (R-1085, R-1130, R-1197) and "the notice above" (R-1164, R-1196, R-1294) follows its notice in the same group, and every "the next notice" (R-1253, R-1189) precedes its notice in the same group. See CC5 on how a builder could read them.

## The rule changes

They say what the owner decided:

- (b), read only the list: `rules.md` line 3, "Independent review", "Keeping sessions small", the step-agent and review-round briefs and INDEX's coordinator prompt.
- Cross-step reads, option (a): a list may name another step's file or a part of it, counted by `budget.py`; "Changing the plan" adds a Reads entry when a change makes a step rely on another's text and has the three tools run again; `check_step_refs.py` is the sweep's check. The restored sections are in.
- Step 14's budget, option (b): step 50's subheadings, no requirement text changed; 10, 14 and 20 read only the parts they rely on.
- The 1M window: `budget.py`'s `WINDOW`, with the 30% share and the 40% margin carried over from the first version, giving the 180,000 cap.
- (c) withdrawn: no split remains. `rules.md`'s "ask the coordinator to split it" is `origin/main`'s own text for a step that can't fit, unchanged (choice 19); it doesn't redo (c).

CC4 lists two wording slips.

## The open question

Step 14 at 99% of the cap is fairly put: the three options are the real ones, the numbers are right (178,534 of 180,000, 1,466 to spare; the two step 50 parts are 6,913 + 6,515 = 13,428; step 10 10,706, step 12 7,732), and the recommendation's reasons are true (`budget.py` exits 1 on going over and "Changing the plan" has it run; 3.3 bytes a token is the high estimate). One fact the owner may weigh: step 14 is a heavy step, so its design-first review (`coordinator-briefs.md` "Review process" 4) is the likeliest change to put it over, which under (a) is when the narrowing would happen.

## Findings

### CC1 (nit): `check_step_refs.py` doesn't see a step 50 notice named without the step's number

**Files:** `tools/check_step_refs.py`, `rules.md` "Keeping sessions small", `steps/10-config.md` (lines 152, 229, 231, 260, 262, 263), and `29`, `33`, `42`, `59`.

**What's wrong.** The check finds mentions by step number only. Step 10 reads "Notices on the stale-session settings …" because line 152 names "step 50's README notice beside `read_only` and host lists", but the same line, and lines 229 to 263, name "the README notice on `sslmode`" (R-1278) and quote R-1283's notice, both under "Notices on `morm.toml` and TLS", which step 10 doesn't read and nothing explains. Steps 29, 33, 42 and 59 name the `sslmode` notice the same way. `rules.md` says the script "checks that every mention of another step is read or says why it needn't be".

**Why only a nit.** Nothing is lost against `origin/main`, where no step read step 50, and each mention only names a notice for an error or a `# WARNING:` line to point at, while the step's own text states the rule (line 229 states what the `sslmode` notice says; line 231 quotes R-1283's title). No rule a builder must follow is out of reach.

**Fix.** Have `check_step_refs.py` count "the README notice …" and "the README says …" as mentions of step 50, then read the part or explain it in `NOT_READ` like the rest; or say in `rules.md` that the check sees mentions by number.

### CC2 (nit): the PR body's line numbers and one count are from the previous head

**File:** the PR body ("The sweep", choice 30, "Step 14's 178,534").

**What's wrong.** It says line numbers are "on this head", but they are `1e2e1c1`'s: `d91c121` lengthened the Reads lists of 14 (one line) and 20 (two lines), so 14's mentions of step 50 are at 469, 545, 580 and 597 (body: 468, 544, 579, 596), and 20's at 117, 122 to 125, 131 and 147 (body: 115, 120 to 123, 129, 145); the "Read" lines for 14 and 20 shift the same way. "`rules.md` 2,196" is 2,200 at this head (7,258 bytes); the total, 178,534, is right.

**Fix.** Regenerate the lists from `check_step_refs.py --list` on the final head.

### CC3 (nit): `decisions_by_step.md` will be two Decisions stale after the merge

**File:** `tools/decisions_by_step.md`.

**What's wrong.** `origin/main` added "Cross-step reads (2026-12-04)" and "Step 14's budget (2026-12-04)" after the merge base. INDEX merges cleanly, and on the merged copy the script finds 157 Decisions, 535 bindings and 0 gaps, but rewrites the `.md` with the new Decisions under steps 14, 20, 50 and 59. Nothing in CI catches it.

**Fix.** Merge `origin/main` into the branch before approval and commit the regenerated `.md`.

### CC4 (nit): two wording slips about what a list names

**Files:** every step file's reading line; `coordinator-briefs.md` "Step agent".

- All 60 reading lines say "this file and the sections under "Reads"", but 27 lists also name step files or parts. The Reads sentence right below says it correctly. Say "what its "Reads" list names".
- The step-agent brief says "other step files, whole or one part", while `rules.md` (choice 32) says "whole or in the parts it names", and steps 14 and 20 read two and three parts of step 50. Read item by item it's right, but say "whole or by part" as `rules.md` does.

### CC5 (nit): step 50's new headings don't say they aren't README headings

**File:** `steps/50-readme-release.md` (line 45 and the 11 headings).

**What's wrong.** The requirements section opens "Copied word for word from the approved plan … Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`", and its other headings are the frozen plan's section names. The eleven `#### Notices on …` headings aren't in the frozen plan and, inside "### README.md", could be read as README sections to write. Each notice states its own placement ("beside …"), so the README's layout is still fixed by the requirements; that is why this is a nit.

**Fix.** One sentence outside the requirements frame, in the Goal or Deliverables, such as: "The `#### Notices on …` headings group the notices for other steps' reading lists; they aren't in the approved plan and aren't README headings: each notice says where it goes." That changes no frame line, so `check_moves.py` stays as it is.

### CC6 (nit): the new checks run only by hand

**Files:** `.github/workflows/ci.yml`, `coordinator-briefs.md` "Fix round".

**What's wrong.** `rules.md` "Changing the plan" has a plan change run `budget.py`, `decisions_by_step.py` and `check_step_refs.py` again, but CI runs none of them, and the fix-round brief names only `check_coverage.py`. A later fix that adds "as step N says" to a step's text without a Reads entry, or pushes step 14 over the cap, passes CI.

**Fix.** Add `check_step_refs.py`, `budget.py` and `decisions_by_step.py` (with a check that it leaves `decisions_by_step.md` unchanged) to the `coverage` job, or at least to the fix-round brief's checker line.

## Verdict

Blocks: none. Nits: CC1 to CC6, for `plans/backlog.md`. CB1 to CB10 are fixed or gone as the PR body says, every check passes and proves what the PR claims within the limits above, and CI is green on `d91c121`. PR #5 is ready for the owner, with open question 1 (step 14 at 99% of the cap) for the owner to answer.
