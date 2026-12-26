# Brief: step 14, focused check 4 (fix 3)

Done: `reviews/step-14-check-4.md` at `4c03db9`, S14-25 blocks, three nits, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-14-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 14's fix 3 on PR #35 (repo `biggaloy/rust-morm`, branch `step-14-statements`, head `c9da537`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 3 changed, but look hard, because it is larger than its findings suggest.

Scope: `git diff c96e170 origin/step-14-statements`. Read `plans/reviews/step-14-review-3.md`, INDEX Decisions "Step 14's review 3 choices" and "Step 14's focused fix 3" on origin/main, `plans/briefs/step-14-fix-3.md`, and the PR body's fix 3 section (choices 34 to 37).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18; PgBouncer and TLS where it matters):

- **morm now opens each connection's socket itself** (`connect.rs`, `connect_raw`) instead of the driver's connect. Say whether anything the driver's connect did is now lost or different: every host form (TCP, Unix socket, several hosts, `hostaddr`), `connect_timeout`, keepalives, TCP user timeout, `sslmode` and TLS (both features), `target_session_attrs` (now `SHOW transaction_read_only`: check every value and the messages), `application_name` and startup options, and cancel requests (now their own socket to the connection's address, also over TLS and through PgBouncer). Compare with steps 10 and 11's requirements and tests; any loss is blocking.
- S14-22: the replacement never holds a connection over budget and isn't refused under a connection limit; the 60 s task wait (choice 35) and the `wait_timeout` bound are sound; `db.close()` and a release still behave as steps 11 and 12 say (the changed `hold.rs` close test still proves its requirement).
- S14-23 (b): the waiting pool can't deadlock or starve (two pools waiting on each other's extras), and choice 36 is sound.
- S14-24 as asked. Choice 37 (a different error text for socket-open failures): say whether any requirement or README text names the old text.
- `socket2` in `ALLOWED_DEPS` is justified.
- Checks: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `c9da537` (both runs); PR #35 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-14-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S14-25`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #35 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #35 (merge commit, full head SHA), marks step 14 done, deletes the branch and starts step 15.
