# Step 31, review 1 (deep): PR #39 at `d597519`

This is the independent review of step 31 (`lint`): PR #39, branch `step-31-lint`, head `d597519`. It covers the whole PR (`git diff origin/main...origin/step-31-lint`).

**Read on the PR branch:**
- `rules.md`
- `contracts.md`
- `steps/31-lint.md`, whose "Reads" list is "nothing else"
- R-0594 in `steps/32-proof-files.md`, which this PR changes
- R-1273 in `steps/10-config.md`, because the PR changes the shipped `morm.toml` and its test

**Read on `origin/main` (`6a6b891`):**
- INDEX Decisions from "Step 31 built in part" to "Step 31's part 2 question" (2026-12-26)
- the PR body
- `coordinator-briefs.md`

`plans/models/` wasn't read or run. The owner's answers to Q1 to Q6 are taken as settled. Choice numbers are the PR body's.

**Postgres runs.** Throwaway Postgres 18.6 and 17.11 ran in this worktree's `.claude/scratch/`, with sockets under `~/.claude/scratch/`. On both servers, plain SQL probes checked:
- what `pg_get_functiondef` prints;
- the query `Sizes::read` runs, on a table with no statistics, a TOAST-heavy table and a partitioned table.

On 18.6:
- the PR's own tests passed: `cargo test -p morm-migrate --all-features --test lint` (3 passed) and `cargo test -p morm-admin --features postgres-tests --bins lint` (3 passed);
- a probe test I wrote, kept local and deleted, ran the PR's own `lint::schema`, `Sizes::read`, `by_size` and `accept` against the server (results under S31-1 to S31-3).

15 and 16 weren't run locally. For those, see CI, which runs the PR's tests on 15 to 18.

## Summary

**Blocks: 10 (S31-1 to S31-10).** S31-5, S31-6 and S31-7 are design questions for the owner.

- **S31-1 behaves wrongly (R-0110):** `SECURITY DEFINER` is missed whenever it shares its header line with another attribute (`STABLE`, `STRICT`, `IMMUTABLE`, `LEAKPROOF`, a `COST`). That's how `pg_get_functiondef` prints it on 17 and 18. So `STABLE SECURITY DEFINER` with no `search_path` isn't reported.
- **S31-2 misleads (R-0619):** with `--url`, a table with no statistics yet is judged by bytes alone. Partitions with no statistics are left out of their table's row count. A 50,000-row table that hasn't been analyzed is under 10 MiB, so its risky statements go unreported.
- **S31-3 misleads (R-1315):** accepted findings are matched after `--url`'s size filter. So an accepted key for a small table is named as "matched no finding; drop it". Dropping it makes `lint` without `--url`, and step 32's proof, fail.
- **S31-4 misleads (R-0619, choice 4):** a table the `--url` database doesn't have is quiet, even when the chain has it. A `--url` pointing at the wrong or an empty database hides every statement finding, and the command exits `0`.
- **S31-5 loses data unreported; design question (R-0619, R-0988, choice 3):** with `--url`, `data-loss` findings are filtered by table size. Dropping a column of a small table isn't reported.
- **S31-6 behaves wrongly; design question (R-0263, choice 13):** the substring match fires on valid columns (`secretary_id`, `max_tokens`, `token_count integer`, `password_changed_at timestamptz`). It misses `apiKey`/`apikey`. Each wrong hit tells the user to hide a column from `Serialize`.
- **S31-7 misleads; design question (R-0619, Q6 (a)):** `[migrations] dir` is resolved against the current directory, and a missing directory silently gives an empty chain. Two cases get past the refusal Q6 (a) asked for, and `lint` reports no risky statement at all:
  - running from a workspace member's folder;
  - running with `MORM_CONFIG` naming a `morm.toml` somewhere else.
- **S31-8 README notice missing:** `--url` and the `[lint]` bounds silence statement findings, but the README has only plain bullets for them, not a loud notice.
- **S31-9 plan text out of step (R-1273, step 10):** the shipped `morm.toml` gains a `[lint]` table, and step 10's test was edited to expect it. R-1273's text still lists the tables as ending at `[migrations]`.
- **S31-10 misleads (R-1315, choice 6):** a statement finding's key is `<op> <table>`. Accepting one `set_type` on a table also accepts every other `set_type` on that table in the same pending migration, on any column. The README notice doesn't say that.

**Nits: 4 (S31-11 to S31-14),** for `plans/backlog.md`.

**Checks:**
- `check_coverage.py --step 31 --code crates tests benches fuzz` and plain each give exactly 1 problem, "R IDs aren't contiguous" (1309 requirements, 346 test obligations). This is the expected one: R-1309 to R-1314 are on PR #35's branch. CI's coverage job runs `--code crates tests benches fuzz .github` and fails on that problem only, on both runs. The local form with `.github` was refused by this agent's sandbox, which reads `.github` as a git command, so I ran it without `.github`. None of step 31's IDs is tagged only in the workflow except R-0619's CI step, and R-0619 has tests in Rust too.
- `check_step_refs.py`: 224 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap. Step 31 is at 23,224 (13%), and step 41 at 173,379 (96%), which matches "about 173,400".
- `decisions_by_step.py`: 447 Decisions, 1183 bindings, 0 gaps.
- Changed IDs, from `git diff origin/main...origin/step-31-lint -- plans/plan-approved/tools/manifest.json`: R-0263, R-0427, R-0619 (step 31), R-0594 (step 32), and the new R-1315. All are named in INDEX's "Step 31's build part 2". If S31-9 is fixed, R-1273 joins them.

**CI on `d597519`:** both runs (push 51839262343, pull_request 51839269823). Every job passes on 15 to 18 except two:
- `coverage`, which fails only on the contiguity problem;
- the `ci` summary job, which fails because `coverage` failed.

**Conflicts with PR #35:** `git merge-tree` of the two heads conflicts only in `coverage.md` and `manifest.json`: the Totals line and the rows appended at the end. Both are mechanical. PR #35 adds no `ColumnMeta` or `manifest::Column` literal, so the two new fields cause no compile break after the merge. The merged tree wasn't built.

**Ready?** No. PR #39 isn't ready apart from the contiguity check until S31-1 to S31-10 are fixed, or answered and fixed.

## Requirement by requirement

- **R-0956:** built as written.
  - `cli.rs` holds one table of commands, `cli/mgr.rs` holds `mgr`'s table, and `cli/mgr/lint.rs` is a module of its own. No CLI framework is used.
  - Unknown commands at both levels exit `1` and name the commands.
  - `--help`, `-h` and `help` print usage and exit `0`. `--version` and `-V` work without config.
  - `mgr lint` refuses unknown arguments and a repeated `--url`, and takes both `--url x` and `--url=x`.
  - Tested in `tests/binary.rs` and `lint.rs`'s unit tests. See S31-11 for one nit.
- **R-0619:** built, with S31-2, S31-4, S31-5, S31-7 and S31-8 open.
  - Statement risk is read from each op's `locks()` and `data_effect()`.
  - The chain is replayed on scratch and diffed against the models.
  - `--url` reads only sizes. TOAST and indexes are counted: `pg_total_relation_size`, checked on 17 and 18, gave 13.9 MB for a table whose heap is 57 KB. A partitioned table is counted by its leaves.
  - The defaults are 10000 and `"10M"`, and both bounds count at "or more".
  - Without `--url`, every finding is kept.
  - The refusal of a directory that holds a migration is tested.
- **R-0988:** built and tested. `Op::with_finding` declares a finding, `plan` keeps it, and `by_size` filters it.
- **R-0318:** built and tested on real catalog output, with fixtures that should fire and fixtures that shouldn't. I found no false positive in the fixtures or in the rules' logic. The PR's choices 7 and 8 are sound.
- **R-0110:** built, but misses common forms (S31-1).
- **R-0263:** built as the owner's Q1 narrowed it.
  - The `secret` flag goes from the macro to `ColumnMeta`, then the manifest JSON and the strict reader. A missing or mistyped key is refused, and that's tested.
  - The matching rule is S31-6.
- **R-0427:** built and tested.
  - The `decimal` flag comes from `Probe::DECIMAL`, covering `Option` and lists, with `morm::Numeric` not flagged (`tests/tests/model_meta.rs`).
  - "Unbounded" (choice 14) is right: `numeric(20,4)[]` and `numeric(10)` are bounded, while `numeric`, `NUMERIC[]` and `pg_catalog.numeric` aren't.
- **R-1315:** built and tested, apart from S31-3 and S31-10.
  - The `[lint]` table, the new `List` kind (with `${VAR}`, where an unset variable leaves the default), both bounds' variables and refusal of bad values are all in `config/tests.rs`.
  - The README notice is there.

**Manifest and config.** The manifest stays format 1, and its reader refuses a column without `secret` or `decimal`. That matches the PR's Q2 record. Step 28's round-trip and refusal tests are extended, not weakened. Step 10's tests are extended for `[lint]`, but R-1273's text wasn't (S31-9).

**`contracts.md`'s two additions** are accurate and short.

**Choices 1 to 18.** Sound except:
- 3 (S31-5);
- 4 (S31-4);
- 6 (S31-10);
- 13 (S31-6);
- 16, as built (S31-7).

On choice 16 and Q6 (a): step 32's new R-0594 text says what to remove, "in place of its refusal of a `[migrations] dir` that holds a migration, whose README notice goes with it". That's exact enough to act on (a nit in S31-13).

## Findings

### S31-1 (blocks) R-0110: `SECURITY DEFINER` beside another attribute isn't seen

- **File:** `crates/morm-migrate/src/lint.rs`, `security_definer_without_path`.
- **What's wrong:** it sets `definer` only when a header line is exactly ` SECURITY DEFINER`. `pg_get_functiondef` prints the volatility, `PARALLEL`, `STRICT`, `SECURITY DEFINER`, `LEAKPROOF`, `COST` and `ROWS` on one line. So the line is ` SECURITY DEFINER` only when every other attribute on it is at its default.
- **Evidence:** on Postgres 18.6 and 17.11, `CREATE FUNCTION d_stable() RETURNS int LANGUAGE sql STABLE SECURITY DEFINER AS 'SELECT 1'` prints ` STABLE SECURITY DEFINER`, and `STRICT SECURITY DEFINER` prints ` STRICT SECURITY DEFINER`. With every attribute given, 18.6 prints ` IMMUTABLE PARALLEL SAFE STRICT SECURITY DEFINER LEAKPROOF COST 5`. The probe test ran `lint::schema` on the catalog reader's schema of `d_stable()`, `d_strict(int)` and `d_plain()`, all three `SECURITY DEFINER` with no `search_path`. It reported only `security-definer-search-path:public.d_plain()`.
- **Effect:** the library behaves wrongly. A `SECURITY DEFINER` function open to search-path hijacking passes `lint`, and `STABLE` and `STRICT` are the usual attributes on such functions.
- **Fix:** treat a header line as clauses separated by single spaces and look for the word pair `SECURITY DEFINER` in it, such as `format!(" {clause} ").contains(" SECURITY DEFINER ")`. Add `STABLE SECURITY DEFINER`, `STRICT SECURITY DEFINER` and the full-attribute form to `tests/lint.rs`'s `bad_*` fixtures, and one of them with `SET search_path` to the `good_*` ones.

### S31-2 (blocks) R-0619: a table with no statistics is judged by bytes alone

- **File:** `crates/morm-migrate/src/lint.rs`, `Sizes::read` and `Sizes::matters`.
- **What's wrong:**
  - A table never vacuumed or analyzed has `reltuples = -1`, which is read as `rows: None`. It then matters only if it is 10 MiB or more.
  - For a partitioned table, `sum(NULLIF(l.reltuples, -1))` leaves out each leaf with no statistics, so the row count is short by those leaves' rows.
- **Evidence:** on 18.6 and 17.11, a table created with `WITH (autovacuum_enabled = off)` was filled with 50,000 rows and not analyzed:
  - `fresh (id int, n int)`: rows `NULL`, bytes 1,843,200;
  - in the probe test, `fresh (id bigint PRIMARY KEY, n int)`: `TableSize { rows: None, bytes: 3383296 }`, and `matters` was `false`;
  - a partitioned `p` of 30,000 rows, with one of its two partitions not analyzed: rows 15,000.
- **When it happens:** a table with an index created before its rows, such as every table a migration made, has no estimate until autovacuum or `ANALYZE` runs. That's the case:
  - after a bulk load;
  - on a database with autovacuum off for the table;
  - until autovacuum's next pass.
- **Effect:** misleads. The risky statements on a big table aren't reported, and nothing says why.
- **Fix:** when a table's row estimate is unknown, or any of its leaves' is, the table matters: its findings are kept. Say so in S31-8's notice ("run `ANALYZE` for the estimate"). Test it with an unanalyzed table under 10 MiB, a non-partitioned one and a partitioned one.

### S31-3 (blocks) R-1315: an accepted key for a small table is called unused under `--url`

- **File:** `crates/morm-admin/src/cli/mgr/lint.rs`, `lint`.
- **What's wrong:** `lint::accept` runs after `lint::by_size`. A finding that `--url` filtered out never reaches `accept`, so its key is returned as unused. `report` then prints "``[lint] accept` lists `…`, which matched no finding; drop it``".
- **Evidence:** in the probe test, `accept(by_size([table-rewrite:set_type public.small], <no such table>), ["table-rewrite:set_type public.small"])` returned that key as unused.
- **Effect:** misleads. Dropping the key, as told, makes `mgr lint` without `--url`, and step 32's proof (R-0594), fail on a finding the project had accepted.
- **Fix:** match accepted keys against all findings before the size filter, then filter. Extend `lint_tests.rs`: with `--url` and the default bounds, an accepted key for `small`'s `table-rewrite` is neither reported nor named unused.

### S31-4 (blocks) R-0619, choice 4: a table missing from the `--url` database is quiet

- **File:** `crates/morm-migrate/src/lint.rs`, `Sizes::matters` (`self.get(table).is_some_and(..)`).
- **What's wrong:** a statement finding is left out whenever the `--url` database has no table of that name.
  - For a table the pending migration creates, that is right: it's new and empty.
  - For a table the chain already has, it means `--url` names a database that isn't at the chain's state. Examples: a typo in the database name, the wrong environment, an empty database, or a schema named differently. Every finding on such a table goes.
- **Evidence:** `matters` returns `false` for an absent table. `lint_tests.rs` asserts `!by_bytes.matters(&big, ..)` for a table not in the sizes. With `--url` pointing at an empty database, every statement finding is filtered out, and with no schema finding the command exits `0`.
- **Effect:** misleads. A risky pending migration looks clean.
- **Fix:** keep a statement finding whose table the chain's schema (`before`) has but the `--url` database lacks. Name those tables once on stderr (`--url's database has no table public.x, which the migration chain has; its findings are kept`). A table the chain doesn't have stays quiet. Test both.

### S31-5 (blocks, design question) R-0619 and R-0988, choice 3: `--url` filters `data-loss` by size

- **File:** `crates/morm-migrate/src/lint.rs`, `statements`: `data-loss` findings get `sized_by: table`.
- **What's wrong:** R-0619's size filter exists because a lock or rewrite matters only on a big table. Lost data is lost whatever the table's size. With `--url`, a `drop_column` or a lossy `set_type` on a 9,999-row table isn't reported.
- **Effect:** user data can be lost with no warning. `lint` never runs a migration, so it loses nothing itself, but it is the check meant to say so.
- **Options:**
  - (a) `data-loss` is never filtered by size, like schema findings. Op-declared findings stay filtered, as R-0988 says. The README says so.
  - (b) Keep it as built, and S31-8's notice says that with `--url` a data loss on a small table isn't reported.
  - (c) An op-declared finding says whether it is filtered by size (a flag on `OpFinding`), and `data-loss` isn't.
- **Recommend (a):** R-0988's "like any other finding" is about op-declared findings, and R-0619's "risky operations … on tables big enough to matter" reads naturally as lock and rewrite risk. (a) changes no requirement's words, only adds a sentence to R-0619 saying data loss is reported on every table.

### S31-6 (blocks, design question) R-0263, choice 13: the substring match fires on valid columns and misses `apikey`

- **File:** `crates/morm-migrate/src/lint.rs`, `models` and `SECRET_NAMES`.
- **What's wrong:** `column.name.to_lowercase().contains(word)`.
  - It fires on columns that hold no secret: `secretary_id`, `max_tokens`, `token_count integer`, `tokenizer`, `password_changed_at timestamptz` and `token_expires_at timestamptz`.
  - The message tells the user to mark each `#[col(secret)]`. That hides the column from `Debug` and `Serialize`, so following it would break an API that returns `secretary_id`.
  - It misses `apikey`, `apiKey` and `ApiKey`, the usual non-snake spellings of `api_key`.
- **Effect:** behaves wrongly in both directions. Each wrong hit has to be accepted by key, one column at a time, and each new such column fails `lint` again.
- **Options:**
  - (a) Keep the substring, and the README says false hits are expected and accepted by key.
  - (b) Match by words: split the name at `_`, `-` and lower-to-upper changes, and lowercase it. It fires when a word is `password`, `token` or `secret`, or a plural of one, when a word `api` is followed by `key` or `keys`, or when a word is `apikey`.
  - (c) (b), and only on columns whose type can hold a secret: `text`, `varchar`, `char`, `citext`, `bytea`, `json`, `jsonb`, or a list of one. Then `token_count integer` and `password_changed_at timestamptz` are quiet.
- **Recommend (c):**
  - it keeps every real hit in the PR's fixtures: `Password_Hash`, `password_hash`, `ResetToken` and `stripe_api_key`;
  - it adds `apiKey`;
  - it removes the false hits above.
  Fixtures for each.

### S31-7 (blocks, design question) R-0619 and Q6 (a): a missing `[migrations] dir` is silently an empty chain, and it's resolved against the current directory

- **File:** `crates/morm-admin/src/cli/mgr/lint.rs`, `run` (`project.join(&config.migrations.dir)`, `project` being the current directory) and `chain` (`NotFound` means an empty chain).
- **What's wrong:** Q6 (a) exists so `mgr lint` never lints a project that has migrations against an empty chain. It still does in two cases:
  - **A workspace member's folder.** Cargo finds the workspace, so the manifest builds, but `morm-migrations/` at the root isn't found from there.
  - **`MORM_CONFIG` naming a `morm.toml` elsewhere.** Its `dir` is joined to the current directory, not the file's.

  In both, every table looks new, no risky statement is reported, and nothing says the chain wasn't found. Step 32 inherits the same lookup when it wires the chain in.
- **Effect:** misleads. A risky pending migration looks clean.
- **Options:**
  - (a) A relative `[migrations] dir` is resolved against the folder of the `morm.toml` that was loaded, `MORM_CONFIG`'s or the current directory's.
  - (b) It is resolved against the Cargo workspace root, which `mgr::manifest` already finds.
  - (c) Keep the current directory, but when the directory doesn't exist `mgr lint` says on stderr which absolute path it looked at and that it linted against an empty chain.
- **Recommend (b) with (c)'s stderr line.** The workspace root is where `morm-admin init` (step 42) puts `morm-migrations/`, and it is the same from any member folder. The stderr line makes the empty-chain case visible whatever the base. Since step 33 and others also read `[migrations] dir`, the answer belongs in `contracts.md`'s conventions.

### S31-8 (blocks) README: `--url` and the bounds silence findings without a loud notice

- **File:** `README.md`, "## Lint".
- **What's wrong:** `--url`, `big_table_rows` and `big_table_size` leave risky statements out of the report. The common rules want a loud notice for anything that silences a check (what it does, when it's right, what you give up, how to proceed). The README has only the bullets "With `--url`, it … reports risky statements only on tables of …" and a "use this when" line.
- **Effect:** misleads. Nothing tells the user what `--url` can hide:
  - a table just under the bounds;
  - a table with no statistics (S31-2);
  - a table the database lacks (S31-4);
  - with S31-5 (b), data loss.
- **Fix:** a loud notice "**`mgr lint --url` leaves out risky statements on small tables.**", with the four parts. It should name what isn't reported, how the bounds are compared ("or more"; rows are the planner's estimate), how to see everything (run without `--url`), and the answers to S31-2, S31-4 and S31-5.

### S31-9 (blocks) R-1273 (step 10): the shipped `morm.toml`'s tables now include `[lint]`, but R-1273 doesn't

- **Files:** `plans/plan-approved/steps/10-config.md` R-1273, and its rows in `coverage.md` and `manifest.json`.
- **What's wrong:** R-1273 says the shipped file "lists every setting morm reads, grouped by table in R-0060's order: `[database]`, `[database.migration]`, `[server]`, `[pool]`, the `[pools.<name>]` profiles, `[outbox]`, `[telemetry]` and `[migrations]`". The PR adds `[lint]` after `[migrations]` in `crates/morm-core/morm.toml`, and edits T-0320's test (`the_shipped_morm_toml_matches_the_plan_and_the_settings_table`) to expect it. The requirement's text wasn't changed.
- **Effect:** the requirement no longer says what's built and tested. A later step reading R-1273, such as step 42's `init` or step 50's README pass, gets the wrong table list.
- **Fix:** add `[lint]` after `[migrations]` in R-1273's list. That makes R-1273 a changed ID in `coverage.md` and `manifest.json`, with an INDEX note in the fix round's record.

### S31-10 (blocks) R-1315, choice 6: one accepted statement key covers every column's op of that kind on the table

- **Files:** `crates/morm-migrate/src/lint.rs`, `statements`; `README.md`, the `[lint] accept` notice.
- **What's wrong:** a statement finding's subject is `<op> <table>`. Two `set_type` ops on `orders`, one on column `a` and one on column `b`, in one pending migration print two findings with the same key. Accepting the rewrite the user looked at accepts the other too.
- **Effect:** misleads. The notice's "accept by the exact key, one finding at a time" can't be done, and "accepting a rewrite of `orders` accepts it in every later migration too" doesn't say it also covers other columns now.
- **Fix:** add the column, or the op's other object, to the subject when the op has one (`set_type public.orders.a`). Or, if the owner prefers the table-wide key, the notice says that one key covers every op of that kind on the table, on any column. Recommend the column in the subject.

### S31-11 (nit) R-0956: `--help` needs a valid `morm.toml`

- **File:** `crates/morm-admin/src/cli.rs`, `main`.
- **What's wrong:** the config is loaded before `--help`, `help` or an unknown command is handled. So `morm-admin --help` and `morm-admin mgr lint --help` fail in a folder whose `morm.toml` is broken. The plan doesn't say otherwise, so this isn't wrong, only unhelpful.
- **Fix:** handle help (at both levels) before loading the config, as `--version` already is.

### S31-12 (nit) Choice 12: subjects name schemas inconsistently

- **What's wrong:** a model finding's subject is `account.Password_Hash`, with the schema only when the model names one. Schema and statement findings always name it (`public.big.big_n`, `set_type public.big`). So the same table appears in two forms in one report and in `[lint] accept`.
- **Fix:** name the resolved schema in every subject, or none. Both forms are stable from run to run, so nothing is lost meanwhile.

### S31-13 (nit) Step 32's R-0594: what to remove, by name

- **What's wrong:** R-0594's new sentence is exact enough. It could also name what goes with the refusal:
  - `cli/mgr/lint.rs`'s `chain()`;
  - its test `a_project_with_no_migrations_has_an_empty_chain`, which is tagged R-0619;
  - R-0619's "until that is wired in" sentence.

  Then step 32's session knows which step 31 test it changes.

### S31-14 (nit) PR body: CI

- **What's wrong:** the PR body's CI line says every job passes except `coverage`. The `ci` summary job fails too, because `coverage` does.
