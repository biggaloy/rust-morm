# Brief: the context budget (a plan PR before step 03)

Done: PR #5 at `43cfcad`, 2026-12-04, six open questions. Started 2026-12-04 (`isolation: worktree`, background, Opus, high effort). If its branch `plan-context-budget` isn't on origin with an open PR after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

You are restructuring the rust-morm plan so every step fits its context budget. Repo `biggaloy/rust-morm`. Read INDEX Decisions "The context budget (2026-12-04)" and "The review process (2026-12-04)" on origin/main, and `plans/plan-approved/rules.md` (lines 3, 47 and 77 are the rules at stake).

**The problem.** A step session reads `rules.md`, `contracts.md`, `proofs.md` and its step file, and the step-agent brief (`plans/coordinator-briefs.md`, "Step agent") also has it read INDEX's "Decisions since the split"; a review session reads the same plus the diff; each must stay under about 30% of the context window. Today `proofs.md` is 677 KB, INDEX 166 KB, and steps 14, 50, 20, 59, 41, 39 and 60 are 62 to 183 KB. Measure in tokens, not bytes (state how you count and what window size you assume, from what the repo or the briefs say; if nothing says, ask in the PR as an open question and use 200k tokens meanwhile).

**What the owner chose, to do in one PR** (branch `plan-context-budget` from origin/main, PR to `main`; no force):
- **(a) Split `proofs.md`.** Keep in `proofs.md` only what a step must follow: each proof's result and the rules, bounds and conditions the steps rely on. Move everything else, word for word, to a history file steps don't read (for example `plans/plan-approved/proofs-history.md`): the round-by-round records, the fix agents' choices, the spares' table, model and probe notes. Every sentence in `proofs.md` today ends up in exactly one of the two; show it by script.
- **(b) Reading lists.** Each step file gets a short "Reads" section naming the `proofs.md` sections and the INDEX Decisions entries it needs (by heading), and `rules.md` line 3 and the review rule (line 47) say a session reads its step's list instead of the whole of `proofs.md` and INDEX. Decide what each step needs from its requirements and the Decisions that changed it (INDEX names the steps each Decision touched). Owner decisions must still reach every step they bind: if a Decision changes a step's text, the step text already holds it; say per step how you checked that nothing a step must follow is only in a Decision it doesn't read.
- **(c) Split what still doesn't fit.** Then measure every step's full reading set (rules, contracts, its list, its step file) plus room for code and tests (state the margin you allow). For each step still over budget, split it into sub-steps by requirement groups, each with its own file, reading list and dependencies, keeping every R- and T- ID and its text, moving IDs between files only; update INDEX's step table and order and `manifest.json` so `check_coverage.py` passes.

**What must not change:** the text and meaning of every requirement and test obligation, `contracts.md`, and every owner decision. Show it: the manifest's per-ID text hashes match before and after (or explain each difference as a move only), and `check_coverage.py --step <each>` and plain give 0 problems. Don't edit INDEX's Decisions; you may edit its step table for (c).

**Open questions:** anything needing a choice the owner hasn't made (the window size, how to split a step, whether something counts as a rule or as history) goes in the PR body as an open question with options and a recommendation; do the recommended thing meanwhile and say so.

The PR body: what moved and why, the token table (every step's reading set before and after, against the budget), each split, the checks above with their output, your own choices numbered from 1, open questions. Keep it short; point to files for detail. Run CI to green on your final head and wait for it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: PR number, head, CI, checker totals, the token table's summary, the splits, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record the PR in the state file. Bring its open questions to the owner, with options and a recommendation.
2. One full independent review (Review round brief, graded per "Review process"), then fixes; then the PR to the owner for approval. Never merge without it.
3. Then step 03, with its reading list.
