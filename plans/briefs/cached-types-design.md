# Brief: design pass, cached reads that decode by an old type (S15-36)

Started 2027-01-02 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/cached-types-design.md` isn't on `origin/main` after a restart, resume or restart it with the brief below.

---

You are designing one fix for the owner to approve; you don't edit the plan or any PR. The only output is `plans/reviews/cached-types-design.md`, committed to `main`. Read `plans/reviews/step-15-check-4.md` (S15-29, S15-30 and S15-36 above all), the INDEX Decisions and step 14 and 15 texts it names (R-1309, R-0716, R-0982 and others), `contracts.md`, and the code on main and on `step-15-reads` (`2f623d95`).

The problem, in step 14's code on main: behind PgBouncer, when a column's type changes and PgBouncer then prepares a cached statement on a new server session, Postgres returns rows of the new type with no error, and morm decodes them by the type it learned before: `integer` to `bigint` fails on every read, `double precision` to `bigint` silently returns wrong values. Reproduce it first, on 15 to 18 and both PgBouncers, and map every path that can meet it: model reads, `RETURNING`, streams, raw SQL, `.custom_plan()`, statements in transactions, and direct connections if any can.

Design how no read ever returns a wrong value. Compare at least:
- casting result columns to their built types in morm's select lists (what it does to plans, index-only scans, `SELECT` lists, `expr` columns, custom types, domains, and R-1309's decoding);
- having Postgres describe the result in the same round trip as each run (a portal `Describe` in the pipeline, through the driver, a wire-level hook such as `wire.rs`, or an upstream change), and checking it before decoding;
- checking each value's length or format at decode, and what that can't catch;
- anything cheaper you find.

For each: what it closes and what it leaves, raw SQL included; cost per read measured (round trips, bytes, time against plain tokio-postgres, allocations); what the user sees after a type change; the effect on prepared-statement reuse; how much code; which requirements and steps change, in outline (no new IDs). Also say whether user values bound as parameters have the same problem when a parameter's type changes. Prototype the best one or two in scratch and test them.

End with lettered owner choices and a recommendation, and whether it should go in before PR #40 merges or as its own PR after. If raw SQL can't be fully closed, say exactly what's left and what the README must say. Test every claim and cite results; say plainly what couldn't be run.

Don't start subagents. Don't read or run `plans/models/`. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Report: commit hash, the choices with recommendations and costs, what was tested, cleanup.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.


---

## After it reports

Bring the choices to the owner; then build it as the owner decides.
