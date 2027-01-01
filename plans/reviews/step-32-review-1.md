# Step 32, review 1 (deep): PR #41

- **PR:** #41, branch `step-32-proof-files`, head `16f6ecd` (parts 1 to 4). Scope: `git diff origin/main...origin/step-32-proof-files`.
- **Read:** `rules.md`, `contracts.md`, `steps/32-proof-files.md` and its Reads (`29-schema-ir.md` › Source of truth, `33-execution.md` › Commands and › Runtime guarantees), on the PR branch; INDEX Decisions "Step 32 built" to "Step 32's part 4" on origin/main; the PR body. `plans/models/` not read.
- **Reviewer:** independent; I didn't write any of it.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github` | 1315 requirements, 348 obligations, 0 problems |
| `check_coverage.py` (plain) | 0 problems |
| `check_step_refs.py` | 0 gaps |
| `budget.py` | 0 over the cap; step 32 at 18% |
| `decisions_by_step.py` | 483 Decisions, 0 gaps |
| CI on `16f6ecd` | green, both runs (push 52043301546, pull_request 52043308418), every job, integration on Postgres 15 to 18 over TCP and the socket |
| Local, Postgres 18.6 | `cargo test -p morm-migrate --all-features --test makemigrations`: 11 passed |
| Merge with PR #40 (`step-15-reads`, `c9d7256`) | `git merge-tree` of both heads: no conflict; on the merged tree the four plan tools pass (487 Decisions after #40's) and `cargo clippy --workspace --all-targets --all-features -D warnings` is clean. Shared files: `ci.yml`, `README.md`, `manifest.json`, `tests/tests/repo_policy.rs`, all merging by hunk. Either order works; the second PR should take main in and rerun CI. |

Probes: a throwaway test file beside `tests/makemigrations.rs` (its helpers copied), run on 18.6 and deleted, never committed (P1 to P8 below). Postgres 15, 16 and 17 couldn't be run here (only 18.6 is installed); CI covers the PR's own tests on them, and the findings below don't depend on the version except S32-10.

## Findings

### Blocking

**S32-1. blocks. R-0587 (Q5), choices 20 and 26. `crates/morm-migrate/src/makemigrations.rs` `morm_named`.** A column's rename renames a constraint that isn't that column's, when the user's own name part equals the column's name. Behaves wrongly.

- *What's wrong:* a `__CHK_` name's part is the check's own `name` from the model, not a column. `morm_named` reads the part from the name itself (`middle(name, old)`) and, when that part is a renamed column, carries it, whatever columns the constraint is on and whatever the model calls it. R-0587 says "the unique, index, foreign key and check names *of that one column*".
- *Evidence (P1, 18.6):* chain `CREATE TABLE t (id bigint PRIMARY KEY, price integer, amount integer, CONSTRAINT "__CHK_t_price__" CHECK (amount > 0))`; models rename `price` to `cost` by `was` and keep the check, still named `__CHK_t_price__`. The up is `RENAME CONSTRAINT "__CHK_t_price__" TO "__CHK_t_cost__"`, the column's rename, then `DROP CONSTRAINT "__CHK_t_cost__"` and `ADD CONSTRAINT "__CHK_t_price__" CHECK ((amount > 0))`, and lint refuses it (`table-scan:add_constraint`, a scan under ACCESS EXCLUSIVE). Without the carry the migration is the column's rename alone. A check named `price` *on* `price` (`CHECK (price > 0)`) is renamed the same way, though the model still names it `__CHK_t_price__`.
- *Fix:* carry a morm name only to a name the model declares for the table (the `targets` it already reads), and for a column's rename only when the object is on that one column (its `conkey` or `indkey`); add P1's two cases to `a_column_rename_carries_the_names_morm_gave_it`.

**S32-2. blocks. R-0590, choice 9. `makemigrations.rs` `managed` and `run`.** "Up reaches the models exactly" leaves out what the models declare beyond tables, so a migration that doesn't reach them is written, or nothing is. Behaves wrongly and misleads.

- *What's wrong:* `managed()` compares schemas, extensions and tables only. Database B also holds what the models make that the diff doesn't manage yet: each `serial` column's sequence and each column's enum type (from its labels).
- *Evidence:* P5: chain `n serial`, model `n bigserial`. `--plan` proves and passes; the up is `DROP DEFAULT`, `TYPE bigint`, `SET DEFAULT nextval(...)`, and on 18.6 the sequence stays `integer` with `seqmax` 2147483647 after `ALTER COLUMN ... TYPE bigint`, while `bigserial` makes it `bigint` (checked in psql). The bigint column fails at 2^31 in production. P8: chain enum `mood ('sad','ok')`, model labels `sad, ok, happy`: `Status::NoChanges`, which the CLI prints as "the models match the migration chain: nothing to write".
- *Fix:* compare the up's result with database B over everything B holds that the models declare (at least the sequences their columns own, with their type, and the enum types), and when the diff has no op for a difference, refuse naming it and the step whose op makes it, never `Planned`, `Written` or `NoChanges`. Tests for both cases.

**S32-3. blocks. R-0591. `makemigrations.rs` `differs`.** A down that can't put back a grant or a trigger is refused with a message that names nothing and gives no way on. Misleads; stops a developer.

- *Evidence (P2, 18.6):* chain with `GRANT SELECT (b) ON t TO probe_reader` and a table `u` with a hand-written trigger and a grant; models drop `t.b` and `u`; both lossy decisions answered `accept`. Refused, exit `2`: "the down doesn't return to the previous schema exactly: it still differs by objects the diff doesn't compare differ". Dropping a model's table that has a hand-written `updated_at` trigger, or a column with a column privilege, can never be written, and the message says neither which object nor what to do.
- *Fix:* name each object that differs (by `Schema` field and name: grant, trigger, policy, routine, view, sequence), and say how to go on: drop it in an earlier migration first, which depends on S32-4. Whether a dropped table's down should restore its grants and triggers instead is a design choice; if the fix round wants it, it's a question for the owner.

**S32-4. blocks. R-0949, R-0589, R-0595, README "Use this when" for `--empty`. `files.rs` `read_one`, `makemigrations.rs` `run` (`options.empty`).** A migration `--empty` writes can't be given its hand-written SQL. Misleads.

- *Evidence (P6, 18.6):* `--empty`, then `-- morm:step tx\nCOMMENT ON TABLE item IS 'x';` written into its `up.sql`: every later command refuses the chain, "the checksum in meta.json doesn't match its files, so one was edited or damaged: put it back, or repair the chain". `repair` and `refingerprint` are step 34's. The README says "`makemigrations --empty`: you write a migration's SQL by hand, such as a data fix", and gives no way to do it. Its `data_effect` and `down_data_effect` are written `none` before any SQL exists, so step 34's refusal of a lossy down (R-0951) would let a hand-written lossy down through, and the hand-written SQL is never proven.
- *Fix, a design question for the owner:* (a) `makemigrations` proves a chain's last migration that `--empty` wrote and whose files changed (up, down, up again, with rows, on scratch, as for its own), then writes its fingerprints, checksum and data effects (`lossy` for each direction, since hand-written SQL's effect can't be read); (b) leave it to step 34's `refingerprint`, with a loud README notice now that `--empty`'s migration can't be edited until then, and the "use this when" line saying so. Recommend (a): it keeps R-0589's "written only after the proof passes" for hand-written steps too, and S32-3's way on needs it.

**S32-5. blocks. R-0596, choice 2. `files.rs` `children`, `makemigrations.rs` `rebase_chain`.** The same change made on two branches is neither found as `diverged` nor fixable by `rebase-chain`, and the message says nothing about how to go on. Misleads; stops a developer.

- *Evidence (P3, 18.6):* the same column added on two branches, `-n a` and `-n b`, merged: `read_chain` refuses "0002_a and 0002_b have the same id 2d57f4e1e1a1f831", and `rebase_chain` returns the same error. Since the id ignores answers (R-1095), the two can also differ in their SQL (one answered `rename`, the other `drop`).
- *Fix:* recognise two migrations with one id and one parent as the same change on two branches: when their three files match apart from the folder, say to delete one; otherwise say they made the same change differently and to keep one and delete the other's folder (and its ledger row on a database that applied it). `rebase-chain` says the same rather than an error. A test for both.

**S32-6. blocks. R-0596, R-0949, choice 15. `makemigrations.rs` `rebase_chain`.** Renumbering refuses when the moved branch's folder names repeat, and can leave the chain half rebased. Behaves wrongly.

- *Evidence (P7, 18.6):* kept branch `0002_add_a`, moved branch `0002_migration`, `0003_migration` (no `-n`): "0003_migration already exists", every time, so `rebase-chain` can never fix this chain. By reading: each moved migration's `meta.json` is rewritten and its folder renamed before the next one's target is checked, so a collision on a later one (moved `0002_x`, `0003_migration`, `0004_migration` after one kept migration: `0003_x` moves, then `0004_migration` exists) leaves the first moved migration on its new parent and folder and the rest with their old `schema_before`. The chain is then no longer diverged, `rebase-chain` reports nothing to do, and the fingerprints are wrong, while its doc says "nothing is changed" when it refuses.
- *Fix:* work out every target first; move the folders through temporary names (or in an order that frees each target), and write the `meta.json`s only after every check passes. Test both layouts.

**S32-7. blocks. R-0595, R-0596. `files.rs` `read_all`, `write`.** The writer's own staging folder is read as a migration. Behaves wrongly after a crash.

- *Evidence (P4, 18.6):* a `.0002_x.writing` folder holding only `up.sql`, as a run killed while writing leaves it, makes every command refuse, "….writing isn't a whole migration"; a complete one (killed before the rename) is read into the chain as a migration from a hidden folder. `write`'s doc says "a stopped run never leaves half a migration".
- *Fix:* `read_all` skips folders whose names start with `.`, and `write` removes any stale `.*.writing` folder; a test of both.

**S32-8. blocks. R-0595, R-0596, choice 1. `schema.rs` `Schema::fingerprint`.** The fingerprint is the SHA-256 of the IR's `{:#?}` text, which isn't a stable format. Behaves wrongly across versions.

- *What's wrong:* `schema_before` and `schema_after` are checked on the live database by step 33's gate (R-0600), with whatever morm-admin is installed then. Any later change to an IR type (a field added, renamed or reordered by a later step), or a Rust release whose Unicode tables change how `Debug` escapes a character in a name, comment or definition, gives the same schema another fingerprint, so a pending migration written by an older morm-admin fails the gate. R-0596 says `format` exists so future tools can read old files. The fingerprint also covers the whole IR, while R-0600 says fingerprints cover only objects the chain manages; on database A that's everything, but step 33 can't restrict a live read to "the chain's objects" from a hash alone.
- *Fix:* a fingerprint written by a canonical writer of its own, field by field, with a version tag (such as `v1:` before the hex), and a test pinning the hash of a fixed `Schema`, so a change to it is seen. How step 33 limits a live read to what the chain manages (meta.json recording the managed objects' identities, or step 33 replaying the chain) needs the owner's choice, since it fixes what step 32 writes; recommend recording the managed object list beside the fingerprint.

**S32-9. blocks. R-0594, R-0619. `crates/morm-admin/src/cli/mgr/lint.rs` `lint`.** `mgr lint`'s statements aren't the pending migration's when a rename is in it. Misleads.

- *What's wrong:* `lint` plans `plan(diff(&before, &models))`, the bare diff; `makemigrations` plans the renames a `was` answers, and the names they carry, before the diff. R-0594 wires the chain into `mgr lint` so "its statement findings are the ops from that chain to the models", and R-0619 (reworded here) says its statements are the pending migration's.
- *Evidence, by reading:* a field with `was = "old"` gives `makemigrations` `rename_column`; `mgr lint` on the same project lints `drop_column` and `add_column`, so it reports a data-loss finding for a rename, and none of the rename's own.
- *Fix:* `mgr lint` uses `makemigrations`' planning with the renames `was` answers (and their carried names), leaving open candidates as the diff has them, and says so in its README section; a test with a `was` rename.

**S32-10. blocks. R-0602. `makemigrations.rs` `FEATURES`, `feature_refusals`.** `min_postgres` refuses only `uuidv7()` and `uuidv4()`. Behaves wrongly.

- *What's wrong:* models with `min_postgres = 15` can use, in defaults, checks, generated columns and indexes, functions and syntax newer than 15, which a scratch server of 18 accepts, so the proof passes and production refuses the migration. On 18.6: `casefold()` and `CHECK ... NOT ENFORCED` and `UNIQUE (a, b WITHOUT OVERLAPS)` (18), `uuid_extract_timestamp()` and `json_value()` (17), `any_value()` and `IS JSON` (16) all ran (P-psql). By the release notes none runs on 15; I couldn't run 15 to 17 here. `calls()` finds only function calls, so syntax isn't seen at all.
- *Fix:* a table of the functions and the syntax 16, 17 and 18 add that a model can use there, from each release's notes, with syntax matched outside strings and comments as `calls()` does, and a test per version. Alternatively, say plainly (loud README notice) that the check covers only the listed functions and that scratch should run `min_postgres`'s version; that weakens R-0602, so it's the owner's call.

**S32-11. blocks. R-1095. `decision.rs` `Object`, `tests/makemigrations.rs`.** Parts of R-1095 aren't built or have no test.

- Not built: R-1095's "any other kind" names `pg_get_ruledef` and `pg_get_statisticsobjdef`; `Object` has no rule and no statistics object, so an op can't declare a decision about either.
- No test: "a decision open in both directions is recorded for both" (`Direction::Both` appears in no test); and "any other kind's signature is the identity of `pg_identify_object`" for a trigger, an index, a constraint and a table's partition key (T-0210 covers functions, a view, a default and checks).
- *Fix:* add the two kinds; extend `decision_ids_hold_across_runs_and_change_with_their_source` (or a test of its own) with a `Both` decision, recorded once per direction, and with a trigger, an index, a constraint and a partitioned table, each changing ID with its source.

### Nits

**S32-12. nit. T-0209, R-0588.** The first run in `a_refusal_and_an_open_decision_together` returns before any decision is built (`run` returns on `refusals` before `decide`), so it shows exit `2` with a refusal but never that the run also has an open decision; the user meets it only after fixing the extension. Saying so, or listing the decisions beside the refusal, would make the test prove the "both" case.

**S32-13. nit. R-0594. `makemigrations.rs` `lint_refusals`.** A lossy decision is matched to its op by `d.id.contains(&t.name)`, a substring of the table name, and its answer is ignored (`let _ = a`). Harmless while every lossy op has its own decision, but fragile; match by the decision's object.

**S32-14. nit. R-1095. `decision.rs` `resolve`.** It runs `BEGIN READ ONLY … COMMIT` on the client it's given; called inside a transaction, as step 33's preflight may, the `COMMIT` ends the caller's transaction. Say so in its doc, or give it a form that takes a transaction.

**S32-15. nit. R-0595. `files.rs` `Meta::from_json`.** `data_effect` and `down_data_effect` are read as any text; step 34's refusal reads `lossy` and `irreversible`. Refuse a value that isn't `none`, `retires`, `lossy` or `irreversible`.

**S32-16. nit. `files.rs` `write`, `rebase_chain`.** No `fsync` of the files and the folder before and after the rename, so a power cut can leave an empty file in a folder that looks whole (the checksum then refuses it).

**S32-17. nit. `tests/makemigrations.rs`.** `a_refusal_and_an_open_decision_together` leaves its first folder, `morm-mm-t0209-<pid>`, in `TMPDIR` (seen after a local run); the others are removed.

**S32-18. nit. `crates/morm-admin/src/cli/mgr/makemigrations.rs`.** Ctrl-C at a decision prompt aborts the task, but the prompt's `spawn_blocking` thread stays in `read_line`, and the runtime's drop waits for it, so by tokio's documented shutdown the process doesn't exit until Enter or end of input (not run here). SIGTERM isn't handled, so a cancelled CI job leaves its databases to the next run's sweep (an hour).

**S32-19. nit. R-1095. `makemigrations.rs` `run`.** A list's `lines` are recorded with any answer; R-1095 says `meta.json` keeps them with an accepted list.

**S32-20. nit. PR body.** "End-to-end check" still says 8 tests passed (now 11), and "Owner decisions: None new" predates Q1 to Q6. The brief's choice numbers 6, 7 and 12 don't match the PR body's (what "up reaches the models exactly" compares is choice 9, `rebase-chain` is 15); reviewed by content.

## Checked and right

- **The guard:** `guarded` spawns the work, awaits its handle (a panic is caught), aborts and awaits it on a timeout or Ctrl-C, then awaits `Scratch::finish()` on every path; `makemigrations` uses one `Scratch` and sweeps at start; the CLI installs the Ctrl-C handler before the work first runs (current-thread runtime). `every_path_drops_the_runs_temporary_databases` passes locally and in CI. No database was left by any of my probe runs.
- **The proof can't be fooled by a broken down** through the ops: the down is compared with the whole schema before (grants, triggers, routines included, as P2 shows), rows' checksums over the kept columns after up and down, and the up again; a broken trigger fails the writes after the up.
- **Files:** fixed key order, sorted decisions, checksum over all three files (an edit to any, `down_data_effect` included, is refused); byte-identical output on a rerun in two copies of a chain (end-to-end test, passing here).
- **Decision IDs:** `search_path = pg_catalog` for every read; the sources R-1095 names for functions (`prosqlbody`), views, defaults, checks and domain checks; lists sorted; IDs quoted for the shell and `--decide` split at the last `=`; the migration id independent of answers.
- **Renames:** table renames carry `{table}_pkey`, owned sequences, 18's `NOT NULL` names and morm's names, and hand-written names stay, as the two rename tests show (S32-1 aside). Step 30's `_pkey` and not-null names: `pg_object_name` matches Postgres's `makeObjectName` (overhead, the longer name cut first, `pg_mbcliplen`), and `check_names` uses it.
- **`down_data_effect` (Q6):** each op kind's inverse gives the right effect (an added column's or table's down is `lossy`, a widening's down `lossy`, a lossy up's down `none`, a generated column's drop `none`); R-0595 and R-0951 say what the code writes. `irreversible` is never produced by step 30's ops.
- **`mgr lint` reads the chain**, its refusal and its README notice are gone, and R-0619's sentence matches (S32-9 aside).
- **README:** the three notices have what, when, what you give up and how to go on; every new call and flag has its "use this when" line (S32-4 aside).
- **INDEX:** every ID `manifest.json` changes (R-0587, R-0595, R-0619, R-0951) is covered by the Decisions entries for parts 2 to 4.

## Ready to merge?

No: S32-1 to S32-11 block. S32-4 and S32-8 need the owner's choice before the fix round can finish them; S32-10's alternative is the owner's too. S32-1, S32-2, S32-6, S32-7 and S32-8 would make the library behave wrongly, S32-2, S32-3, S32-4, S32-5 and S32-9 mislead a user, and none loses data on its own (S32-2's sequence stops inserts at 2^31 rather than losing rows).
