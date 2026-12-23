# Brief: step 13, focused fix 5 (check 5's plan wording)

Done: head `89d034c`, CI green, no new IDs, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-13-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 5 of step 13's PR #24 (`plans/reviews/step-13-check-5.md`) is in on origin/main: the code is right; two plan-text gaps block. Read it and INDEX Decisions "Step 13's focused check 5" and "Step 13's check 5 choices" (2026-12-23). Work on `step-13-types` (head now `4d6c47b`; `git push origin HEAD:step-13-types`, no force). Take `origin/main` in first if the PR no longer merges cleanly. This is a small, focused fix, mostly plan text.

- **S13-20:** add the `time` crate's types (`OffsetDateTime`, `PrimitiveDateTime`, `Date`, `Time`) wherever the plan lists timestamp families or every type morm maps: step 41's family list (about line 71), step 13's R-1103, R-1213 (which T-0334 relies on), R-1207's and R-1302's cross-carrying wording, and the comment in `contracts.md` (about line 359). Search every step file and `contracts.md` for other lists that name chrono types only. If code or a test also lists families, make it agree.
- **S13-21:** T-0339's text says R-1305's test-only switch exists only under the test crate's own `cfg` flag, never as a cargo feature, a setting, a callable public function or an environment variable. If the branch already has such a switch, make it match.
- **S13-22:** R-1306 and T-0340 name `release.yml`'s Postgres matrix too.
- **S13-23:** R-0201 lists `_numeric` beside `_int2`, `_int4`, `_int8`, as the code accepts.
- **S13-24:** a quoted `"serial"` (and its kin `"bigserial"`, `"smallserial"`, `"serial4"`, `"serial8"`, `"serial2"`) is read as the unquoted name, as Postgres reads it, with a trybuild or unit test; R-1212 says so if its text lists spellings.

Step 41's reading set is at 179,534 of 180,000 tokens: keep `budget.py` passing; shorten R-1305's first sentence if you need room (the check found about 20 words to spare). Every change in the step files and `manifest.json` (`text` and `block`), and `coverage.md` if needed.

Keep the PR body short: a section for this round, your own choices continuing from 30. Before reporting: `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 5; nothing blocking: the coordinator merges PR #24 (merge commit, full head SHA), marks step 13 done and deletes the branch.
