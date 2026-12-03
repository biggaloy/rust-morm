# Brief: PR #5's review 2 (the cap's check)

Done: `plans/reviews/context-budget-review-2.md` at `94473f8`, nothing blocks, CC1 to CC6 nits, 2026-12-04. Started 2026-12-04 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/context-budget-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for PR #5 (repo `biggaloy/rust-morm`, branch `plan-context-budget`, head `d91c121`). You did not write it. This is **review 2** under the owner's review cap (`plans/coordinator-briefs.md`, "Review cap" and "Review process"; INDEX Decisions "The review cap (2026-12-04)"): confirm review 1's blocking findings are dealt with, and look for anything blocking that remains. Grade every finding *blocks* or *nit*; nits go to the backlog, not a fix round.

Read on origin/main: `plans/reviews/context-budget-review-1.md` (review 1, CB1 to CB10), INDEX Decisions from "The context budget (2026-12-04)" to "Step 14's budget (2026-12-04)" (the owner undid the splits, confirmed a 1M window, allowed cross-step reads, chose subheadings in step 50), and the PR body and diff (`git diff origin/main...origin/plan-context-budget`).

Check:
- each of CB1 to CB10: fixed, or gone with the splits, as the PR body says;
- **nothing a builder must follow is lost:** run every check yourself (`check_proofs_split.py`, `check_moves.py origin/main`, `check_coverage.py` plain, with `--code` and per step, `decisions_by_step.py`, `check_step_refs.py`, `budget.py`) and read their code: do they prove what the PR says? Then sample at least ten steps, including 14, 20, 41, 50 and 59, reading each with only its Reads list: is every rule, bound and owner decision it must follow in what it reads? Anything a step must follow that only lives in `proofs-history.md` or in a file it doesn't read blocks;
- step 50's new headings change no requirement text, block or order;
- the rule changes (`rules.md`, the briefs, INDEX's coordinator prompt) say exactly what the owner decided;
- the open question (step 14 at 99% of the cap) is fairly put;
- CI green on the head.

Don't read or run `plans/models/` or `plans/wip/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Anything needing a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/context-budget-review-2.md`, committed to `main` (`git checkout -B cb-review-2 origin/main`, `git push origin HEAD:main`, no force), findings numbered `CC1, CC2, …` with grade, file, what's wrong, evidence and recommended fix. Push your notes at least every 15 minutes. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #5 is ready for the owner.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file. Nits go to `plans/backlog.md`. Blocking findings: a fix, then review 3 (the last full review).
2. If nothing blocks, PR #5 to the owner. Never merge without the owner's approval.
