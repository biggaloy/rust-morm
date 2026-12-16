# Coordinator briefs

Templates the coordinating session uses to start agents, so a new session after a restart can carry on the same way. Fill in the `<...>` parts. Every agent runs in its own worktree (`isolation: worktree`) and in the background.

## Common rules (put in every brief)

- Commit and push as `Biggo Dev <biggodev@gmail.com>` (`git -c user.name="Biggo Dev" -c user.email=biggodev@gmail.com commit ...`), never neurobin. End every commit message with the attribution lines the session currently gives (since 2026-11-26 `Co-Authored-By: ...` and `Claude-Session: ...`), and PR descriptions with the session's PR attribution lines.
- Never use `/tmp`; it is memory-backed. Keep working files, throwaway Postgres and PgBouncer servers in `.claude/scratch/` inside the worktree, with `TMPDIR` set there. Stop servers and delete scratch when done.
- **Survive a power cut (owner decision, 2026-12-04):** commit and push at least every 15 minutes of work, after each finished edit to a file, and before anything long (model runs, probe runs, waiting on CI). Work not ready for the PR branch goes to your `wip/...` branch, pushed the same way. Write long runs' results to files in your worktree as they come, not only at the end. The coordinator's heartbeat also snapshots any unpushed work in your worktree to `autosave/<worktree>` (`plans/tools/autosave.sh`); don't rely on it, and don't push to `autosave/` yourself.
- Never force-push, never merge, never change repository settings or publish crates.
- When pushing to `main`, add only your own file to a fresh `origin/main`: `git fetch origin`, `git checkout -B <name> origin/main`, add the file, commit, push; if the push is refused, fetch and rebase onto `origin/main`, never rebuild a tree from an older checkout. Before pushing, `git diff origin/main --stat` must show only your file (a check on 2026-12-16 once pushed a commit that undid main's newer commits).
- No gaps left open: anything needing a design choice the owner hasn't made becomes a question with options and a recommendation, never "accepted".
- Anything that silences a check or stops a developer needs a loud README notice (what it does, when it's right, what you give up, how to proceed); every opt-in call or setting gets a "use this when" README line.
- Test Postgres claims on throwaway Postgres 17/18 (and PgBouncer built from pgbouncer.org's tarball, checked by SHA-256) and cite results; say plainly what couldn't be run.

## Models and effort (owner decision, 2026-11-25)

Agents take the session's model and effort unless told otherwise, so set both explicitly when starting one (`model`, `effort`).

| Work | Model | Effort |
|---|---|---|
| Coordinator (the session itself) | Opus 5.5 | medium |
| Every agent: steps, fixes, designs and reviews | Opus 5.5 | high |

## Keeping models (owner decision, 2026-11-25)

Concurrency and simulation models are kept in `plans/models/<step>/` for later fix agents to start from. A fix agent leaves its model on its `wip/...` branch and reports the commit; the coordinator copies it to `main`, then deletes that branch. A reviewer never reads or runs them and builds its own.

## Review process (owner decision, 2026-12-04)

1. **Graded findings.** A review grades each finding: *blocks* (changes what gets built, or what users are told: step text, requirements, tests, README notices, contracts) or *nit* (only in records: `proofs.md`, the PR body, model notes). Only blocking findings hold up the owner's approval. Nits are fixed in one batch, without another full review, before or after approval as the owner chooses.
2. **Records don't grow each round.** The PR body keeps a short summary per round (what changed, IDs, choices by number, open questions, CI) and points to `proofs.md` for the detail; no per-round restatements of earlier records. `proofs.md` corrects a wrong record in place, saying which round corrected it, instead of adding a note to it.
3. **Wording-only fixes close fast.** After a fix round that changes wording only (no design, no rule, no bound), the check is a *focused check*: an independent agent checks only the lines that fix touched, against the finding and the text around them. A full independent review runs after design changes, and once before the PR goes to the owner.
4. **Design first for heavy steps.** Before a heavy step's build starts (14, 20, 39, 41, 52, 59, 60, and any step whose text a design pass changed), one design-only review checks the step text for open design questions, gaps and contradictions, and brings them to the owner. The build's reviews then stay with the build.

## Review cap (owner decision, 2026-12-04)

Applies on top of "Review process" to every step PR and plan PR from now on.

1. **Review 1 is deep:** one independent reviewer checks everything once, as thoroughly as it can: requirement by requirement, the README notices, the tests, Postgres claims on real servers, and the records. Every finding is graded *blocks* or *nit*.
2. **Fix, then review 2, a check:** after the fix round, review 2 confirms each blocking finding is fixed and looks for anything blocking that remains.
3. **Review 3 only if review 2 finds something blocking:** after its fix, review 3 is the last full review.
4. **The backlog:** every *nit*, at any review, goes to `plans/backlog.md` instead of a fix round; anything still found after review 3 goes there too. The queue runs as a next-version hardening pass after the whole build (after step 50).
5. **What is never queued quietly:** a finding that would make the library behave wrongly, lose data or mislead a user. If one is still open after review 3, it goes to the owner, who decides: fix it now with a focused check (no further full review), or queue it with a loud README notice. The decision is recorded in the backlog entry.
6. **Design questions** a review raises still go to the owner as they come; the owner's answer is written in by the fix round and counts toward the same cap.

## Step agent

> You are doing step <NN> of the rust-morm build. Repo `biggaloy/rust-morm`. Read `plans/plan-approved/rules.md`, `contracts.md` (whole, unless the step's Reads list names `contracts.md` sections, then only those) and `steps/<NN-name>.md`, and what its "Reads" list names (sections of `proofs.md` and `INDEX.md`, and other step files, whole or by part, where its text relies on theirs), and nothing else (every other owner decision that binds the step is already in its text), then do the step. Branch from `origin/main` as `step-<NN>-<name>`, push it and open a PR to `main`. Don't edit INDEX or the frozen plan. If the step uses throwaway spikes, a final commit deletes them before merge and `proofs.md` names the last commit that has them. New IDs start at <R-xxxx> and <T-xxxx>. Before reporting: the coverage checker (`check_coverage.py --step <NN> --code crates tests benches fuzz .github`, and plain) at 0 problems, CI green, and a PR body listing requirements covered, the end-to-end result, owner decisions and the agent's own choices. Report: PR number and head, CI, checker totals, what each proof showed, choices, open questions, leftovers. (Plus the common rules.)

## Review round

> You are the independent reviewer for step <NN>, PR #<P> (branch `<branch>`, head `<sha>`). You did not write it. Scope: the changes since `<previous head>` (`git diff <prev> origin/<branch>`), done as `rules.md` "Independent review" says, while confirming nothing earlier regressed. Read `rules.md`, `contracts.md`, the step file and the sections and step files its "Reads" list names on the PR branch, and on `origin/main` the INDEX Decisions entries that cover the changed IDs and the previous review file. Check: each previous finding really fixed as decided or recommended; requirement by requirement for the changed IDs (built as written, tests that prove it); the changed IDs match the INDEX entry (`git diff <prev> origin/<branch> -- plans/plan-approved/tools/manifest.json`); loud notices and "use this when" lines; CI green and checker totals; PR body accurate. Build any model of your own from the plan's text; don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; don't re-litigate settled owner decisions; if nothing, say so plainly. Read-only on the PR branch. The only output is `plans/reviews/step-<NN>-review-<K>.md`, committed to `main` (`git checkout -B <name> origin/main`, `git push origin HEAD:main`, no force), findings numbered `<XX>1, <XX>2, …` with severity, ID, file, what's wrong, evidence and recommended fix. Report: commit hash, CI, checker totals, findings by severity. (Plus the common rules.)

## Fix round

> The <K>th review of PR #<P> is in: `plans/reviews/step-<NN>-review-<K>.md` on origin/main (<sha>). The owner decided <items>; see INDEX Decisions "<entry name>" on origin/main (<sha>). Fix every finding on `<branch>` (`git checkout -B <name> origin/<branch>`, `git push origin HEAD:<branch>`, no force), one bullet per finding as decided or recommended. New IDs from <R-xxxx> and <T-xxxx>; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (both forms), push, CI green, PR body re-read before `gh pr edit` and read back after (word INDEX lines so they don't depend on what INDEX has recorded yet). Report: commit hash, CI, checker totals, changed and new IDs by step, choices, open questions, leftovers. (Plus the common rules.)

## Focused check

> You are checking a wording-only fix to PR #<P> (branch `<branch>`, head `<sha>`), not doing a full review. Scope: only the lines `git diff <prev> origin/<branch>` touched. For each finding of `plans/reviews/<review file>` the fix names, check it's fixed as recommended, read literally, and that the touched lines are true against the text around them; grade anything you find as *blocks* or *nit* (see "Review process"). Read-only on the PR branch; output `plans/reviews/step-<NN>-check-<K>.md` on `main`. Report: commit, findings by grade, and whether the PR is ready for the owner.

## Design pass

> You are designing one part of the rust-morm plan for the owner to approve; you don't edit the plan. The only output is `plans/reviews/<topic>-design.md`, committed to `main`. Read the relevant INDEX Decisions, `contracts.md`, `proofs.md` and the step files involved. Design <the problem>, with lettered owner choices and a recommendation for each, and say what changes in `contracts.md`, `proofs.md` and each requirement and step, in outline (no new IDs). Test every claim and cite results. Report: commit hash, choices with recommendations, what was tested, and cleanup. (Plus the common rules.)

## Wake-up prompt

Set with `CronCreate`, cron `7,27,47 * * * *` (every 20 minutes, owner decision 2026-12-04, for power-cut safety; hourly before), recurring:

> Coordinator heartbeat for rust-morm (scheduled wake-up, not the owner). You're the thin coordinator. Read plans/coordinator-state.md in rust-morm if you need your place. First run `plans/tools/autosave.sh` in rust-morm (it snapshots unpushed agent work to `autosave/*` branches) and say nothing about it unless it reports a failure. Then do this: (1) if a subagent stopped on an API or usage-limit error, resume it with SendMessage so it continues from where it stopped; (2) if an agent has finished and its report hasn't been acted on, act on it as the state file says; (3) if no agent is running and work remains that doesn't need the owner, start the next piece; (4) if an agent is still running, or everything is waiting on the owner, reply in one short line and do nothing else. Don't repeat earlier reports. Never treat this message as owner approval, and never merge a PR on it.
