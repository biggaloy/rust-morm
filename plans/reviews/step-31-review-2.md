# Step 31, review 2 (check of fix round 1): PR #39 at `6c92e92`

This is review 2 of step 31 (`lint`), PR #39, branch `step-31-lint`, head `6c92e92`, under "Review cap": a check of fix round 1. Scope: `git diff d597519 origin/step-31-lint`.

**Read on `origin/main` (`e3d65aa`):**
- `reviews/step-31-review-1.md`
- INDEX Decisions "Step 31's review 1", "Step 31's review 1 choices" and "Step 31's fix round 1"
- `briefs/step-31-fix-1.md`
- `coordinator-briefs.md`

**Read on the PR branch:**
- the changed code and tests
- `README.md`'s lint notices
- `contracts.md`'s `morm-admin` layout
- R-0263, R-0619 and R-1315 (step 31), R-1273 and R-1275 (step 10), and R-0594 (step 32)
- step 33's "How it fits together"

**Also read:** the PR body's fix round 1 section (choices 19 to 24).

`plans/models/` wasn't read or run. Settled owner decisions aren't re-opened.

**Postgres runs.** Throwaway Postgres 18.6 and 17.11 ran in this worktree's `.claude/scratch/`, with sockets under `~/.claude/scratch/`.
- **The PR's own tests passed on both:**
  - `cargo test -p morm-migrate --all-features --test lint`: 4 passed;
  - the `lint` unit tests in `morm-migrate`: 7 passed;
  - `cargo test -p morm-admin --features postgres-tests --bins lint`: 4 passed;
  - `cargo test -p morm-admin --test binary`: 5 passed.
- **Probes run on both:** an SQL probe compared `Sizes::read`'s row estimate, copied from `lint.rs`, with `EXPLAIN`'s own estimate (S31-2 below). Shell probes ran the built `morm-admin` (S31-7 and S31-11 below). A throwaway Rust test, kept local and deleted, ran `Sizes::read`, `diff`, `statements` and `by_size` on a partitioned table (S31-15).
- **15 and 16 weren't run locally.** Only 17 and 18 are installed here, and the permission system refused my attempt to fetch the Postgres 15 and 16 sources. CI runs the PR's tests on 15 to 18. Its log on `6c92e92` shows `sizes_estimate_an_unanalyzed_table_from_its_pages`, `each_schema_rule_fires_on_its_fixture_and_stays_quiet_on_the_others` and `lint_reports_the_pending_migration_and_with_url_only_big_tables` passing in all eight integration jobs (15 to 18, tcp and unix). The `EXPLAIN` comparison wasn't run on 15 or 16.

## Summary

**Blocks: 3 (S31-15 to S31-17).** S31-16 and S31-17 are design questions for the owner.

- **S31-15 misleads (R-0619, S31-4's fix):** with `--url`, a finding on a partition is always kept. stderr also says `--url`'s database "has no table" for that partition, "so it isn't at the chain's state". That is false when `--url` names the right database. The cause: `Sizes::read` leaves partitions out, while the chain's schema has them as tables.
- **S31-16 behaves wrongly; design question (R-0263, choice 21):**
  - The owner chose S31-6 (c). That option is (b) plus text types, and (b)'s words include "or a plural of one" and "`api` followed by `key` or `keys`".
  - As built, plurals never match. So `passwords text`, `refresh_tokens text[]`, `api_keys jsonb` and `client_secrets jsonb` aren't reported.
  - R-0263's new text and the README now say `max_tokens` doesn't match by its words.
- **S31-17 contradicts step 33; design question (contracts.md, S31-7's fix):** the new contract says every command that reads `[migrations] dir` resolves it against `cargo locate-project --workspace`. It says this resolution never uses the current directory or the loaded `morm.toml`'s folder. Step 33 says `migrate`, `rollback`, `status` and `purge` run from `morm-migrations/` alone, "so a production host needs `morm-admin` and no Rust toolchain". With no cargo, or outside a workspace, that lookup fails (tested).

**Nits: 3 (S31-18 to S31-20)**, for `plans/backlog.md`.

**Each of review 1's findings:**

| Finding | Fixed as decided? | Tests fail on the old code? |
|---|---|---|
| S31-1 | yes | yes |
| S31-2 | yes (see below) | yes |
| S31-3 | yes | yes |
| S31-4 | yes, but see S31-15 | yes |
| S31-5 (a) | yes | yes |
| S31-6 (c) | partly: see S31-16 | yes, for what it does |
| S31-7 (b) | yes for `lint` (see below), but see S31-17 | yes (the member-folder and nested-folder cases) |
| S31-8 | yes | (README) |
| S31-9 | yes | (step text; T-0320 already expected `[lint]`) |
| S31-10 | yes | yes |
| S31-11 | yes (see below) | yes |
| S31-12 | yes | yes |
| S31-13 | yes | (step text) |
| S31-14 | yes | (PR body) |

"Fail on the old code" was judged by reading each test against `d597519`'s code, where review 1's probes had shown the old behavior. Two cases:
- In `the_migration_chain_is_found_from_a_member_and_with_morm_config`, the case run from the workspace root with `MORM_CONFIG` would also pass on the old code, since the root is the current directory there. The member-folder and `app/src` cases wouldn't.
- The other tests assert the exact keys or outcomes the old code got wrong.

Nothing else the fixes changed breaks an earlier step-31 requirement:
- R-1273 now lists `[lint]`.
- R-1275's table list ends "among them", so it isn't stale.
- Bare `morm-admin` still loads the config, so step 10's T-0298 and T-0322 hold (choice 23).
- Step 28's manifest is unchanged this round.
- Step 32's R-0594 now names `chain()` and both tests, which exist under those names.

The exception is S31-17, against step 33.

**Checks (on the PR head):**
- `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain: 1 problem each, "R IDs aren't contiguous". There are 1309 requirements and 346 test obligations. This is the expected one: PR #35 is still open and main isn't in.
- `check_step_refs.py`: 224 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap. Step 31 is at 23,789 (13%), step 10 at 66,209 (37%) and step 32 at 31,053 (17%).
- `decisions_by_step.py`: 447 Decisions, 1183 bindings, 0 gaps.
- Changed IDs: R-0263, R-0619 and R-1315 (31), R-1273 (10) and R-0594 (32), all in `manifest.json`. That matches INDEX "Step 31's fix round 1". `coverage.md`'s truncated rows are unchanged, since each text's prefix is.

**CI on `6c92e92`:** both runs (push 51892812078, pull_request 51892814482). 24 jobs pass in each, including integration, pooler and standby on 15 to 18. Two fail:
- `coverage`, only on "R IDs aren't contiguous";
- the `ci` summary job, because `coverage` failed.

A third push run on the same commit, 51892347472, has the same result.

**PR body:** accurate for the fix round section, apart from S31-18's claim. Earlier sections weren't updated (S31-20).

**Ready?** No. Apart from the contiguity check, PR #39 is ready once S31-15 is fixed and S31-16 and S31-17 are answered and fixed.

## The four questions in the brief

### S31-2's row estimate (choice 19) against Postgres's own

The probe made these tables with autovacuum off: analyzed, unanalyzed, TOAST-heavy, typmod, fillfactor, emptied-and-refilled, tiny, partitioned (with an analyzed, an unanalyzed, an empty, a sub-partitioned and a foreign partition) and a materialized view. Each estimate is compared with `EXPLAIN SELECT * FROM t`'s estimate. 17.11 and 18.6 gave identical numbers:

| Table | Real rows | `Sizes::read` | Planner | Bytes | Judged at the defaults |
|---|---|---|---|---|---|
| `fresh` (never analyzed, PK before rows) | 50,000 | 55,284 | 55,284 | 3.4 MB | big |
| `grown` (analyzed at 1,000, grown to 60,000) | 60,000 | 54,167 | 54,167 | 4.0 MB | big |
| `empty_then` (analyzed empty, then filled) | 30,000 | 30,058 | 30,058 | 1.1 MB | big |
| `toasty` (never analyzed, `STORAGE EXTERNAL`) | 3,000 | 2,540 | 2,540 | 41.7 MB | big, by bytes |
| `mv` (materialized view, never analyzed) | 20,000 | 32,640 | 32,640 | 1.1 MB | big |
| `typmod` (`char(1)`, `varchar(255)`) | 30,000 | 13,855 | 2,282 | 1.4 MB | big (the planner would say small) |
| `ff` (`fillfactor = 50`) | 30,000 | 60,116 | 30,058 | 2.2 MB | big (S31-18) |
| `sparse` (20 nullable `bigint`s, all `NULL`) | 40,000 | 9,114 | 9,114 | 1.8 MB | **small** |
| `refilled` (59,999 of 60,000 deleted, `VACUUM`, refilled) | 60,000 | 1 | 1 | 2.2 MB | **small** |
| `tiny` (1 row) | 1 | 255 | 2,550 (10-page floor) | 8 kB | small |
| `p`: `p1` analyzed, `p2` and `p4a` not, `p3` empty, `pf` foreign | 45,000 | 48,456 | 52,771 | 2.1 MB | big |
| partitioned, no partitions | 0 | `NULL`, read as 0 | 0 | — | small |
| partitioned, only a foreign partition | 0 local | `NULL`, read as 0 | 2,560 | 0 | small |

**Where it differs from the planner:**
- **The never-analyzed density, the analyzed density scaled to pages now, and each partition leaf:** it matches the planner exactly.
- **Typmod widths:** it differs as choice 19 says. It reads `varchar(255)` as 32 bytes, and the planner reads it as 145. So it estimates more rows than the planner does.
- **The 10-page floor:** also as choice 19 says. Only tiny tables and empty partitions are affected (`p3`: 0 against 2,040).
- **Fillfactor:** on 17 and 18 the planner also scales the density by the table's fillfactor, and `Sizes::read` doesn't (S31-18). That over-counts, so it errs toward reporting.
- **Foreign partitions:** they count nothing, as choice 19 says. A rewrite of the parent doesn't rewrite remote rows, so that is right.

**Can a big table still be judged small?** Yes, in two cases, both under 10 MiB, and the planner is wrong in both the same way:
- **Rows narrower than the width guess:** `sparse`, 40,000 rows read as 9,114. Its rows are almost all `NULL`, so they are far narrower than the guess.
- **A stale count:** `refilled`, 60,000 rows read as 1. Its last `VACUUM` counted almost no rows on pages that were then refilled. This lasts until autovacuum's next analyze, which comes within about 50 changed rows when autovacuum is on.

R-0619 now says "estimated as the planner does". The README notice says the estimate "can be off until the table is analyzed" and says to run `ANALYZE`. So this is what the owner chose (row estimate from its pages), said loudly, and not a finding. TOAST-heavy tables are caught by bytes, which include TOAST.

### S31-6 and plurals (choice 21)

Choice 21 isn't what the owner's (c) says. Review 1's (c) is "(b), and only on columns whose type can hold a secret". Its (b) reads: "It fires when a word is `password`, `token` or `secret`, or a plural of one, when a word `api` is followed by `key` or `keys`, or when a word is `apikey`."

INDEX's summary "whole-word matching on text columns only" and the fix brief's list both leave the plural out. The brief's "`max_tokens` (quiet)" comes from review 1's list of false hits. There, `max_tokens` is a column that holds no secret, and under (c) a `max_tokens integer` is quiet by its type, not by its word.

So plurals should fire. As built:
- `passwords text`, `refresh_tokens text[]`, `api_keys jsonb` and `client_secrets jsonb` are missed;
- the step text now writes the miss into R-0263 ("`max_tokens` don't");
- the fixture has a `max_tokens text` that is quiet.

The INDEX record and the brief left the plural out, so I've raised this as a question rather than a plain fix (S31-16), with a recommendation.

### S31-7: `cargo locate-project --workspace` as the root

Run with the built `morm-admin`:

| Where | Result |
|---|---|
| A folder in no Cargo project | exit 1: cargo's "could not find `Cargo.toml`", then "`morm-admin mgr lint: cargo locate-project --workspace: exit status: 101`" |
| No cargo on `PATH` (`CARGO` unset), or `CARGO` naming no file | exit 1: "`cargo locate-project --workspace: couldn't start it: No such file or directory`" |
| A single package, no `[workspace]`, run from `sub/` | the root is the package's folder. With no `morm-migrations/` the empty-chain line names `<package>/morm-migrations`. With `morm-migrations/0001_init/` it refuses ("holds migrations"), exit 1 |
| A single package, run from `sub/`, with `MORM_CONFIG` naming a `morm.toml` outside the project | still the package root's `morm-migrations/`: refused |
| A workspace member, a nested folder, or `MORM_CONFIG` elsewhere | refused (the PR's binary test, passing on 17 and 18) |

**For `mgr lint`, Q6 (a)'s refusal can't be bypassed through the root lookup.** Every case either finds the workspace root or stops with exit 1 before linting. `mgr lint` needs cargo anyway, to build `morm-mgr`.

Two cases remain, and each is the user's own explicit choice:
- an absolute `[migrations] dir` that names another folder;
- a project whose migrations aren't at the root's `[migrations] dir`.

In both, the empty-chain line names the folder it read, as the owner's (b) with (c)'s line asked.

What doesn't hold is the contract's reach beyond `lint` (S31-17). An installed `morm-admin` on a host with no cargo or no workspace can't resolve `[migrations] dir` at all under it.

### S31-11 and choice 23: help beside a broken `morm.toml`

Run in a folder whose `morm.toml` holds `[pol]`:
- **Exit 0 with usage:**
  - `--help`, `-h` and `help`;
  - `mgr --help`, `mgr -h` and `mgr help`;
  - `mgr lint --help`, `mgr lint -h` and `mgr lint --url x --help`.
- **Exit 0 without loading the config:** `--version`.
- **Exit 1 with their own message and no config error:** the unknown commands `bogus` and `mgr bogus`, and `mgr lint --bogus`.
- **Exit 1 on the config, as choice 23 says:** bare `morm-admin`, bare `mgr` and `mgr lint`.

`--help` works the same with `MORM_CONFIG` naming a missing file, and with `MORM_LINT_BIG_TABLE_ROWS=abc`.

The one gap is `mgr lint help`, which is refused as an unknown argument. The contract and `cli.rs`'s doc say `help` works "at any level" (S31-19).

## Findings

### S31-15 (blocks) R-0619, S31-4's fix: a partition's finding is kept under `--url` and named as missing from the database

- **Files:** `crates/morm-migrate/src/lint.rs`, `Sizes::read` (`WHERE ... AND NOT c.relispartition`) and `by_size`; `crates/morm-admin/src/cli/mgr/lint.rs`, `report`.
- **What's wrong:**
  - The catalog reader puts each partition in `Schema::tables`, and the diff makes ops on partitions (R-1175's keys, indexes on a partition). So the chain's schema has `public.p1`.
  - `Sizes::read` records only top-level tables, so the `--url` database "has no" `public.p1`.
  - `by_size` then keeps every lock or rewrite finding on a partition, whatever its size. It also puts the partition in `missing`, and `report` prints "`--url's database has no table public.p1, which the migration chain has, so it isn't at the chain's state; that table's findings are kept`".
- **Evidence:** on 18.6 and 17.11, the probe ran with the chain at `p PARTITION BY RANGE (k)`, `p1 PARTITION OF p` holding 50 rows, and the models adding `CREATE INDEX p1_k ON p1 (k)`. The `--url` database was the chain's own. The results:
  - `Sizes::read` gave only `public.p` (`rows: 204, bytes: 8192`);
  - `statements` gave `table-scan:create_index public.p1.p1_k`, sized by `public.p1`;
  - `by_size` kept it, with `missing: [public.p1]`.
- **Effect:** misleads. It tells the user `--url` names a database that isn't at the chain's state, when it is. It also reports a scan of a 50-row partition as if the partition were big. The README notice's "check that `--url` names the right one" sends the user looking for a wrong database that doesn't exist.
- **Fix:**
  - `Sizes::read` also records each partition by its own size: a leaf by its own estimate and `pg_total_relation_size`, and a sub-partitioned partition by its leaves'. The partitioned table keeps the sum of all its leaves.
  - A test: with `--url` naming the chain's database, a finding on a small partition is left out, and `missing` is empty; one on a big partition is kept.

### S31-16 (blocks, design question) R-0263, choice 21: plurals of the secret words don't match

- **Files:**
  - `crates/morm-migrate/src/lint.rs`: `SECRET_NAMES` and `secret_word`;
  - `crates/morm-migrate/src/lint/tests.rs`: the `max_tokens text` fixture;
  - R-0263 in `steps/31-lint.md` and `manifest.json`;
  - `README.md`, "## Lint".
- **What's wrong:**
  - The owner chose S31-6 (c), which is review 1's (b) on text types. (b)'s words are "a word is `password`, `token` or `secret`, or a plural of one, when a word `api` is followed by `key` or `keys`, or when a word is `apikey`".
  - As built, a word must equal `password`, `token`, `secret` or `apikey`. So none of these is reported: `passwords text`, `refresh_tokens text[]`, `access_tokens jsonb`, `api_keys jsonb`, `apiKeys text` and `client_secrets jsonb`.
  - R-0263's new text writes the miss in ("so `apiKey` matches and `secretary_id` and `max_tokens` don't"), and so do the README and a quiet `max_tokens text` fixture.
- **Related:** a word with a digit stuck to it, such as `password2` or `token1`, is one word, and is quiet too.
- **Effect:** behaves wrongly. Columns that hold several secrets each, the plural ones, are the ones missed, and they're shown in `Debug` and `Serialize`.
- **Options:**
  - (a) Plurals match, as (b)'s words say: `passwords`, `tokens`, `secrets`, `apikeys`, and `api` followed by `keys`. `max_tokens` stays quiet only when its type holds no text, so the fixture becomes `max_tokens integer`, with a `refresh_tokens text` that fires. R-0263's text and the README say so.
  - (b) As built, no plurals. R-0263's text and the README name the plural forms that are quiet, and the owner's S31-6 record says (c) without plurals.
  - (c) (a), and a word followed by digits also matches (`password2`, `token1`).
- **Recommend (a):** it is what the chosen option says. The false hit it brings back, a text column whose name has a plural secret word but holds no secret, is rare and can be accepted by key. Adding (c)'s digits is cheap if the owner wants it.

### S31-17 (blocks, design question) contracts.md, S31-7's fix: "every command" resolves `[migrations] dir` with cargo, against step 33

- **Files:** `plans/plan-approved/contracts.md`, "`morm-admin` layout", and `crates/morm-admin/src/mgr.rs`, `workspace_root`.
- **What's wrong:**
  - The new contract says: "Every command that reads `[migrations] dir` resolves a relative one against the Cargo workspace's root, `mgr::workspace_root` (`cargo locate-project --workspace`), never against the current directory or the loaded `morm.toml`'s folder".
  - Step 33's "How it fits together" says: "Commands that don't need models (`migrate`, `rollback`, `status`, `purge`) run from `morm-migrations/` alone, so a production host needs `morm-admin` and no Rust toolchain." Those commands read `[migrations] dir`.
  - Under the contract, on a host with no cargo, `workspace_root` fails with "`couldn't start it: No such file or directory`". Outside any Cargo project it fails with cargo's "could not find `Cargo.toml`". Both were tested with the built `morm-admin`. So step 33 can't follow both texts.
- **Effect:** misleads later steps. Step 33's session either breaks production `migrate` or contradicts the contract. If it follows the contract, `migrate` on a production host stops before doing anything.
- **Options:**
  - (a) The contract covers only commands that build `morm-mgr`, which need cargo anyway. Commands that don't need the models resolve a relative `dir` against the loaded `morm.toml`'s folder, or the current directory when none was loaded. On a dev machine `morm-admin init` puts `morm.toml` at the workspace root (step 42), so both bases are usually the same folder.
  - (b) Every command uses the workspace root when `cargo locate-project --workspace` finds one. Without cargo or a workspace, it uses the loaded `morm.toml`'s folder, then the current directory. Each command says on stderr which base it used when it isn't the workspace root.
  - (c) Narrow the contract to `mgr lint` now, and have step 33's text decide its own base.
- **Recommend (b):**
  - It keeps S31-7's guarantee: one folder from any member's folder, whichever `morm.toml` was loaded, whenever cargo is there.
  - It keeps step 33's toolchain-free production host.
  - The stderr line makes a fallback visible.

  The contract line and step 33's text both change. (c) only moves the gap.

### S31-18 (nit) choice 19 and the records: fillfactor isn't scaled as the planner does

- **What's wrong:** on 17 and 18, the planner's never-analyzed density is scaled by the table's fillfactor. `fillfactor = 50` gives 30,058 rows against `Sizes::read`'s 60,116 for 30,000 real rows. R-0619, the rustdoc ("as Postgres's planner does (`estimate_rel_size`)") and the PR body say "as the planner does", and choice 19 lists only the typmod widths and the 10-page floor as differences.
- **Effect:** none harmful: the estimate errs toward reporting. 15 and 16 weren't compared locally.
- **Fix:** add the fillfactor to choice 19's list and to the rustdoc, or multiply the usable bytes by the fillfactor (`reloptions`) as the planner does.

### S31-19 (nit) `mgr lint help` is refused while the contract says `help` works at any level

- **What's wrong:** `contracts.md` says "an explicit help request (`--help`, `-h`, `help`) works beside a broken `morm.toml`", and `cli.rs`'s module doc says "at any level". `morm-admin mgr lint help` exits 1 with "unknown argument `help`" (it needs no config, so the broken file isn't the cause). The README's "`--help` at any level" is accurate.
- **Fix:** `parse` takes `help` as `Args::Help` too, or the contract and doc say `help` is a dispatcher word only.

### S31-20 (nit) PR body: earlier sections now contradict fix round 1

- **What's wrong:** these sections still describe the code as it was before fix round 1, with no note that they're superseded.
  - **"Requirements covered":**
    - R-0110 "read from `pg_get_functiondef`'s header lines";
    - R-0263 "a column whose name holds `password` … in any case";
    - R-0619 keeps "statement findings only on tables at or past `[lint]`'s bounds", with no word of data loss or missing tables.
  - **"My own choices" 3, 4, 6, 12 and 13:** data loss filtered, missing tables quiet, `<op kind> <table>`, the schema only when named, and the substring match.
- **Fix:** mark choices 3, 4, 6, 12 and 13 as superseded by S31-5, S31-4, S31-10, S31-12 and S31-6. Correct the three "Requirements covered" lines in place, as "Review process" item 2 asks.
