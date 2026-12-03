# Brief: the context-budget PR's review

Done: `plans/reviews/context-budget-review-1.md` at `c784df9`, CB1 to CB6 block, CB7 to CB10 nits, 2026-12-04. Started 2026-12-04 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/context-budget-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for PR #5 (repo `biggaloy/rust-morm`, branch `plan-context-budget`, head `43cfcad`), which restructures the plan so each step fits its context budget. You did not write it. Read INDEX Decisions "The context budget (2026-12-04)" and "The review process (2026-12-04)" on origin/main, `plans/briefs/context-budget.md` (what was asked), the PR body, and the diff (`git diff origin/main...origin/plan-context-budget`).

Check, and grade every finding *blocks* or *nit* as "Review process" in `plans/coordinator-briefs.md` says:

- **Nothing a builder must follow is lost.** Run the PR's own checks yourself (`check_proofs_split.py`, `check_moves.py`, `check_coverage.py` plain, with `--code`, and per step, `decisions_by_step.py`) and read their code: do they prove what the PR says? Then sample on your own: for at least ten steps, including 14, 20, 41, 50, 59 and the new 61 to 68, read the step file with only its Reads list and ask whether every rule, bound and owner decision it must follow is in what it reads. Look hardest at what moved to `proofs-history.md`: anything a step must follow that only lives there is a blocking finding.
- **The splits are sound.** Each new step (61 to 68) has a coherent requirement group, its own Reads list, and dependencies that let it be built and tested in order; nothing it needs is only in a later part; INDEX's step table, order and "Can run beside" lists are consistent (no dependency path between steps that run beside each other).
- **The rule changes** in `rules.md`, INDEX's coordinator prompt and `coordinator-briefs.md` say exactly what was decided, no more; the `check_coverage.py` placement change (choice 6) doesn't let a real coverage gap through.
- **The token table:** the method is stated and applied consistently; the numbers match a re-measure of a few steps.
- **The open questions** (window size, margin, token estimate, step 61 over the cap, the checker change, owner approval of 67 and 68): are they the right questions, fairly put, and is anything missing that the owner must decide?
- CI green on the head.

Don't read or run `plans/models/` or `plans/wip/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/context-budget-review-1.md`, committed to `main` (`git checkout -B cb-review-1 origin/main`, `git push origin HEAD:main`, no force), findings numbered `CB1, CB2, …` with grade, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #5 is ready for the owner.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record the review in the state file. Blocking findings: a fix round (with any owner answers), then a focused check or full review as "Review process" says. Nits only: fix in one batch, then the PR to the owner.
2. Never merge without the owner's approval.
