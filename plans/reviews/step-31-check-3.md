# Step 31, focused check 3 (fix round 2): PR #39 at `75e0755`

A focused check of step 31's fix round 2 on PR #39 (branch `step-31-lint`, head `75e0755`), under "Review cap". Scope: `git diff 6c92e92 origin/step-31-lint`, only what fix round 2 changed.

**Read on `origin/main` (`786b653`):**
- `reviews/step-31-review-2.md`
- INDEX Decisions "Step 31's review 2 choices", "Step 31's fix round 2" and "Step 31's fix round 2 question"
- `briefs/step-31-fix-2.md` and `coordinator-briefs.md`

**Read on the PR branch:** the diff (code, tests, README, `contracts.md`, R-0263 and R-0619, `manifest.json`), step 10's R-0061, R-0064 and R-0081, step 32's R-0594, steps 32 and 33's "How it fits together", and the PR body's fix round 2 section (choices 25 to 30).

`plans/models/` wasn't read or run. Settled owner decisions aren't re-opened.

**Postgres runs.** Throwaway Postgres 18.6 and 17.11, started by the test harness (`MORM_TEST_PG_BIN`) and by a probe script, with data and sockets under `~/.claude/scratch/`. On both:
- `cargo test -p morm-migrate --all-features --test lint`: 5 passed, among them the new `url_sizes_each_partition_by_its_own_size`. On 17 it was run again with `MORM_TEST_PG_MAJOR=17`.
- `cargo test -p morm-migrate --all-features --lib lint`: 7 passed.
- `cargo test -p morm-admin --features postgres-tests --bins lint`: 5 passed.
- `cargo test -p morm-admin --test binary`: 5 passed.

15 and 16 aren't installed here and weren't run locally. CI runs the PR's tests on 15 to 18, and every integration job passes on `75e0755` (below).

## Summary

**Blocks: none.**

**Nits: 3 (S31-21 to S31-23)**, for `plans/backlog.md`. None makes the library behave wrongly, lose data or mislead a user past what a loud notice or stderr line already says (each says why).

**Ready?** Yes. Apart from the contiguity check, PR #39 is ready once PR #35 merges and main is taken in.

## Each of review 2's findings

| Finding | Fixed as decided? | Tests fail on the old code? |
|---|---|---|
| S31-15 | yes | yes |
| S31-16 (plurals match) | yes | yes |
| S31-17 (the loaded `morm.toml`'s folder, never cargo) | yes | yes |
| S31-18 | yes, but see S31-21 | (docs) |
| S31-19 | yes | yes |
| S31-20 | yes, but see S31-23 | (PR body) |

"Fail on the old code" was judged by reading each test against `6c92e92`'s code:
- **S31-15:** on the old query (`AND NOT c.relispartition`), `sizes.get(p_small)` and `get(p1)` are `None`, so both tests panic on their `unwrap`.
- **S31-16:** the old `secret_word("passwords")` is `None`, and the fixture's five plural columns weren't reported.
- **S31-17:** the old `workspace_root` failed with no cargo on `PATH` ("couldn't start it", review 2's probe). With `MORM_CONFIG` naming `elsewhere/morm.toml` it read the root's chain and refused. The new test expects the empty-chain line naming `elsewhere/morm-migrations`. The old code also has no `cli::migrations_dir`, so the unit test doesn't build there.
- **S31-19:** the old `parse(["help"])` gave "unknown argument".

**S31-15.** `Sizes::read` now lists every `r`, `p` and `m` relation, partitions included:
- a leaf gets its own estimate and `pg_total_relation_size`;
- a partitioned table, the top one or a sub-partitioned partition, gets the sum over its leaves from `pg_partition_tree`.

The catalog reader lists `r`, `p`, `v` and `m` (no foreign tables). So every table the diff can name a lock or rewrite on now has a size, and none is named missing. The test has a 50-row partition and a 20,000-row leaf under a sub-partitioned partition (`p_mid`). It asserts:
- `p_small` 50, `p_big` 20,000, `p_mid` 20,000 and `p` 20,050;
- the small partition's index finding is left out and the big one's kept;
- `missing` is empty.

**S31-16.**
- **The code:** `secret_word` takes a word or the word with one `s` stripped. `api` followed by `key` or `keys` is joined. `api_keyring`, `tokenizer` and `secretary_id` stay quiet (unit assertions).
- **The fixtures:** `passwords text`, `refresh_tokens text[]`, `api_keys jsonb`, `apiKeys text` and `client_secrets jsonb` fire. `max_tokens integer` is quiet by type.
- **The docs:** R-0263's text (step file and `manifest.json`, identical) and the README say plurals match. The README says a text column such as `max_tokens text` is reported and accepted by key.

**S31-17.**
- **The code:** `cli::migrations_dir` joins the directory of `Config::path()` onto the current directory. `path()` is `MORM_CONFIG`'s value, or `morm.toml` when the file in the current directory was loaded or none was (`Config::load`, `load_from`). The base is canonicalized when it exists. An absolute `dir` replaces it. `mgr::workspace_root` and its `cargo locate-project` are gone. `mgr.rs` keeps only `cargo metadata`'s `workspace_root` field, which the `morm-mgr` build reads.
- **The binary test:** the refusal fires:
  - from the root;
  - from `app` and `app/src` with `MORM_CONFIG` naming the root's `morm.toml` (absolute, and `../morm.toml`);
  - from a member with its own `morm.toml`;
  - with `PATH` and `CARGO` naming nothing.

  `MORM_CONFIG` elsewhere, and no file loaded, each give the empty-chain line with the absolute folder.

**S31-17 against steps 10, 32 and 33:**
- **Production hosts with no toolchain:** the rule needs no cargo. A host runs with `MORM_CONFIG` or a `morm.toml` in its current directory, or with variables alone (R-0061), when the base is the current directory. So step 32 and 33's "a production host needs `morm-admin` and no Rust toolchain" holds.
- **`MORM_CONFIG` (R-0064):** its file's folder is the base. That is what `contracts.md`, R-0619 and the README say.
- **The owner's member-folder answer (a):** run from a member folder with no `morm.toml` and no `MORM_CONFIG`, the base is that folder. The README notice says so ("So run from a workspace member's folder, which has no `morm.toml` of its own, it reads `morm-migrations/` in that folder, not the root's"), and the stderr line names it. Tested in the binary test (`app/src`), and by a probe with the built binary (below).
- **No leftover cargo lookup:** `grep -rn 'locate-project\|workspace_root'` over `plans/` (excluding `reviews/`, `briefs/` and `models/`) finds nothing. Over `crates/` it finds only the `cargo metadata` field above.

**Probes with the built `morm-admin`** (`75e0755`, in this worktree's `.claude/scratch/probe/`):

| Case | stderr names |
|---|---|
| `MORM_CONFIG=<abs>/conf/morm.toml`, run from `run/` | `<abs>/conf/morm-migrations` |
| `MORM_CONFIG=../conf/morm.toml`, run from `run/` | `<abs>/conf/morm-migrations` |
| No `morm.toml`, no `MORM_CONFIG`, `PATH=/nonexistent` | `<abs>/run/morm-migrations`, then fails at `rustc -vV` for the models' build, as `lint` needs the models |
| `MORM_CONFIG=<abs>/conf/morm.toml MORM_MIGRATIONS_DIR=m` | `<abs>/conf/m` (S31-22) |

`mgr lint help` beside a `morm.toml` holding `[pol]` exits 0.

## Choices 25 to 30

| Choice | Verdict |
|---|---|
| 25 | Sound. One `s`: every secret word's plural is `-s`. Digits stay quiet, as review 2's option (a) left them. |
| 26 | Sound, and confirmed by the owner's answer (a) to the fix round's question. It cites "review 1's option (a)", but the option is review 2's S31-17 (a). A slip in the record only. |
| 27 | Sound. The base is absolute and canonical. A `dir` with `..` is shown as joined (`app/../morm-migrations`), still absolute. |
| 28 | Sound. `contracts.md` names `cli::migrations_dir`, which exists. |
| 29 | Sound. R-0594 names `the_migration_chain_is_found_from_a_member_and_with_morm_config`, and its refusal cases are still the ones step 32 turns into chain reads. |
| 30 | Sound. `help` anywhere `--help` is. `--url help` still takes `help` as the URL, as `--url --help` did before this round, so nothing changed there. |

## Checks

**Checkers (on `75e0755`):**
- `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain: 1 problem each, "R IDs aren't contiguous". There are 1309 requirements and 346 test obligations. This is the expected one: PR #35 is still open.
- `check_step_refs.py`: 224 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap. Step 31 is at 23,977 (13%).
- `decisions_by_step.py`: 447 Decisions, 1183 bindings, 0 gaps. The regenerated `decisions_by_step.md` matches the PR's, with no diff.

**CI on `75e0755`, both runs** (push 51898011373, pull_request 51898021449): 24 jobs pass in each, including integration, pooler and standby on 15 to 18. Two fail:
- `coverage`, only on "R IDs aren't contiguous" (the log's one problem);
- the `ci` summary job, because `coverage` failed.

**PR body:** the fix round 2 section, the Checkers and the CI lines are accurate. The exceptions are S31-23 and choice 26's citation.

## Findings

### S31-21 (nit) `Sizes::read`'s rustdoc: "Each errs toward reporting" is false for narrow typmod columns

- **File:** `crates/morm-migrate/src/lint.rs`, `Sizes::read`'s doc (new in fix round 2, S31-18).
- **What's wrong:**
  - The doc says the three differences from the planner each err toward reporting, apart from the 10-page floor.
  - The typmod one doesn't when a typmod is narrow. `Sizes::read` counts 32 bytes for every variable-width column. The planner's `get_typavgwidth` counts `varchar(4)` as 20 bytes and `char(2)` as 12. So a never-analyzed table of narrow typmod columns gets fewer rows than the planner gives it.
- **Evidence:** on 18.6 and 17.11 (identical), `narrow (a varchar(4), b varchar(4), c varchar(4), d char(2))` was made with autovacuum off for the table and filled with 30,000 rows, never analyzed:

  | | Rows | Judged at the defaults |
  |---|---|---|
  | `Sizes::read`'s query, copied from `75e0755` | 8,476 | small |
  | `EXPLAIN SELECT * FROM narrow` | 13,203 | big |
  | Real | 30,000 | big |

  Its size is 1,359,872 bytes.
- **Effect:** not past what users are told. The README notice already says the estimate "can be off until the table is analyzed" and to run `ANALYZE`, and review 2 took the same under-count (its `sparse` table) as that notice. Only the rustdoc's direction claim is wrong.
- **Fix:** either say that a typmod narrower than 32 bytes counts fewer rows than the planner, or count typmod widths as `get_typavgwidth` does:
  - `bpchar`, its maximum size;
  - other types, the maximum size up to 32, then `32 + (max − 32) / 2`, capped at 1,000.

  The second makes "as the planner does" truer, and makes R-0619's word "planner" exact for this case.

### S31-22 (nit) a relative `MORM_MIGRATIONS_DIR` resolves against the loaded file's folder, and nothing says so

- **Files:** `README.md` notice "`mgr lint` with no migrations lints against an empty chain", and `contracts.md`'s `morm-admin` layout rule.
- **What's wrong:**
  - The rule resolves the setting `[migrations] dir` however it was set. So `MORM_MIGRATIONS_DIR=m` (R-0081) with `MORM_CONFIG=<abs>/conf/morm.toml` reads `<abs>/conf/m`, not `./m` in the current directory (probe above).
  - That is what the owner's "the loaded `morm.toml`'s folder, always" gives. But the README and the contract speak only of "`[migrations] dir`", and a user setting a variable would expect the current directory.
- **Effect:** not misleading in effect for `lint`: the stderr line names the absolute folder it read. It matters more for step 33's `migrate` on production hosts, which step 33 builds.
- **Fix:** one clause in the README notice and the contract line: "a relative `MORM_MIGRATIONS_DIR` too".

### S31-23 (nit) PR body: the answered member-folder question is still under "Open questions (need the owner)"

- **What's wrong:**
  - The owner answered it (a) (INDEX "Step 31's fix round 2 question"), but the PR body still lists it as needing the owner.
  - "Owner decisions" doesn't record the answer.
  - Choice 26 cites "review 1's option (a)" for what is review 2's S31-17 (a).
- **Fix:**
  - Move the question to "Owner decisions" as "fix round 2 question: (a), keep as built".
  - Correct choice 26's citation.
