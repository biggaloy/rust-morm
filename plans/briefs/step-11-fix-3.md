# Brief: step 11, focused fix 3 (review 3, the owner's answers)

Done: S11-11 fixed, main merged in, head `8da13c3`, CI green, R-0650 reworded, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-11-pool` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #15 (step 11, `morm::Pool`, branch `step-11-pool`, head `180b4d8`) is in: `plans/reviews/step-11-review-3.md` on origin/main. The owner took every recommendation: read INDEX Decisions "Step 11's review 3" and "Step 11's review 3 choices" (2026-12-17). Work on `step-11-pool` (`git checkout -B s11-fix3 origin/step-11-pool`, `git push origin HEAD:step-11-pool`, no force). This is a small, focused fix.

- **Merge main in first:** step 05 has merged. The only conflicts are in `crates/morm/Cargo.toml` and `Cargo.lock` (step 05's `chrono` and this PR's `deadpool` at the same spot): keep both, check `cargo metadata --locked`, regenerate `decisions_by_step.md` with its script, keep `budget.py` passing.
- **S11-11:** the refusal names the function the server actually refused among `current_setting`, `pg_control_system` and `pg_is_in_recovery`, each with its own reason and `GRANT`; when the server's message names none of them, it quotes the server and names no grant. A real-server test that revokes `current_setting(text)` and checks the message; correct choice 25's wording in the PR body.
- **The open question:** answered (a); the server's message stays in the error's text. Mark it answered in the PR body.
- **Plan text:** R-0650's wording only if it needs to change; no new IDs.

Keep the PR body short: a section for this round, own choices continuing from 29. Before reporting: `check_coverage.py --step 11 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for). Push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Report: head, CI, check results, how the finding was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of this fix (S11-11 and the merge of main); nothing blocking: the coordinator merges PR #15, marks step 11 done and deletes the branch.
