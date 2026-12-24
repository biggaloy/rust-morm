# Brief: step 08, focused fix 2 (review 2's S8-11, S8-12)

Done: head `6e6eea0`, CI green, no IDs changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-08-groups` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-08-review-2.md` and INDEX Decisions "Step 08's review 2" and "Step 08's review 2 choice" (2026-12-24) on origin/main. Work on `step-08-groups` (head now `7bca89d`; `git push origin HEAD:step-08-groups`, no force). If another PR has merged into main, take `origin/main` in first (merge, never rebase), keeping `budget.py` passing (step 41 at 179,964 of 180,000). This is a small, focused fix.

- **S8-11:** in the README's "Groups" bullet, `contracts.md`'s "A model's mask types", proof 3's narrowed sentence (keep `check_proofs_split.py` passing) and `Mask::with`'s rustdoc, limit "a global group sets nothing, as `from_names` takes its name" to models with scoped groups, and say what a model with no groups does (`with`/`|` set nothing; `from_names` takes only `sudo`). The README bullet must agree with the notice below it. Keep `contracts.md`'s change within step 41's budget (step 41 skips the groups section, but check which section this sentence is in).
- **S8-12:** add the three ui lines review 2 lists to `group_mask_on_another_model.rs` (each new `|` form refusing another app's group) and regenerate its `.stderr`.

No new IDs. Keep the PR body short: a section for this round, your own choices continuing from 14. Before reporting: `check_coverage.py --step 08 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, `check_proofs_split.py`, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 2; nothing blocking: the coordinator merges PR #31 (merge commit, full head SHA), marks step 08 done and deletes the branch.
