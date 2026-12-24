# Step 29, review 2 (a check): PR #32 at `06031b8`

This is review 2 of step 29 (schema IR, catalog and scratch), PR #32, branch `step-29-schema-ir`, head `06031b8`, under "Review cap": a check of fix round 1, not a second deep review. Scope: `git diff 7515bfa origin/step-29-schema-ir`.

**Read on the PR branch:** `rules.md`, `contracts.md`, `steps/29-schema-ir.md`, its Reads list (`10-config.md`, `33-execution.md`), and the changed parts of `32-proof-files.md`, `39-safe-forms.md` and `41-rolling.md` (step 41 read whole for choice 13).

**Read on `origin/main`:** `plans/reviews/step-29-review-1.md`, INDEX Decisions "Step 29 built" to "Step 29's fix round 1", `plans/briefs/step-29-fix-1.md`, and the PR body. `plans/models/` wasn't read or run.

## Summary

**Blocks: 2 (S29-14, S29-15).**

- **S29-14 behaves wrongly (R-0546, R-0528).** The reader's printed text depends on the session's `DateStyle`, `IntervalStyle` and `standard_conforming_strings`. A live database or role that sets any of them reads every date, interval or backslashed string constant differently from scratch: in defaults, CHECKs, views and index predicates. So a live schema that matches its models reads as drift. S29-7 fixed only the schema filter, which is one case of this.
- **S29-15 behaves wrongly (R-0543, S29-4).** The drop guard spawns its `DROP DATABASE` on the current runtime. When the runtime shuts down right after a cancel, the task never runs, and the database stays. That is what a `#[tokio::main]` command does when it returns after a timeout or a Ctrl-C handler. Part of this is a design question for the owner.

**Nits: 1 (S29-16),** for `plans/backlog.md`.

**Is PR #32 ready to merge?** No. S29-14 and S29-15 need a fix round, and then review 3.
- Every one of review 1's findings is fixed as decided.
- CI is green on both runs, and every checker is clean.
- The PR merges cleanly with `origin/main`.

## Review 1's findings

All were run on throwaway Postgres 18.6 and 17.11. I ran `cargo test -p morm-migrate --all-features` on 18.6, and `--no-default-features --features postgres-tests` on 17.11. Both passed: unit 7, `catalog` 9, `scratch` 7, `tls` 1. CI covered 15 to 18.

| Finding | Verdict |
|---|---|
| S29-1 | Fixed. `continuation` follows `{quotecontinue}` as `scan.l` defines it on REL_17 and REL_18: non-newline whitespace or `--` comments, a newline, then whitespace or newline-ended comments, then a quote. The string keeps its mode: E, standard, B, X, N or U&. I checked Postgres's `xqs` rules: a `''` after a closed B or X string is a close and a new standard string, and the check reads it as a doubled quote. Both end at the same place with the same escape rules, so they can't disagree on where code starts. Dollar strings and quoted names never continue. The review's default and a variant with a comment are refused, in unit tests and `BAD_DEFAULTS`. One version difference is S29-16. |
| S29-2 | Fixed. Every ACL is read through `coalesce(acl, acldefault(..))`, and the owner's rows read as `Grantee::Owner`. Revoking from PUBLIC (function, type) or from the owner (one privilege, or all) reads differently, and a grant back reads equal again. Choice 9 is sound. A Postgres 16 scratch has no MAINTAIN in its default ACL, unlike a Postgres 17 live database, but R-0605 already rebuilds the expected state on the target's major. |
| S29-3 | Fixed. `Grant` keeps `schema`, `name`, `column` and `arguments` apart, and `object_sql()` quotes each part. The odd-names test covers tables, columns, a partitioned table and its partition, the held key, an index, a trigger and a function. |
| Partitioned-table grants | Fixed. The `deptype = 'i'` filter now applies to sequences only. **Same mistake elsewhere:** I checked every other filter in `catalog.rs`. `deptype = 'i'` appears only in `sequences()`, which joins `pg_sequence`, and in `columns()`' identity lookup, which joins `pg_sequence` too. `not_extension` (`deptype = 'e'`) is right for each kind. The `pg_inherits` index filter, `tgparentid = 0`/`NOT tgisinternal` for triggers, and `coninhcount`/`conparentid` for constraints each take only what R-1174 assigns to a parent. No kind is missed, doubled or confused. |
| S29-4 | Fixed as recommended: cancel, panic, a `ScratchDb` let go, a failed replay and a refused default each leave nothing. A runtime that shuts down after a cancel still leaves the database (S29-15). |
| S29-5 (a) | Fixed. The steps run as decided: a `tx` or `batch` step in a transaction of its own, a `no-tx` step on its own. `CREATE INDEX CONCURRENTLY` replays as `no-tx` and fails as `tx`, and the end-to-end chain uses it. R-0595 now says `makemigrations` reads the folder and replays through this. |
| S29-6 (a) | Fixed. `not_null_validated` comes from the `contype = 'n'` row's `convalidated`. It is always true on 15 to 17. R-1174 gains "with whether 18's is validated". The test covers 18's `NOT VALID`, the model and `VALIDATE`. |
| S29-7 | Fixed: `left(..)`, with a test for a role whose sessions have the setting off. The wider class is still open (S29-14). |
| S29-8 | Fixed. Tests cover `p4_other` and `p5_pkey1`, a model with no `pk`, and both names after the renames. |
| S29-9 | Fixed. The test is no longer tagged T-0298. |
| S29-10, S29-11 | Fixed in the PR body. The end-to-end `ORDER` now declares `note` before `total`. |
| S29-12 | Fixed. R-0595 says `schema_before` and `schema_after` are database A's fingerprints, "built as step 33 says". Step 32's new Reads entries are 29 › Source of truth (R-0544's replay), 33 › Runtime guarantees (R-0600) and 33 › Commands (R-1176). Those are what the sentence relies on. |
| S29-13 | Fixed. R-1064 says the column order is read from `pg_attribute`. |

## The fix round's choices and changed text

- **Choice 13:** sound. Step 41's text cites step 29 only for "step 29's rule for a partition's identity" (R-1180), which is R-1187. Its other mentions of the catalog are its own `check_schema` statement, and its mentions of scratch belong to steps 32 and 39, which it reads whole.

  "Managed enums" runs from its heading to `## Test obligations`, so it holds R-0986, R-1174, R-1183, R-1187 and R-1286. Nothing step 41 relies on is outside it: not R-0528, R-0543 to R-0546, R-0918, the IR, the reader or scratch. Step 41 is at 177,641 of 180,000 merged with `origin/main`.
- **Choices 9 to 12 and 14:** sound.
  - Choice 9 is checked under S29-2.
  - Choice 10: an enum grantee can't collide with a role named `PUBLIC` or `OWNER`.
  - Choice 11: a batch step replayed once reaches the same schema on an empty database.
  - Choice 12 is the limit S29-15 is about.
  - Choice 14: a nullable column has nothing to validate.
- **R-0595, R-1064 and R-1174:** each says what a later step builds and nothing more. `manifest.json`'s `text` and `block` match the step files, and the checker is clean.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 29 --code crates tests benches fuzz .github` | 1307 requirements, 342 test obligations, 0 problems (PR head, and the tree merged with `origin/main` at `ebd8f2c`) |
| `check_coverage.py` (plain) | 0 problems, both trees |
| `check_step_refs.py` | 0 gaps, both trees |
| `decisions_by_step.py` | 0 gaps (378 Decisions on the PR head; 394 merged) |
| `budget.py` | 0 over the cap. Step 41 is at 177,630 on the PR head and 177,641 merged. |
| CI on `06031b8` | green: push run 51596973689 and pull-request run 51596986593, every job, integration on 15 to 18 over TCP and the socket |
| Merge with `origin/main` | clean (`git merge-tree`), at `ebd8f2c` and again at `04ad6de` |
| Merge with PR #33 (`91f723a`) | conflicts in `ci.yml` and `repo_policy.rs`, as expected. The second to merge takes main in. |
| PR body | accurate: IDs, choices 9 to 14, checks, both CI runs, and local counts that match mine |

## Findings

### S29-14: blocks (behaves wrongly). The reader's text depends on the session's output settings

- **ID:** R-0546 ("so Postgres normalizes everything"), R-0528; and R-0600 and R-1176 downstream
- **File:** `crates/morm-migrate/src/catalog.rs` (`read_in`)
- **What's wrong:** `pg_get_expr`, `pg_get_constraintdef`, `pg_get_viewdef` and `pg_get_indexdef` print each constant through its type's output function, and that output follows the session's settings:
  - `DateStyle` changes `date` and `timestamp` constants;
  - `IntervalStyle` changes `interval` constants;
  - `standard_conforming_strings` changes how a backslash in a string is printed;
  - `TimeZone` changes `timestamptz` constants.

  `read_in` pins only `search_path`. The connector sets `TimeZone=UTC` at startup, but `read_in` runs in the caller's transaction, and a pooler may drop the startup option. Database B sets only `standard_conforming_strings`.

  So a live database or role with `ALTER DATABASE ... SET DateStyle = 'SQL, DMY'` reads differently from scratch. Every default, CHECK, view and partial index that holds such a constant is affected. Some effects:
  - `verify` reports drift that isn't there;
  - the fingerprint gate refuses every run, as `schema_before` built on scratch never matches;
  - a read in a role-configured session differs from one in a fresh session.

  S29-7 fixed only the schema filter, one case of this.
- **Evidence:** on 18.6 and 17.11, a table with `t date DEFAULT '2020-01-02'`, `i interval DEFAULT '1 day'` and `CHECK (t > '2000-01-01'::date)` was made in two scratch databases. One was read by the tests' role, the other by a role with `DateStyle = 'SQL, DMY'` and `IntervalStyle = 'iso_8601'`.
  - `catalog::read` gives `'2020-01-02'::date` against `'02/01/2020'::date`, and `'1 day'::interval` against `'P1D'::interval`.
  - The CHECK reads `CHECK ((t > '2000-01-01'::date))` against `CHECK ((t > '01/01/2000'::date))`.
  - The tables read unequal.

  In `psql`, on both versions, with `standard_conforming_strings = off`:
  - a default `'a\b'` prints as `'a\\b'::text`;
  - a view's `'x\y'::text` prints as `'x\\y'::text`;
  - a `timestamptz` default prints as `'02/01/2020 03:04:05 UTC'`.
- **Fix:**
  - In `read_in`, beside `search_path`, set these locally with `set_config(.., true)`, and put each back afterwards as `search_path` is:
    - `standard_conforming_strings = on`
    - `DateStyle = 'ISO, MDY'`
    - `IntervalStyle = 'postgres'`
    - `TimeZone = 'UTC'`
  - Check every other setting that changes a type's output, such as `extra_float_digits` and `bytea_output`, and pin those too.
  - Test: a role whose sessions have each of these set otherwise reads a schema holding such constants equal to the tests' role, in a default, a CHECK, a view and an index predicate.
  - The module doc then says the reader reads the same whatever the session's settings are.

### S29-15: blocks (behaves wrongly; part design question). A cancel just before the runtime ends leaves the database

- **ID:** R-0543 (S29-4 as decided; choice 12)
- **File:** `crates/morm-migrate/src/scratch.rs` (`impl Drop for Guard`). Plan: `32-proof-files.md`.
- **What's wrong:** the guard's `Drop` runs `runtime.spawn(..)` and returns. Nothing can wait for that task. When the runtime shuts down before the task has sent its `DROP DATABASE`, it is cancelled, and the database stays on the scratch server.

  A command-line `makemigrations` hits this. It runs under `#[tokio::main]`, puts `chain_schema` or `models_schema` under a timeout or a Ctrl-C handler, and returns from `main` with the error. Choice 12 documents only the "no runtime" case. `Scratch::create`'s doc says "none is left on the scratch server after a cancel, an error or a panic", which isn't so here.

  A process killed outside Rust can't run any destructor: Ctrl-C with no handler, SIGKILL, or a power cut. No text says what happens to its database.
- **Evidence:** on 18.6, through the library, as a role of its own: build a current-thread runtime, then `block_on(timeout(500 ms, chain_schema(a pg_sleep(3) migration)))`, which times out. Drop the runtime, as `main` returning does. Four seconds later, `pg_database` holds one `morm_scratch_*` database owned by that role, where there were none before. The PR's own test passes only because its runtime keeps running.
- **Fix:**
  - Make the guard's drop something the caller can wait for. For example, `Scratch` keeps the guards' drop tasks (a `JoinSet` or `TaskTracker` it owns), and an async `Scratch::finish()` waits for them. Or `chain_schema` and `models_schema` run their body in a spawned task they await, so the drop runs in that task.
  - Write into step 32's text (R-0595's new sentence) that `makemigrations` waits for this before it exits, on every path: an error, a timeout, and Ctrl-C, for which it installs a handler.
  - Correct `create`'s doc and choice 12's note.
  - Test: the probe above, with the wait, leaves nothing.
- **Owner question, for a killed process:**
  - **(a)** A README line under the scratch server's setup says a killed `makemigrations` can leave a `morm_scratch_<hex>` database, safe to drop.
  - **(b)** As (a), and `makemigrations` also drops, at start, this role's `morm_scratch_*` databases that have no session and are older than an hour. That sweeps up after kills without touching a concurrent run, which holds a session on its own.
  - **Recommendation:** (b). A kill is rare, but scratch servers are shared, and nothing else would ever clean them.

### S29-16: nit. `\v` continues a string on 15 and 16, where Postgres doesn't read it as whitespace

- **ID:** R-0545
- **File:** `crates/morm-migrate/src/default_text.rs` (`continuation`, the module doc)
- **What's wrong:** `continuation` treats vertical tab (`0x0b`) as whitespace in both of its loops. That's what REL_17 and REL_18's `scan.l` do (`space [ \t\n\r\f\v]`, `non_newline_space [ \t\f\v]`). On REL_15 and REL_16, `space` is `[ \t\n\r\f]` and `horiz_space` is `[ \t\f]`.

  On 15 and 16 the check can call something a continuation that Postgres doesn't. Postgres then meets the `\v` as an `{other}` token, a syntax error, so the DDL fails and nothing reaches past its column. The check never misses a continuation Postgres would make. The doc's "as Postgres's lexer continues it" holds for 17 and 18 only.
- **Fix:** refuse a `\v` outside strings, quoted names and comments, so every version agrees, or say in the doc that 15 and 16 refuse it with a syntax error.

## Cleanup

- Two throwaway servers, Postgres 18.6 and 17.11, ran with their data under `.claude/scratch/` in this worktree and their sockets under `~/.claude/scratch/r29b/`. Both were stopped and deleted, including the database S29-15's probe left behind.
- `CARGO_TARGET_DIR` was inside the worktree's scratch and was deleted.
- A local probe test, `crates/morm-migrate/tests/zz_review2_probe.rs`, was never committed and was deleted.
- `scan.l` for REL_15 to REL_18 was read through a fetch agent; no files were saved.
- Nothing was pushed to the PR branch.
