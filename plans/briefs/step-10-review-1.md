# Brief: step 10, review 1 (deep)

Done: `reviews/step-10-review-1.md` at `94d48e9`, S10-1 to S10-12 block, S10-13 and S10-14 nits, 2026-12-10. Started 2026-12-10 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-10-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 10 (config, TLS and connecting), PR #9 (repo `biggaloy/rust-morm`, branch `step-10-config`, head `ba6329b`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can, because later reviews only confirm fixes.

Scope: the whole PR (`git diff origin/main...origin/step-10-config`). Read `rules.md` (including "Independent review"), `contracts.md`, step 10's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entry "Step 10 built (2026-12-10)" and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 10's IDs: built as written, with tests that prove it; every setting, variable, bound and precedence rule; every refusal before a connection opens; TLS modes and their certificate checks on real servers (security matters here: a mode that claims to verify must verify).
- **The agent's own choices 1 to 16** are sound and don't contradict the plan, `contracts.md` or a decision; anything left for a later step is named in that step's text or in `contracts.md` (choice 11's interim `Db` and step 11, especially). New dependencies are justified and allowed.
- **Secrets:** no password or URL with a password reaches a message, log or `Debug` output.
- **Loud README notices and "use this when" lines** for anything opt-in or anything that silences a check; the shipped `morm.toml`'s `# WARNING:` lines.
- **Checks:** run `check_coverage.py --step 10 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `decisions_by_step.py`, `budget.py`; CI green on the head; the PR body accurate.

One question is with the owner (`search_path` behind PgBouncer's transaction mode): don't decide it, but note anything that bears on it. Step 04 (PR #8) runs beside this step; note any clash with it. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/step-10-review-1.md`, committed to `main` (`git checkout -B s10-review-1 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered `S10-1, S10-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #9 is ready apart from the open question.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answer on `search_path`; then review 2 (a check), review 3 only if needed; then the coordinator merges (step 10 isn't one the owner approves).
