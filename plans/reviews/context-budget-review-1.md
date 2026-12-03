# The context-budget PR: first review

PR #5, branch `plan-context-budget`, head `43cfcad`, against `origin/main` at `d0b3c1f`. Independent review per `plans/briefs/context-budget-review-1.md`; findings graded as `coordinator-briefs.md` "Review process" says. Ten findings: six block, four are nits. **PR #5 isn't ready for the owner.**

## What was run, and what it showed

All of it ran read-only on a detached checkout of `43cfcad`.

| Check | Result |
|---|---|
| CI on `43cfcad` | Green, push run 47120353811 and pull_request run 47120662327 |
| `check_proofs_split.py` | 3254 sentences before; 689 in `proofs.md`, 2584 in `proofs-history.md`; 0 lost, 0 doubled, 19 added (the listed headings and pointers). It proves the sentences are conserved as a multiset. It doesn't prove which file a sentence belongs in; that was sampled by hand (below) |
| `check_moves.py` | 1294 R and 329 T IDs, all with the same text and block hash as at `905623d`; 239 moved, 0 other changes. It doesn't compare the manifest's `frame` or the text outside the requirements, so I compared those myself: frame lines 425 before, 441 after, none lost, the 16 added are copies of section headings and the "Copied word for word" line in the new files |
| `check_coverage.py`, plain and `--code crates tests benches fuzz .github` | 0 problems each |
| `check_coverage.py --step NN --code ...`, all 68 | 0 problems for 01, 02, 03, 55, 67, 68; every other step only "has no test tagged" for its own items, as the PR says |
| `decisions_by_step.py` | 152 Decisions, 786 bindings, 0 gaps (but see CB7 for what that proves) |
| `budget.py --before 905623d` | Reproduces the PR's table exactly; exits 1 because 61 is over. Re-measured by hand for 62 (`rules.md` 6,560 B, `contracts.md` 32,770 B, the step file 50,830 B, each ÷ 3.3 rounded up = 1,988, 9,931, 15,404 as the script says); the method is applied the same way to every step |
| Dependencies, order, "Can run beside" | My own script over INDEX and every step file: each step's "Depends on" matches INDEX, every wave needs only earlier waves, no "Can run beside" pair has a dependency path, every pair is listed both ways, and every ordering the old graph had holds between all parts of the old steps, with nothing new added |
| `contracts.md`, INDEX's Decisions | Unchanged (byte-identical) |
| Cross-step ID references | My own script: 0 on `origin/main` (the old checker made them impossible); 36 at `43cfcad`, all in the split parts (CB1) |

Hand sampling, each step file with only its Reads list: 14, 20, 41, 50, 59, 61 to 68, and 03, 10, 12, 16, 22, 33, 43. I also ran a per-step version of `decisions_by_step.py`'s span check (CB7) and searched `proofs-history.md` for anything stated as left to a building step. Apart from CB1, every Decision code span I looked up is in the binding step's own text, and step text that cites a decision code (`SA`, `DK1`, ...) states the rule in its own words. The `proofs.md` sections step text cites ("as `proofs.md` says") are both kept and listed: the xid probe for 62 and the switch counts for 64. The step 02 and step 55 history I sampled says where each fix was "written into"; I found nothing a step must follow that lives only in `proofs-history.md`, apart from the records note in CB10.

## Findings

### CB1 (blocks): the split parts need requirement text that sits in a sibling part they may not read

**Files:** `steps/62-stale-tests.md`, `63-stale-in-tx.md`, `64-stale-simulation.md`, `65-rolling-tests.md`, `66-enum-stale-tests.md`, `rules.md` line 3, `tools/budget.py`.

**What's wrong.** The new `rules.md` line 3 lets a session read only `rules.md`, `contracts.md`, its own step file and the `proofs.md`/Decisions sections its Reads list names, and line 77 still says "Don't read ... other step files". But the parts' test obligations and rows are written against requirements that stayed in the part before:

- 62's T-0318 "drives R-1270's module ... and asserts ... the decision and the request each of rows A1 to A4, C1 and C2 ... returns", "each outcome on R-1245's no-confirm list", "an error R-1245's rows match more than once takes the row its order gives". The rows are R-1270's and R-1245's tables, in 61. 62 names R-0718, R-0981, R-0982, R-1245, R-1246, R-1270 and R-1289, all in 61.
- 63's R-0984: "This step builds the rows of step 14's stale-session machine that run inside a transaction, B1 to B4 and D1 and D2, as step 14 states them". Row B1's definition is a table row in R-1270, line 425 of 61. It also names R-0441 (in 20). (Step 20 had the same need before the split, since it never read step 14's file; the PR carries it into 63 without closing it.)
- 64's T-0319 names R-1271 (in 63) and R-0441 (in 20) and simulates rows A to D, which R-1270 (in 61) defines.
- 65 names 11 requirements held in 41 (R-1108, R-1110, R-1111, R-1113 to R-1116, R-1190, R-1194, R-1198, R-1234).
- 66 names 11 requirements held in 59 (R-1038, R-1039, R-1040, R-1066, R-1067, R-1077, R-1079, R-1080, R-1083, R-1092, R-1102).

Before the split each of these sat in the same file as the text it tests. Now a session must either break the reading rule or test a requirement whose text it can't see, so it tests what the code does rather than what the plan says, and its review can't check "built as written". The token table then understates these parts. Counting only the sibling blocks each part names by ID, by the PR's own method:

| Part | Table says | + sibling blocks named by ID | + R-1270's rows it builds or tests without naming the ID | Real reading set | Cap 36,000 |
|---|---:|---:|---:|---:|---|
| 62 | 35,230 | 36,961 (R-1270 alone 17,845) | – | 72,191 | over |
| 63 | 34,827 | 577 (R-0441) | 17,845 | about 53,250 | over |
| 64 | 30,706 | 11,354 (R-1271, R-0441) | 17,845 | about 59,900 | over |
| 65 | 27,442 | 7,520 | – | 34,962 | under |
| 66 | 35,420 | 8,345 | – | 43,765 | over |

So the split of 14 and 20 doesn't really bring 61 to 64 under the cap: each needs the ~36k-token stale core (R-0718, R-0981, R-0982, R-1245, R-1246, R-1270) or a large part of it. The PR's "every reference points back to a step already built" is true of the code, but the session needs the text.

**Options.**
- (a) A Reads list may name requirement blocks of another step file by ID (for example `../steps/61-stale-machine.md › R-1270`). `rules.md` lines 3, 47 and 77 allow exactly those, and `budget.py` counts them. Then re-measure, and put the parts that go over to the owner with open question 4 (see CB6).
- (b) Keep test obligations with the requirements they test, which undoes the test-only splits (41/65, 59/66, the 62 and 64 obligations). That puts 41 and 59 back over the cap, and 14/20 further over.
- (c) A part reads the whole sibling file. That costs more than (a) for the same need.

**Recommend (a)**, with the check in CB2 so it can't drift. Meanwhile the PR body's table and "67 under the cap" need correcting. That part is a nit once (a) is done.

### CB2 (blocks): `check_coverage.py`'s new placement rule (choice 6) lets CB1's gap through

**File:** `tools/check_coverage.py` lines 48 to 61.

**What's wrong.** Before, any mention of an ID in a step file counted as placing it there, so a step could never lean on another step's requirement text. Now only a defining line places an ID, and any other mention "only has to be a known ID". Nothing checks that the step holding the ID is one the referring step can read. That is how the 36 references in CB1 pass with 0 problems. The rest of the change is sound: an ID defined with an unexpected shape, such as indented, is placed nowhere and fails loudly, and a second defining line fails as before.

**Fix.** Keep (a) of open question 5, and add a check, in `check_coverage.py` or `budget.py`, that every ID a step file names is defined in that file, or is held by `contracts.md`/INDEX, or is named in its Reads list (with CB1's option (a)). Make it an error. Open question 5 should say that (a) is only safe with this check.

### CB3 (blocks): step 61 needs R-1262, which the split put in the later part 62

**Files:** `steps/61-stale-machine.md`, `steps/62-stale-tests.md`.

**What's wrong.** R-1262 defines the machine's four settings: `stale_cooldown`, `stale_cooldown_max`, `stale_pending_expiry` and `stale_pending_max`, with their defaults ("Each default is the value the machine was designed and simulated with"), bounds and meaning. 61 builds that machine and names `stale_cooldown` 32 times, `stale_pending_expiry` 5 times and `stale_cooldown_max` and `stale_pending_max` too. It never names R-1262, and its Out of scope sends "The stale-session settings" to 62. So 61's session must build and test a machine whose parameters' defaults and bounds are only in a later part. The brief's test "nothing it needs is only in a later part" fails. R-1262 names only IDs that 61 holds (R-0718, R-0981, R-0982, R-1246, R-1289), so no cycle forces it into 62.

**Fix.** Move R-1262 to 61, a move only (about 838 tokens, which adds to open question 4). 61's Out of scope then keeps only the test obligations for 62. 62 lists R-1262 in its Reads under CB1 (a), for T-0314 and T-0317's bounds.

### CB4 (blocks): a test-only part can't fix the code it tests, and nothing says what happens when its test fails

**Files:** the Out of scope of `62-stale-tests.md` ("The machine itself (step 61)"), `64-stale-simulation.md` ("Changes to the machine itself (steps 61 and 63), unless the simulation finds the plan wrong, which stops for the owner"), `65-rolling-tests.md` and `66-enum-stale-tests.md` ("The features themselves (step 41/59)"); `rules.md`.

**What's wrong.** Before, the session that built a requirement also made its test obligations pass, fixing its own code until they did. Now 61, 41 and 59 merge after their own review without the obligations. When an obligation in 62, 64, 65 or 66 then fails because the earlier part's code falls short of its requirement, the part can't fix it (out of scope), can't leave it (`rules.md`: "Nothing is stubbed. No ... ignored tests"), and has no rule saying to stop. 64 covers only "the plan wrong", not a code bug.

**Options.** (a) Each test-only part's Out of scope, and one line in `rules.md`, say that a part split off for its tests fixes the code it tests wherever that code falls short of the requirement text it tests, and stops for the owner only when the plan itself is wrong. (b) The earlier part's PR stays open until its test part's PR passes, and the two merge together. That keeps one review over both, but holds two PRs open and blocks later steps. **Recommend (a).**

### CB5 (blocks): R-1085's "beside that notice" was cut from the notice it means

**Files:** `steps/50-readme-release.md` (first requirement), `steps/68-readme-notices.md` (last requirement).

**What's wrong.** In the old step 50, R-1250 ("The README shows this notice loudly, beside the managed function rows", line 435) is followed at once by R-1085 ("The README says this plainly, beside that notice. A call proves only the path it takes ...", line 441). The split ends 68 with R-1250 and starts 50 with R-1085. So 50's first requirement says "beside that notice", and its antecedent is in a file 50 doesn't read. The other "beside that notice" lines in 50 (R-1130, R-1197) still follow their notices in the same file.

**Fix.** Move R-1085 to the end of 68, or R-1250 to the start of 50, a move only. Recheck 68's and 50's Goals, Deliverables and the "68 to R-1085" wording in the PR body.

### CB6 (blocks): the open questions miss what decides whether the splits stand, and understate question 4

**File:** the PR body's open questions; `tools/budget.py`.

**What's wrong.**

1. **The splits depend on question 1, and the PR doesn't say so.** The owner chose to split "any step that still doesn't fit" after (a) and (b). Question 1 notes that at a 1M window "every step fits with room and 61 isn't over", but it doesn't say that the five splits, and with them CB1 and CB3 to CB5, then fall away. Both the old 14 (about 69k tokens with `rules.md`, `contracts.md` and (a) and (b)) and the stale core read by each part would fit easily. The owner needs to see that question 1 decides whether part (c) happens at all.
2. **The budget leaves out what every session spends before it reads a file.** That is the system prompt and tool definitions, CLAUDE.md and memory, and the agent's brief. `rules.md` sizes the whole session at about 30% of the window, so that overhead comes out of the same 60,000. The cap of 36,000 counts only the plan files, and the 24,000 margin is said to be "for code, tests, command output and a review's diff". I didn't measure the overhead; it isn't in the repo. It belongs in question 2 as its own term (measured once, or an allowance), or the question should say plainly that it's left out.
3. **Question 4 is put as "step 61 is over".** Counted as CB1 shows, 62, 63, 64 and 66 are over too, and 61 to 64 each need the same stale core. Option (b), a one-off larger share for 61, would then have to cover the stale group, 61 to 64, and 66 needs its own answer.

**Fix.** Reword the open questions. Ask the window first, and say per answer which splits stay. Add the session overhead to the margin question. Restate question 4 for the steps over the cap once CB1 (a) and CB3 are applied, with fresh numbers. **Recommend** that the coordinator brings the window question to the owner before the fix round redoes the splits, because its answer may remove them.

### CB7 (nit): `decisions_by_step.py` checks code spans against the whole plan, not each step

**Files:** `tools/decisions_by_step.py`, `tools/decisions_by_step.md`, the PR body ("Result per step ... 0 gaps").

**What's wrong.** A Decision's code span counts as held if it's in any step file, `contracts.md` or `rules.md`, so "in text" for step N isn't checked against step N's text. A Decision with no code span is checked only through the rule that approved changes are written in. My per-step version flags 492 (step, Decision) pairs. The ones I sampled are spans held in a sibling part (the CB1 class), the Decision's context, or provenance labels. I found none that is a rule missing from the binding step. The PR body's "Result per step ... 0 gaps" claims more than the script proves.

**Fix.** Check each binding step's own text, its Reads sections and the sibling blocks it lists (after CB1). Or word the PR body as what the script checks.

### CB8 (nit): `rules.md` line 3 doesn't cover step 03's Reads

**Files:** `rules.md` line 3, `steps/03-contracts-freeze.md`.

**What's wrong.** Line 3 allows "the sections of `proofs.md` and of INDEX's Decisions" a Reads list names. Step 03's list names INDEX's "Steps" and "Order", which aren't Decisions, and `budget.py` counts them. It changes nothing built, since "Starting a step" has every session read INDEX's step table anyway.

**Fix.** Line 3: "the sections of `proofs.md` and `INDEX.md` that the step file's Reads list names".

### CB9 (nit): tooling leftovers

- `tools/__pycache__/budget.cpython-314.pyc` and `check_proofs_split.cpython-314.pyc` are committed. Delete them and add `__pycache__/` to `.gitignore`.
- `budget.py` exits 1 on the head (61 over). `rules.md` "Changing the plan" now has every plan PR run it, so it fails until question 4 is settled. Say so in the PR body, or have it report an owner-approved exception once there is one.
- `check_moves.py` doesn't compare the manifest's `frame`, or the step text outside the requirements, which the splits rewrote by hand (Goal, Deliverables, End-to-end check, Context, Out of scope). I compared the frame (above) and read those sections for the split steps. 65 and 66 copy 41's and 59's "Context from other steps", and 41's and 59's still hold them; that's harmless. Add the frame comparison to the script, so the claim "only moves" covers it.

### CB10 (nit): the spares' table's upkeep rule now lives where nobody reads it

**File:** `proofs-history.md`, "The xid horizon's spares in one table".

**What's wrong.** It says "A later round that changes or adds such a statement or record updates its row here". The table moved to the history file, which no step, review or fix brief reads, so a later change to the spares' text in 61, 63 or their siblings won't update it. Its "steps 14, 20, 41, 50 and 59" also now means their parts too.

**Fix.** Either note in the table that it's frozen as of the split, with the step text as the source, or name it in the fix-round brief for the stale steps.

## The rule changes

Apart from CB8, `rules.md`, INDEX's coordinator prompt and the two briefs in `coordinator-briefs.md` say what the owner decided, the reading list instead of all of `proofs.md` and INDEX, plus what follows from (c): what a split number means, and a binding Decision joins a Reads list. Adding 67 and 68 to the owner's PRs is flagged as open question 6, which is fairly put. The coordinator-prompt and brief edits match `rules.md`. The design-pass brief still reads the whole of `proofs.md`; that isn't a step session, so it's right as it is.

## The open questions

Questions 1, 2, 3, 5 and 6 are the right questions and fairly put, with CB6's additions. Question 4 needs restating (CB6.3), and question 5 needs CB2's check. Missing: whether part (c) stands at all under question 1's answer (CB6.1), and the session overhead (CB6.2).

## Verdict

Blocks: CB1, CB2, CB3, CB4, CB5, CB6. Nits: CB7, CB8, CB9, CB10. CI green on `43cfcad`; every checker passes as the PR says. Not ready for the owner. CB6.1 should go to the owner first, since the window may make the splits, and with them CB1 and CB3 to CB5, unnecessary.
