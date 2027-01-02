# INDEX Decisions, step by step

Made by `tools/decisions_by_step.py`, which says how it checks. For each step: every Decision that names it or one of its IDs, and whether the step reads it through its "Reads" list ("read") or holds it in its own text ("in text"). For "in text": how many of the Decision's code spans are in this step's reading set ("here"), and each other span with the steps the Decision also binds that hold it. Decisions that name no step or ID are placed at the end.

## Step 01: Repo bootstrap and CI

6 Decisions; 0 read, 6 in text.

- in text: The repo is public (names the step; spans: 2 here)
- in text: `github-release` stays (IDs here: R-0795; spans: 0 here; 2 explained below)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: R-0792; spans: 1 here; `::warning::` in 02, 12, 22, 50; `max_prepared_statements = 200` in 12, 22; `tests/tests/repo_policy.rs` in 12, 22; 1 explained below)
- in text: Step 02 sixth review, DM1 to DM5 (names the step; holds none of its spans: step 01 is done; the CI rules DM fixed are in its workflows; spans: 0 here; `$GITHUB_OUTPUT` in 12; `::warning::` in 02, 12, 50; `ALLOWED` in 12; `curl` in 12; `docker run --user` in 12; `exit 0` in 12; `if:` in 12; `no_file_under_github_hides_a_failure` in 12; `nothing_switches_a_job_or_step_off` in 12; `tests/tests/repo_policy.rs` in 12)
- in text: `0A000` requests a repair once (names the step; spans: 10 here; `"1s"` in 10, 14, 20, 33; `"3s"` in 14, 20)
- in text: Finishing step 01's review (names the step)

## Step 02: Proofs of the risky parts

12 Decisions; 0 read, 12 in text.

- in text: Step 02's proofs, DA to DE (names the step; spans: 14 here)
- in text: Step 02 review, DF1 to DF10 (names the step; spans: 15 here; 1 explained below)
- in text: Step 02, DG1 to DG4 (names the step; spans: 11 here; 2 explained below)
- in text: Step 02, DH1, and wall-clock time in 0.1 (names the step; spans: 7 here)
- in text: Step 02, DH2, DH3 and DH5: no guessing, detect every mismatch that can be detected (names the step; spans: 9 here)
- in text: Step 02, DI1 and DI2 (names the step; spans: 12 here; `check_schema = "off"` in 10, 12, 41, 50)
- in text: Step 02 third review, DJ2 (names the step; spans: 1 here)
- in text: Step 02 third review, DJ3 (names the step; spans: 15 here)
- in text: Step 02 fourth review, DK5 (names the step; spans: 6 here)
- in text: Step 02 fifth review, DL1 to DL7 (names the step; spans: 2 here; `max_prepared_statements = 200` in 12, 22; `tests/tests/repo_policy.rs` in 12, 22; 1 explained below)
- in text: Step 02 sixth review, DM1 to DM5 (names the step; spans: 1 here; `$GITHUB_OUTPUT` in 12; `ALLOWED` in 12; `curl` in 12; `docker run --user` in 12; `exit 0` in 12; `if:` in 12; `no_file_under_github_hides_a_failure` in 12; `nothing_switches_a_job_or_step_off` in 12; `tests/tests/repo_policy.rs` in 12)
- in text: Step 02 seventh review, DN1 to DN4 (names the step; holds none of its spans: step 02 is done; DN's CI rules are in step 01's workflows; spans: 0 here; `!= 'skipped'` in 12; `if:` in 12)

## Step 03: Freeze the contracts

27 Decisions; 0 read, 27 in text.

- in text: Step 55 approved and merged (2026-12-04) (names the step)
- in text: The context budget (2026-12-04) (names the step; spans: 3 here)
- in text: The context budget, merged (2026-12-04) (names the step; spans: 1 here; 1 explained below)
- in text: Budget calibration (2026-12-09) (names the step; spans: 1 here)
- in text: Step 03's questions (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03's API questions (2026-12-09) (names the step; spans: 16 here)
- in text: Step 03's fix round 2 landed (2026-12-09) (names the step; spans: 3 here)
- in text: Step 03's questions 10 to 12 (2026-12-09) (names the step; spans: 11 here; 3 explained below)
- in text: Step 03's fix round 3 landed (2026-12-09) (names the step; spans: 12 here)
- in text: Step 03's question 13 (2026-12-09) (names the step; spans: 14 here)
- in text: Step 03's review 1 (2026-12-09) (names the step; spans: 5 here; 1 explained below)
- in text: Step 03's S3-2 (2026-12-09) (names the step; spans: 7 here; 1 explained below)
- in text: Step 03's fix round 4 landed (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03's question 14 (2026-12-09) (names the step; spans: 5 here)
- in text: Step 03's fix round 5 landed (2026-12-09) (names the step; spans: 4 here)
- in text: Step 03's review 2 (2026-12-09) (names the step)
- in text: Step 03's question 15 (2026-12-09) (names the step; spans: 6 here)
- in text: Step 03's fix round 6 landed (2026-12-09) (names the step; spans: 1 here)
- in text: Step 03's question 16 (2026-12-09) (names the step; spans: 6 here)
- in text: Step 03's fix round 7 landed (2026-12-09) (names the step; spans: 4 here)
- in text: Step 03's review 3 (2026-12-09) (names the step)
- in text: Step 03's S3-10 (2026-12-09) (names the step; spans: 2 here)
- in text: Step 03's fix round 8 landed (2026-12-09) (names the step; spans: 3 here)
- in text: Step 03's question 17 (2026-12-09) (names the step; spans: 2 here)
- in text: Step 03's fix round 9 landed (2026-12-09) (names the step; spans: 1 here)
- in text: Step 03's focused check (2026-12-09) (names the step; spans: 0 here; 1 explained below)
- in text: Step 03 approved and merged (2026-12-09) (names the step)

## Step 04: `#[model]`, names and types

43 Decisions; 0 read, 43 in text.

- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0210; spans: 3 here)
- in text: Step 03 approved and merged (2026-12-09) (IDs here: T-0336)
- in text: Step 04 built (2026-12-10) (IDs here: R-0169, R-0170; spans: 3 here)
- in text: Step 04's questions (2026-12-10) (IDs here: R-0169; spans: 10 here; `__CHK_{table}_{name}__` in 06)
- in text: Step 04's review 1 (2026-12-10) (names the step; spans: 8 here; 1 explained below)
- in text: Step 04's review 1 choices (2026-12-10) (IDs here: R-0367; spans: 7 here; `__CHK_{table}_{name}__` in 06)
- in text: Step 04's fix round 1 landed (2026-12-10) (IDs here: R-0169, R-0170, R-0367, T-0336; spans: 3 here)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (IDs here: R-0775; spans: 9 here)
- in text: Step 04's fix round 2 landed (2026-12-10) (IDs here: R-0367, R-0775, R-1300; spans: 3 here)
- in text: Step 04's question 5 (2026-12-10) (names the step; spans: 6 here)
- in text: Step 10's fix round 1 landed (2026-12-10) (names the step; spans: 2 here)
- in text: Step 04's review 2 (2026-12-10) (IDs here: R-0367; spans: 8 here; 1 explained below)
- in text: Steps 04 and 10, review 2 choices (2026-12-10) (IDs here: R-0775; spans: 7 here)
- in text: Step 10's fix round 2 landed (2026-12-10) (names the step; spans: 1 here; `morm_core::config::search_path::parse` in 10, 41; `nightly.yml` in 10, 41; `pg_catalog.set_config` in 10; `release.yml` in 10, 41)
- in text: Step 04's fix round 3 landed (2026-12-10) (IDs here: R-0169, R-0367, R-0775, T-0336; spans: 7 here)
- in text: Step 04's review 3 (2026-12-10) (names the step; spans: 11 here; 1 explained below)
- in text: Steps 04 and 10, review 3 choices (2026-12-10) (IDs here: R-0367; spans: 14 here; `nightly.yml` in 10, 41; `release.yml` in 10, 41)
- in text: Step 10's fix round 3 landed (2026-12-10) (names the step; spans: 2 here)
- in text: Step 04's fix round 4 landed (2026-12-10) (IDs here: R-0367, R-0775; spans: 4 here)
- in text: Step 04's question 7 (2026-12-10) (names the step; spans: 2 here)
- in text: Step 04's focused check (2026-12-10) (names the step; spans: 6 here; 1 explained below)
- in text: Step 04's fix round 5 landed (2026-12-10) (IDs here: R-0367, R-0775)
- in text: Step 04's focused check 2 (2026-12-10) (names the step; spans: 5 here; 1 explained below)
- in text: Step 04's S4-25 (2026-12-10) (names the step; spans: 4 here)
- in text: Dependabot PRs (2026-12-16) (names the step)
- in text: Step 04's fix round 6 landed (2026-12-16) (names the step)
- in text: Step 04's focused check 3 (2026-12-16) (names the step; spans: 0 here; 1 explained below)
- in text: Step 04 merged (2026-12-16) (names the step; spans: 1 here)
- in text: Step 10's fix round 5 landed (2026-12-16) (names the step; spans: 2 here)
- in text: Step 05's fix round 1 (2026-12-17) (names the step; spans: 4 here; `Error::OutOfRange` in 05, 13, 50)
- in text: Step 05's focused check 6 and merge (2026-12-17) (names the step; spans: 2 here; 1 explained below)
- in text: Step 06 built (2026-12-17) (IDs here: R-0163, R-0166, R-0170; spans: 1 here)
- in text: Step 06's review 2 (2026-12-23) (names the step; spans: 1 here)
- in text: Step 06's fix 2 (2026-12-23) (IDs here: R-0367; spans: 1 here)
- in text: Step 06's review 3 (2026-12-23) (names the step)
- in text: Step 06's fix 3 (2026-12-23) (IDs here: R-0367; spans: 1 here)
- in text: Step 06's fix 4 (2026-12-23) (IDs here: R-0367)
- in text: Step 06's focused check 5 (2026-12-23) (IDs here: R-0367, R-0775)
- in text: Step 06's focused fix 5 (2026-12-23) (IDs here: R-0367, R-0775)
- in text: Workflow scope (2026-12-23) (names the step)
- in text: Step 08 built (2026-12-24) (names the step)
- in text: Step 08's review 1 (2026-12-24) (IDs here: T-0336)
- in text: Step 08's fix round 1 (2026-12-24) (IDs here: T-0336)

## Step 05: Type inference and decoding

33 Decisions; 0 read, 33 in text.

- in text: Narrowing and type families (IDs here: R-0202, R-0925; spans: 9 here; `--fast` in 13, 41, 50, 59; `database_to_xml` in 41, 50, 59; `schema_to_xml` in 41, 50, 59; 1 explained below)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1131, T-0237; spans: 4 here; `--fast` in 39, 41, 50, 60; `NOT NULL` in 14, 39, 41, 50, 60; `_morm_new_<name>` in 14, 39, 41, 60; `format_type` in 14, 39, 41, 60; `lossy` in 39, 41, 50, 60; `new IS NOT DISTINCT FROM CAST(old AS <new type>)` in 41, 60)
- in text: Step 02 review, DF1 to DF10 (IDs here: R-0186; spans: 12 here; `42P18` in 02; `Type::UNKNOWN` in 02, 20; `UNKNOWN` in 02, 20; 1 explained below)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0201; spans: 22 here; `#[morm::test]` in 10, 12, 13, 14, 16, 20, 41, 45, 56; `($n::type)` in 14, 20; `UNKNOWN` in 10, 12, 13, 14, 15, 16, 17, 20, 41, 45, 56; `debug_print_parse` in 10, 13, 14, 15, 16, 17, 41, 45, 56; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 04's review 1 choices (2026-12-10) (IDs here: R-0190; spans: 7 here; `__CHK_{table}_{name}__` in 06)
- in text: Step 04's fix round 1 landed (2026-12-10) (IDs here: R-1298; spans: 3 here)
- in text: Step 05 built (2026-12-16) (names the step; spans: 3 here)
- in text: Step 05's questions (2026-12-16) (names the step; spans: 6 here; `bench.yml` in 48)
- in text: Step 05's review 1 (2026-12-16) (names the step; spans: 8 here; 1 explained below)
- in text: Step 05's review 1 choices (2026-12-16) (names the step; spans: 6 here)
- in text: Step 05's fix round 1 (2026-12-17) (names the step; spans: 5 here)
- in text: Step 05's review 2 (2026-12-17) (IDs here: R-0201; spans: 1 here; 1 explained below)
- in text: Step 05's review 2 choices (2026-12-17) (names the step; spans: 2 here)
- in text: Step 05's fix round 2 (2026-12-17) (IDs here: R-0190, R-0201)
- in text: Step 05's review 3 (2026-12-17) (IDs here: R-0201; spans: 0 here; 1 explained below)
- in text: Step 05's fix 3 (2026-12-17) (IDs here: R-0201; spans: 1 here)
- in text: Step 05's focused check 4 (2026-12-17) (names the step; spans: 1 here)
- in text: Step 05's check 4 choice (2026-12-17) (names the step; spans: 1 here)
- in text: Step 05's fix 5 (2026-12-17) (IDs here: R-0201; spans: 1 here)
- in text: Step 05's focused check 6 and merge (2026-12-17) (IDs here: R-0186; spans: 2 here; 1 explained below)
- in text: S5-23 choice (2026-12-17) (IDs here: R-0186; spans: 1 here)
- in text: Step 06 built (2026-12-17) (IDs here: R-0186; spans: 1 here)
- in text: Step 13's review 1 (2026-12-23) (IDs here: R-0186)
- in text: Step 13's review 1 choices (2026-12-23) (IDs here: R-0186)
- in text: Step 13's fix round 1 (2026-12-23) (IDs here: R-0186)
- in text: Step 13's review 3 (2026-12-23) (names the step)
- in text: Step 13's fix round 3 (2026-12-23) (IDs here: R-0186)
- in text: Step 13's fix 3 choices (2026-12-23) (IDs here: R-0201)
- in text: Step 13's focused fix 4 (2026-12-23) (IDs here: R-0201)
- in text: Step 13's focused check 5 (2026-12-23) (IDs here: R-0201)
- in text: Step 13's focused fix 5 (2026-12-23) (IDs here: R-0201)
- in text: Step 15's review 1 (2026-12-27) (names the step)
- in text: Step 11's review 3 (2026-12-17) (names the step)

## Step 06: Bases, indexes and constraint names

42 Decisions; 0 read, 42 in text.

- in text: Step 03 approved and merged (2026-12-09) (IDs here: R-1297)
- in text: Step 04 built (2026-12-10) (IDs here: R-0127; spans: 3 here)
- in text: Step 04's questions (2026-12-10) (IDs here: R-0127, R-0326; spans: 8 here; `F.shipping.city` in 04; `shipping: Address` in 04; `shipping_city` in 04)
- in text: Step 04's review 1 (2026-12-10) (IDs here: R-0326; spans: 7 here; `no_default` in 04; 1 explained below)
- in text: Step 04's review 1 choices (2026-12-10) (IDs here: R-0127, R-0326; spans: 8 here)
- in text: Step 04's fix round 1 landed (2026-12-10) (IDs here: R-0127, R-0326, R-1297; spans: 3 here)
- in text: Dependabot PRs, second batch (2026-12-18) (names the step)
- in text: Step 05's questions (2026-12-16) (names the step; spans: 4 here; `<> 0` in 05, 13; `bench.yml` in 48; `int2[]` in 05, 13)
- in text: Step 05's fix round 1 (2026-12-17) (names the step; spans: 3 here; `Error::OutOfRange` in 05, 13, 50; `varchar` in 04, 05, 13, 50)
- in text: Step 05's fix round 2 (2026-12-17) (IDs here: R-0328)
- in text: S5-23 choice (2026-12-17) (names the step; spans: 1 here)
- in text: Step 06 built (2026-12-17) (names the step; spans: 1 here)
- in text: Step 06's question (2026-12-17) (names the step)
- in text: Step 06's review 1 (2026-12-17) (IDs here: R-0137, R-0140, R-0328, R-0329, R-1297; spans: 1 here)
- in text: Step 06's review 1 choices (2026-12-18) (IDs here: R-0137, R-0140)
- in text: Step 06's fix round 1 (2026-12-23) (IDs here: R-0137, R-0158, R-0167, R-0221, R-0317, R-0328, R-0329, R-0330, R-1297)
- in text: Step 06's review 2 (2026-12-23) (IDs here: R-0330; spans: 1 here)
- in text: Step 06's review 2 choices (2026-12-23) (IDs here: R-0330; spans: 1 here)
- in text: Step 06's fix 2 (2026-12-23) (IDs here: R-0167, R-0330; spans: 1 here)
- in text: Step 06's review 3 (2026-12-23) (names the step)
- in text: Step 06's review 3 choice (2026-12-23) (names the step; spans: 1 here)
- in text: Step 06's fix 3 (2026-12-23) (names the step; spans: 1 here)
- in text: Step 06's focused check 4 (2026-12-23) (names the step)
- in text: Step 06's check 4 choice (2026-12-23) (names the step)
- in text: Step 06's fix 4 (2026-12-23) (names the step)
- in text: Step 06's focused check 5 (2026-12-23) (names the step)
- in text: Step 06's focused fix 5 (2026-12-23) (names the step)
- in text: Step 06's focused check 6 (2026-12-23) (names the step)
- in text: Step 09's review 1 (2026-12-17) (names the step)
- in text: Step 09's review 1 choices (2026-12-17) (names the step)
- in text: Step 09's focused check 8 and merge (2026-12-23) (names the step)
- in text: Step 06's main take-in stopped (2026-12-23) (names the step)
- in text: Step 06's main take-in choice (2026-12-23) (names the step)
- in text: Step 06's main taken in (2026-12-23) (names the step)
- in text: Step 06's focused check 7 (2026-12-23) (names the step)
- in text: Step 06's check 7 choice (2026-12-23) (names the step)
- in text: Step 06's focused fix 7 (2026-12-23) (IDs here: R-0140)
- in text: Step 06's focused check 8 (2026-12-23) (names the step)
- in text: Step 06 merged (2026-12-23) (names the step)
- in text: Step 13's review 1 (2026-12-23) (names the step)
- in text: Step 13's fix round 3 (2026-12-23) (names the step)
- in text: Step 08 built (2026-12-24) (names the step)

## Step 07: Views, input, patch and secret

18 Decisions; 0 read, 18 in text.

- in text: Steps 04 and 10, the owner's answers (2026-12-10) (names the step; spans: 9 here)
- in text: Step 07 built (2026-12-24) (IDs here: R-0243)
- in text: Step 07's questions (2026-12-24) (IDs here: R-0175, R-0243)
- in text: Step 07's review 1 (2026-12-24) (IDs here: R-0243)
- in text: Step 07's review 1 choices (2026-12-24) (names the step)
- in text: Step 07's fix round 1 (2026-12-24) (IDs here: R-1307)
- in text: Step 07's fix 1 questions (2026-12-24) (names the step)
- in text: Step 07's focused fix 2 (2026-12-24) (IDs here: R-0175, R-1307)
- in text: Step 07's review 2 (2026-12-24) (names the step)
- in text: Step 07's review 2 choice (2026-12-24) (names the step)
- in text: Step 07's focused fix 3 (2026-12-24) (names the step)
- in text: Step 07's focused check 4 (2026-12-24) (names the step)
- in text: Step 07's check 4 choice (2026-12-24) (names the step)
- in text: Step 07's focused fix 4 (2026-12-24) (names the step)
- in text: Step 07's focused check 5 and merge (2026-12-24) (names the step)
- in text: Step 28's focused check 5 (2026-12-24) (names the step)
- in text: Step 08 built (2026-12-24) (names the step)
- in text: Step 15's review 1 (2026-12-27) (names the step)

## Step 08: Group declarations and masks

10 Decisions; 0 read, 10 in text.

- in text: Step 07's focused check 5 and merge (2026-12-24) (names the step)
- in text: Step 08 built (2026-12-24) (names the step)
- in text: Step 08's questions (2026-12-24) (names the step)
- in text: Step 08's review 1 (2026-12-24) (names the step)
- in text: Step 08's review 1 choices (2026-12-24) (names the step)
- in text: Step 08's fix round 1 (2026-12-24) (names the step)
- in text: Step 08's review 2 (2026-12-24) (names the step)
- in text: Step 08's review 2 choice (2026-12-24) (names the step)
- in text: Step 08's focused fix 2 (2026-12-24) (names the step)
- in text: Step 08's focused check 3 and merge (2026-12-24) (names the step)

## Step 09: Declarative rules and `clean`

31 Decisions; 0 read, 31 in text.

- in text: Dependabot PRs, second batch (2026-12-18) (names the step)
- in text: Step 09 built (2026-12-17) (names the step; spans: 3 here)
- in text: Step 09's question (2026-12-17) (names the step; spans: 1 here)
- in text: Step 09's review 1 (2026-12-17) (names the step)
- in text: Step 09's review 1 choices (2026-12-17) (names the step)
- in text: Step 09's fix round 1 (2026-12-17) (names the step; spans: 1 here)
- in text: Step 09's review 2 (2026-12-17) (names the step)
- in text: Step 09's review 2 choices (2026-12-17) (names the step)
- in text: Step 09's fix 2 (2026-12-18) (names the step)
- in text: Step 09's review 3 (2026-12-18) (names the step)
- in text: Step 09's review 3 choices (2026-12-18) (names the step)
- in text: Step 09's fix 3 (2026-12-18) (names the step)
- in text: Step 09's focused check 4 (2026-12-18) (names the step)
- in text: Step 09's check 4 choices (2026-12-23) (names the step)
- in text: Step 09's fix 4 (2026-12-23) (names the step)
- in text: Step 09's focused check 5 (2026-12-23) (names the step)
- in text: Step 09's check 5 choices (2026-12-23) (names the step)
- in text: Step 09's fix 5 (2026-12-23) (names the step)
- in text: Step 09's focused check 6 (2026-12-23) (names the step)
- in text: Step 09's check 6 choices (2026-12-23) (names the step)
- in text: Step 09's fix 6 (2026-12-23) (names the step)
- in text: Step 09's focused check 7 (2026-12-23) (names the step)
- in text: Step 09's check 7 choices (2026-12-23) (names the step)
- in text: Step 09's focused fix 7 (2026-12-23) (names the step)
- in text: Step 09's focused check 8 and merge (2026-12-23) (names the step)
- in text: Step 06's main take-in stopped (2026-12-23) (names the step)
- in text: Step 06's main take-in choice (2026-12-23) (names the step)
- in text: Step 06's main taken in (2026-12-23) (names the step)
- in text: Step 13's fix round 1 (2026-12-23) (names the step)
- in text: Step 13's fix 1 choice (2026-12-23) (names the step)
- in text: Step 13's review 2 (2026-12-23) (names the step)

## Step 10: Config, TLS and connecting

49 Decisions; 0 read, 49 in text.

- in text: Rollback loss and the startup check (IDs here: R-0060; spans: 7 here; `Error::SchemaMismatch` in 13, 33, 34, 41, 50; `lossy` in 13, 33, 34, 41, 50; `rollback --decide` in 13, 33, 34, 41, 50)
- in text: Step 02, DG1 to DG4 (IDs here: R-0060, R-1205, R-1206; spans: 11 here; 2 explained below)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0060, R-1205, R-1206; spans: 25 here; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02, DI1 and DI2 (IDs here: R-1235, T-0298; spans: 13 here)
- in text: Step 02 third review, DJ2 (IDs here: R-1205; spans: 1 here)
- in text: Step 02 third review, DJ3 (IDs here: R-1205; spans: 15 here)
- in text: Step 02 fourth review, DK5 (IDs here: R-1205; spans: 6 here)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-0060; spans: 13 here; `stale_cooldown = "1s"` in 14, 20; 1 explained below)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-0060; spans: 10 here; 1 explained below)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0060, R-1261, R-1273, T-0320; spans: 11 here; `max_prepared_statements = 200` in 12, 14, 20, 59; `proptest` in 14, 20; 1 explained below)
- in text: Unknown `morm.toml` keys are refused (IDs here: R-1261, R-1273, R-1275, T-0320, T-0322; spans: 6 here; 1 explained below)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-0060, R-0111, R-1261, R-1277, T-0322, T-0323; spans: 19 here)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-0060, R-0062, R-0102, R-1273, R-1277, T-0320, T-0323, T-0325; spans: 15 here)
- in text: `0A000` requests a repair once (IDs here: R-1277; spans: 11 here; `"3s"` in 14, 20)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1277, T-0323; spans: 9 here)
- in text: `morm-mgr` is a member of the app's workspace (IDs here: R-0111; spans: 11 here; 1 explained below)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1277, R-1282, T-0325; spans: 8 here; 1 explained below)
- in text: A `servers` pool setting (IDs here: R-0060, R-1273, R-1290, T-0320; spans: 14 here; 2 explained below)
- in text: Step 03's questions (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03's questions 10 to 12 (2026-12-09) (IDs here: R-0114, R-0333, R-0334; spans: 11 here; 3 explained below)
- in text: Step 03's fix round 3 landed (2026-12-09) (IDs here: R-0333, R-0334; spans: 12 here)
- in text: Step 03's review 1 (2026-12-09) (names the step; spans: 5 here; 1 explained below)
- in text: Step 03's fix round 4 landed (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03 approved and merged (2026-12-09) (names the step)
- in text: Step 10 built (2026-12-10) (names the step; spans: 4 here)
- in text: Step 10's review 1 (2026-12-10) (IDs here: T-0323; spans: 8 here; 2 explained below)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (names the step; spans: 9 here)
- in text: Step 10's fix round 1 landed (2026-12-10) (IDs here: R-1273, T-0320; spans: 2 here)
- in text: Step 10's review 2 (2026-12-10) (names the step; spans: 6 here; 1 explained below)
- in text: Steps 04 and 10, review 2 choices (2026-12-10) (names the step; spans: 5 here; `varchar(n)` in 04; `was = "<old field>"` in 04)
- in text: Step 10's fix round 2 landed (2026-12-10) (IDs here: R-0109, R-1205; spans: 5 here)
- in text: Step 04's fix round 3 landed (2026-12-10) (names the step; spans: 6 here; `varchar(n)` in 04)
- in text: Step 10's review 3 (2026-12-10) (names the step; spans: 1 here; 1 explained below)
- in text: Steps 04 and 10, review 3 choices (2026-12-10) (names the step; spans: 14 here; `SQL_ASCII` in 04, 41; `varchar(n)` in 04, 41)
- in text: Step 10's fix round 3 landed (2026-12-10) (IDs here: R-0109; spans: 1 here; `SQL_ASCII` in 04, 14, 41, 50)
- in text: Step 04's fix round 4 landed (2026-12-10) (names the step; spans: 4 here)
- in text: Step 10's focused check (2026-12-10) (names the step; spans: 0 here; 1 explained below)
- in text: Step 04's fix round 5 landed (2026-12-10) (names the step)
- in text: S10-24 and step 14's budget (2026-12-10) (names the step; spans: 2 here; `parse_ident` in 14, 41)
- in text: Dependabot PRs (2026-12-16) (names the step)
- in text: Step 10's fix round 4 landed (2026-12-16) (names the step; spans: 3 here; `parse_ident` in 14, 41)
- in text: Step 04 merged (2026-12-16) (names the step; spans: 1 here)
- in text: Step 10's focused check 2 (2026-12-16) (names the step; spans: 3 here; `¦` in 14; `￤` in 14; 1 explained below)
- in text: Step 10's fix round 5 landed (2026-12-16) (names the step; spans: 2 here)
- in text: Step 10 merged (2026-12-16) (names the step; spans: 1 here)
- in text: Step 31's review 1 (2026-12-26) (IDs here: R-1273)
- in text: Step 31's fix round 1 (2026-12-26) (IDs here: R-1273)
- in text: Step 31's focused check 3 (2026-12-26) (names the step)
- in text: Step 14's fix round 1 (2026-12-25) (IDs here: R-1205)

## Step 11: `morm::Pool`

39 Decisions; 0 read, 39 in text.

- in text: Stale-statement design, SA to SH (IDs here: R-0975; spans: 16 here; `Error::SchemaMismatch` in 14, 20, 41, 44, 50, 52, 56; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `RECONNECT` in 12, 14, 20, 22, 38, 41, 50, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `import` in 14, 20, 37, 38, 41, 44, 50, 52, 58, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0975; spans: 8 here; `max_prepared_statements = 200` in 12, 14, 20, 59; `proptest` in 14, 20; `stale_first_failure_max` in 10, 14, 20, 50, 59; `stale_pending_expiry = 0` in 10, 14, 20, 50; `tx.set_local` in 10, 14, 20, 50, 59; 1 explained below)
- in text: A `servers` pool setting (names the step; spans: 11 here; `# WARNING:` in 10, 50; `MORM_POOL_SERVERS` in 10, 14, 20, 50; `servers = "several"` in 10, 14, 20, 50; 2 explained below)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-0975; spans: 3 here)
- in text: Step 03's questions 10 to 12 (2026-12-09) (IDs here: R-0640; spans: 11 here; 3 explained below)
- in text: Step 03's fix round 3 landed (2026-12-09) (IDs here: R-0640; spans: 12 here)
- in text: Step 03's review 1 (2026-12-09) (IDs here: R-0647; spans: 3 here; `.max()` in 03, 10; `.min()` in 03, 10; 1 explained below)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (names the step; spans: 9 here)
- in text: Step 12's review 1 (2026-12-18) (names the step)
- in text: Step 12's fix round 1 (2026-12-18) (names the step)
- in text: Step 12's review 2 (2026-12-23) (names the step)
- in text: Step 12's review 2 choices (2026-12-23) (names the step)
- in text: Step 12's nightly fix (2026-12-23) (names the step)
- in text: Step 12's nightly-fix check (2026-12-23) (names the step)
- in text: Step 14 built in part (2026-12-25) (names the step)
- in text: Step 14's questions (2026-12-25) (names the step)
- in text: Step 14's review 1 (2026-12-25) (names the step)
- in text: Owner answers (2027-01-01) (IDs here: R-0650)
- in text: The connection bound fixed (2027-01-01) (IDs here: R-0643, R-0650, R-0975)
- in text: PR #49's review (2027-01-01) (IDs here: R-0650)
- in text: PR #49's fixes (2027-01-02) (IDs here: R-0643, R-0650)
- in text: PR #49's focused check (2027-01-02) (IDs here: R-0650)
- in text: PR #49's second fixes (2027-01-02) (IDs here: R-0650)
- in text: PR #49's last check (2027-01-02) (IDs here: R-0650)
- in text: Owner answers (2027-01-02) (IDs here: R-0650)
- in text: PR #49's question 11 built (2027-01-02) (IDs here: R-0629, R-0650)
- in text: Owner answers (2027-01-02, evening) (IDs here: R-0650)
- in text: PR #49's check 3 (2027-01-02) (IDs here: R-0650)
- in text: Step 11 built (2026-12-17) (names the step; spans: 2 here)
- in text: Step 11's review 1 (2026-12-17) (names the step; spans: 0 here; 1 explained below)
- in text: Step 11's review 1 choices (2026-12-17) (names the step)
- in text: Step 11's fix round 1 (2026-12-17) (IDs here: R-0629, R-0650)
- in text: Step 11's review 2 (2026-12-17) (names the step; spans: 0 here; 1 explained below)
- in text: Step 11's review 2 choices (2026-12-17) (names the step)
- in text: Step 11's fix 2 (2026-12-17) (IDs here: R-0629, R-0650)
- in text: Step 11's review 3 (2026-12-17) (names the step)
- in text: Step 11's review 3 choices (2026-12-17) (names the step)
- in text: Step 11's fix 3 (2026-12-17) (IDs here: R-0650)
- in text: Step 11's focused check 4 and merge (2026-12-17) (names the step)

## Step 12: `db.hold()`, jobs and PgBouncer

50 Decisions; 0 read, 50 in text.

- in text: Step 02, DG1 to DG4 (IDs here: R-0670; spans: 10 here; `$1::text[]` in 02, 10, 13, 14; 2 explained below)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0670; spans: 24 here; `($n::type)` in 14, 20; `debug_print_parse` in 10, 13, 14, 15, 16, 17, 41, 45, 56; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02, DI1 and DI2 (IDs here: R-0670; spans: 13 here)
- in text: Step 02 third review, DJ2 (IDs here: R-0670; spans: 1 here)
- in text: Step 02 third review, DJ3 (IDs here: R-0670; spans: 14 here; `varchar` in 02, 10, 13, 15, 16, 18, 41, 50, 56)
- in text: Step 02 fourth review, DK5 (IDs here: R-0670, R-1238, T-0300; spans: 6 here)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: R-1238, T-0300; spans: 4 here; 1 explained below)
- in text: Step 02 sixth review, DM1 to DM5 (IDs here: R-1238, T-0300; spans: 10 here)
- in text: Step 02 seventh review, DN1 to DN4 (IDs here: R-1238; spans: 2 here)
- in text: Stale-statement design, SA to SH (IDs here: R-0697, R-1238, R-1244; spans: 18 here; `Error::SchemaMismatch` in 14, 20, 41, 44, 50, 52, 56; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `import` in 14, 20, 37, 38, 41, 44, 50, 52, 58, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1238; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1238; spans: 5 here; `'...'` in 14, 50, 55, 59; `<run>` in 38, 50, 52; `_morm.history` in 14, 38, 39, 52, 59; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `cfg(test)` in 14, 20, 45; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-1238; spans: 5 here; `SHOW CONFIG` in 14, 59)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-1238; spans: 6 here; `cache lookup failed for type` in 14, 20, 50, 55, 59)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-1238; spans: 2 here; `cache lookup failed for type` in 14, 20, 50, 55)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1238; spans: 9 here; `proptest` in 14, 20; `stale_first_failure_max` in 10, 14, 20, 50, 59; `stale_pending_expiry = 0` in 10, 14, 20, 50; `tx.set_local` in 10, 14, 20, 50, 59; 1 explained below)
- in text: A `servers` pool setting (names the step; spans: 10 here; `# WARNING:` in 10, 50; `MORM_POOL_SERVERS` in 10, 14, 20, 50; `servers = "several"` in 10, 14, 20, 50; `target_session_attrs = "read-write"` in 10, 11, 14, 20, 50; 2 explained below)
- in text: Step 03's questions (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03's questions 10 to 12 (2026-12-09) (IDs here: R-0689, R-0699; spans: 11 here; 3 explained below)
- in text: Step 03's fix round 3 landed (2026-12-09) (IDs here: R-0699; spans: 12 here)
- in text: Step 03's review 1 (2026-12-09) (IDs here: R-0700; spans: 3 here; `.max()` in 03, 10; `.min()` in 03, 10; 1 explained below)
- in text: Step 03's question 14 (2026-12-09) (IDs here: R-0700; spans: 5 here)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (IDs here: R-0670; spans: 9 here)
- in text: Dependabot PRs, second batch (2026-12-18) (names the step)
- in text: Step 12 built (2026-12-18) (names the step)
- in text: Step 12's review 1 (2026-12-18) (names the step)
- in text: Step 12's review 1 choices (2026-12-18) (names the step)
- in text: Step 12's fix round 1 (2026-12-18) (IDs here: R-0696, R-0698, R-0699, R-1238, R-1303, R-1304)
- in text: Step 12's review 2 (2026-12-23) (names the step)
- in text: Step 12's review 2 choices (2026-12-23) (names the step)
- in text: Step 12's fix 2 (2026-12-23) (IDs here: R-1303)
- in text: Step 12's review 3 (2026-12-23) (names the step)
- in text: Step 12's review 3 choice (2026-12-23) (names the step)
- in text: Step 12's fix 3 (2026-12-23) (IDs here: R-1303)
- in text: Step 12's focused check 4 (2026-12-23) (names the step)
- in text: Step 12's check 4 choice (2026-12-23) (names the step)
- in text: Step 12's fix 4 (2026-12-23) (IDs here: R-1303)
- in text: Step 12's focused check 5 and merge (2026-12-23) (names the step)
- in text: Dependabot second batch reviewed (2026-12-23) (names the step)
- in text: Nightly watched (2026-12-23) (names the step)
- in text: Step 12's nightly fix (2026-12-23) (names the step)
- in text: Step 12's nightly-fix check (2026-12-23) (names the step)
- in text: Step 12's nightly fix merged (2026-12-23) (names the step)
- in text: Step 14 built in part (2026-12-25) (names the step)
- in text: Step 14's questions (2026-12-25) (names the step)
- in text: Step 14's build part 3 (2026-12-25) (IDs here: R-0697)
- in text: Step 14's review 1 (2026-12-25) (names the step)
- in text: Step 30's focused fix 6 (2026-12-25) (names the step)
- in text: Step 14's fix round 2 (2026-12-26) (IDs here: R-1238, T-0300)
- in text: Step 14's fix round 1 (2026-12-25) (IDs here: R-0670)

## Step 13: Numbers and special types

49 Decisions; 0 read, 49 in text.

- in text: Five large steps split (names the step)
- in text: Narrowing and type families (IDs here: T-0223; spans: 10 here; `database_to_xml` in 41, 50, 59; `schema_to_xml` in 41, 50, 59; 1 explained below)
- in text: Silent narrowing, closed (IDs here: R-0424; spans: 8 here; `cursor_to_xml` in 41, 50; `table_to_xml` in 41, 50)
- in text: Rollback loss and the startup check (IDs here: R-0424, R-1103, T-0223; spans: 10 here)
- in text: Step 02's proofs, DA to DE (names the step; spans: 12 here; `db.transaction(f).retry(n)` in 02; `spikes/` in 02)
- in text: Step 02, DG1 to DG4 (IDs here: T-0278; spans: 11 here; 2 explained below)
- in text: Parameter typing designed (DH2, A to K) (IDs here: T-0278; spans: 25 here; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02 third review, DJ3 (IDs here: R-1207, R-1208, R-1213, T-0278, T-0280; spans: 15 here)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1213; spans: 4 here; `'...'` in 14, 50, 55, 59; `<run>` in 38, 50, 52; `_morm.history` in 14, 38, 39, 52, 59; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `cfg(test)` in 14, 20, 45; `standard_conforming_strings` in 12, 14, 20, 39, 50, 52, 59; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: Step 03's question 16 (2026-12-09) (names the step; spans: 6 here)
- in text: Step 03's fix round 7 landed (2026-12-09) (IDs here: T-0334; spans: 4 here)
- in text: Step 04 built (2026-12-10) (names the step; spans: 3 here)
- in text: Step 04's review 1 choices (2026-12-10) (names the step; spans: 7 here; `__CHK_{table}_{name}__` in 06)
- in text: Step 04's fix round 1 landed (2026-12-10) (IDs here: R-1213, R-1299; spans: 3 here)
- in text: Step 04's fix round 2 landed (2026-12-10) (IDs here: R-1299; spans: 3 here)
- in text: Step 04's fix round 4 landed (2026-12-10) (IDs here: R-1213; spans: 4 here)
- in text: Step 05's questions (2026-12-16) (names the step; spans: 6 here; `bench.yml` in 48)
- in text: Step 05's review 1 choices (2026-12-16) (names the step; spans: 6 here)
- in text: Step 05's fix round 1 (2026-12-17) (IDs here: R-1302, T-0338; spans: 5 here)
- in text: Step 05's review 2 (2026-12-17) (IDs here: R-1208; spans: 1 here; 1 explained below)
- in text: Step 05's fix round 2 (2026-12-17) (names the step)
- in text: Step 05's fix 3 (2026-12-17) (names the step; spans: 1 here)
- in text: Step 09's review 1 (2026-12-17) (names the step)
- in text: Step 09's review 1 choices (2026-12-17) (names the step)
- in text: Step 09's fix round 1 (2026-12-17) (IDs here: R-1299; spans: 1 here)
- in text: Step 09's focused check 8 and merge (2026-12-23) (names the step)
- in text: Step 06 merged (2026-12-23) (names the step)
- in text: Step 13 built (2026-12-23) (names the step)
- in text: Step 13's question (2026-12-23) (names the step)
- in text: Step 13's review 1 (2026-12-23) (IDs here: R-0423, R-1214)
- in text: Step 13's review 1 choices (2026-12-23) (IDs here: R-1214)
- in text: Step 13's fix round 1 (2026-12-23) (IDs here: R-0425, R-1208, R-1213, R-1214)
- in text: Step 13's fix 1 choice (2026-12-23) (names the step)
- in text: Step 13's review 2 (2026-12-23) (names the step)
- in text: Step 13's review 2 choice (2026-12-23) (names the step)
- in text: Step 13's fix round 2 (2026-12-23) (names the step)
- in text: Step 13's review 3 (2026-12-23) (names the step)
- in text: Step 13's review 3 choice (2026-12-23) (names the step)
- in text: chrono unmaintained (2026-12-23) (names the step)
- in text: Dependency PRs merged (2026-12-23) (names the step)
- in text: Step 12's nightly fix merged (2026-12-23) (names the step)
- in text: Step 13's fix round 3 (2026-12-23) (IDs here: R-0049, R-0207, R-1212, T-0334)
- in text: Step 13's fix 3 choices (2026-12-23) (names the step)
- in text: Step 13's focused fix 4 (2026-12-23) (IDs here: R-0050)
- in text: Step 13's focused check 5 (2026-12-23) (names the step)
- in text: Step 13's check 5 choices (2026-12-23) (names the step)
- in text: Step 13's focused fix 5 (2026-12-23) (IDs here: R-1103, R-1207, R-1213, R-1302, T-0223, T-0338)
- in text: Step 13's focused check 6 and merge (2026-12-23) (names the step)
- in text: Step 14's part 3 question (2026-12-25) (IDs here: R-1103)

## Step 14: Statement caches and fragments

134 Decisions; 0 read, 134 in text.

- in text: Third review corrections (IDs here: R-0433, R-0764, R-0981, R-0983, T-0152; spans: 2 here; `down_map` in 51, 52, 58)
- in text: Stale connections recover in morm apps (IDs here: R-0981)
- in text: Cutover and view rewrites (IDs here: R-0981, R-0983, T-0152; spans: 5 here; `DROP VIEW` in 38, 39, 52; `LOCK TABLE` in 38, 39, 50, 52; `pg_get_viewdef` in 32, 38, 39, 52, 59)
- in text: Step 60's families designed (BI to BR) (IDs here: R-0434; spans: 7 here; `--fast` in 39, 41, 50, 60; `lossy` in 39, 41, 50, 60; `new IS NOT DISTINCT FROM CAST(old AS <new type>)` in 41, 60)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-0434; spans: 2 here; `--fast` in 39, 50, 52, 60; `Error::Unique` in 39, 50, 52, 60; `USING INDEX` in 39, 50, 52, 60; `pg_get_indexdef` in 39, 52, 60)
- in text: Step 02, DG1 to DG4 (IDs here: R-1104; spans: 11 here; 2 explained below)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0433, R-0716, R-0718, R-1104, T-0151, T-0222; spans: 27 here; 2 explained below)
- in text: Stale-statement design, SA to SH (IDs here: R-0718, R-0981, T-0151, T-0152, T-0153; spans: 24 here; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-0981, R-0982, R-1246, T-0152, T-0153; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-0981, R-1245, T-0314; spans: 9 here; `<run>` in 38, 50, 52; `_morm_retired_<migration>_<name>_<run>` in 38, 52)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-0981, T-0314; spans: 9 here; `down.sql` in 38, 52, 59; `up.sql` in 38, 52; 1 explained below)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-0981, T-0311; spans: 1 here)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-0981, T-0311; spans: 18 here)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-0981, R-1246, T-0311; spans: 6 here)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-0982, R-1245, R-1246, T-0311; spans: 7 here)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-0718, R-0981, R-0982, R-1245, R-1246, T-0306; spans: 3 here)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-0981, R-1246, T-0306, T-0314, T-0317; spans: 14 here; 1 explained below)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-0718, R-0982, R-1245, R-1246, R-1262, T-0306, T-0317; spans: 10 here; 1 explained below)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0718, R-0981, R-1245, R-1246, R-1262, R-1270, T-0152, T-0306, T-0311, T-0314, T-0317, T-0318; spans: 13 here; 1 explained below)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-0718, R-0982, R-1245, R-1262, T-0318; spans: 15 here; `SslMode::Disable` in 10, 42; `crates/morm-core/morm.toml` in 10, 42, 50; `morm-admin init` in 10, 42, 50; `sslmode = "disable"` in 10, 42, 50)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-0981, R-0982, R-1245, R-1270, T-0318; spans: 12 here; `# WARNING:` in 10, 42, 50, 59; `.env.example` in 10, 42, 50; `morm-admin init` in 10, 42, 50, 59)
- in text: `0A000` requests a repair once (IDs here: R-0718, R-1245, R-1270, T-0318; spans: 12 here)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-0718, R-1245, R-1270, T-0318; spans: 8 here; 1 explained below)
- in text: Sixteenth review fixed (ET1) (IDs here: R-0982, R-1270, T-0318; spans: 3 here)
- in text: Overlapping reads of `<n>` are ordered by ticket (IDs here: R-0981, R-0982, R-1246, R-1270, T-0318; spans: 4 here)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: R-0981, R-0982, R-1246, R-1270, T-0318; spans: 3 here; 1 explained below)
- in text: A `servers` pool setting (IDs here: R-1262, R-1270, R-1289, T-0318, T-0329; spans: 13 here; `# WARNING:` in 10, 50; 2 explained below)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: R-0981, R-0982, R-1246, R-1270, R-1289, T-0318; spans: 10 here)
- in text: Three stale-copy cases closed (IDs here: R-0718, R-0982, R-1246, R-1270, T-0318; spans: 6 here)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-0718, R-0981, R-1270, T-0311, T-0318; spans: 9 here)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: R-0718, R-0982, R-1246, R-1270, T-0318; spans: 8 here)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-0718, R-0981, R-0982, R-1245, R-1246, R-1270, T-0318; spans: 12 here; 3 explained below)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: R-0981, R-1270, T-0318; spans: 6 here)
- in text: Twentieth review fixed (EX1 to EX6) (IDs here: R-0981, R-1270; spans: 6 here)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: T-0311; spans: 7 here)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: R-0981, R-1270, T-0153, T-0311; spans: 3 here; 1 explained below)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0718, R-0981, R-1245, R-1246, R-1270, T-0151, T-0306, T-0311, T-0314, T-0318; spans: 4 here)
- in text: The five answers' three open questions (2026-11-25) (IDs here: R-0981, R-1245, R-1270, T-0151, T-0153, T-0318; spans: 4 here; 1 explained below)
- in text: The three answers' two open questions (2026-11-26) (IDs here: R-0981, R-1245, R-1270, T-0151, T-0153, T-0318; spans: 7 here)
- in text: The two answers' open question (2026-11-26) (IDs here: R-0981, R-1245, R-1270, T-0151, T-0153, T-0318; spans: 9 here; 1 explained below)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: R-0718, R-1245, T-0151, T-0153, T-0318; spans: 7 here)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: R-0718, R-1245, T-0151, T-0153; spans: 12 here)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: R-0718; spans: 6 here)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1246, R-1262, T-0311; spans: 6 here)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-0981; spans: 3 here)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-0981, R-1245, T-0152, T-0311; spans: 2 here)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-0981, R-0982, R-1246, R-1270; spans: 3 here)
- in text: The thirty-first review's fix (2026-12-02) (IDs here: R-0981; spans: 5 here)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-0981, R-1270; spans: 2 here)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-0981, R-1270, T-0311; spans: 3 here)
- in text: The read at open's leftovers (2026-12-02) (IDs here: R-0981; spans: 1 here)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-0981, R-0982, R-1270, T-0311; spans: 6 here)
- in text: The `<n>`-returns case (2026-12-02) (IDs here: R-0981; spans: 4 here)
- in text: xid wraparound (2026-12-02) (IDs here: R-0981; spans: 3 here)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-0981, R-0982, R-1270, T-0311; spans: 4 here; 1 explained below)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-0981, R-1270, T-0311; spans: 3 here)
- in text: The thirty-fourth review's fix (2026-12-03) (IDs here: R-0981, R-1270; spans: 1 here; 1 explained below)
- in text: The thirty-sixth review's fix (2026-12-03) (IDs here: R-0981, R-1270)
- in text: The thirty-seventh review's fix (2026-12-03) (IDs here: R-0981, R-1270; spans: 0 here; 2 explained below)
- in text: The thirty-eighth review's fix (2026-12-03) (IDs here: R-0981; spans: 2 here)
- in text: The thirty-ninth review's fix (2026-12-03) (IDs here: T-0311; spans: 4 here; 4 explained below)
- in text: The context budget (2026-12-04) (names the step; spans: 3 here)
- in text: The context budget, after PR #5's review (2026-12-04) (names the step; spans: 1 here)
- in text: Cross-step reads (2026-12-04) (names the step; spans: 2 here)
- in text: Step 14's budget (2026-12-04) (names the step)
- in text: The context budget, merged (2026-12-04) (names the step; spans: 1 here; 1 explained below)
- in text: Step 03's questions (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03's fix round 2 landed (2026-12-09) (names the step; spans: 3 here)
- in text: Step 03's fix round 3 landed (2026-12-09) (names the step; spans: 12 here)
- in text: Step 03's fix round 5 landed (2026-12-09) (names the step; spans: 4 here)
- in text: Step 03's fix round 6 landed (2026-12-09) (names the step; spans: 1 here)
- in text: Step 03's fix round 7 landed (2026-12-09) (names the step; spans: 4 here)
- in text: Step 03's fix round 8 landed (2026-12-09) (names the step; spans: 3 here)
- in text: Step 03's fix round 9 landed (2026-12-09) (names the step; spans: 1 here)
- in text: Step 04's fix round 1 landed (2026-12-10) (names the step; spans: 3 here)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (names the step; spans: 9 here)
- in text: Step 04's fix round 2 landed (2026-12-10) (names the step; spans: 3 here)
- in text: Step 10's fix round 3 landed (2026-12-10) (names the step; spans: 2 here)
- in text: Step 04's fix round 5 landed (2026-12-10) (names the step)
- in text: S10-24 and step 14's budget (2026-12-10) (names the step; spans: 3 here)
- in text: Step 10's fix round 4 landed (2026-12-16) (names the step; spans: 4 here)
- in text: Step 10's focused check 2 (2026-12-16) (names the step; spans: 5 here; 1 explained below)
- in text: Step 10's fix round 5 landed (2026-12-16) (names the step; spans: 2 here)
- in text: Step 08's fix round 1 (2026-12-24) (names the step)
- in text: Step 08's review 2 (2026-12-24) (names the step)
- in text: Step 56's focused check 5 and merge (2026-12-24) (names the step)
- in text: Step 14 built in part (2026-12-25) (IDs here: T-0152, T-0306, T-0311, T-0314, T-0318)
- in text: Step 14's questions (2026-12-25) (IDs here: R-1104, T-0151, T-0153, T-0311)
- in text: Step 14's build part 2 (2026-12-25) (IDs here: T-0306, T-0311)
- in text: Step 14's part 2 questions (2026-12-25) (IDs here: T-0152)
- in text: Step 14's build part 3 (2026-12-25) (IDs here: T-0152, T-0306)
- in text: Step 14's part 3 question (2026-12-25) (IDs here: T-0306)
- in text: Step 30's fix 4 question (2026-12-25) (names the step)
- in text: Step 14's review 1 (2026-12-25) (names the step)
- in text: Step 14's review 1 choices (2026-12-25) (names the step)
- in text: Step 30's fix round 5 (2026-12-25) (names the step)
- in text: Step 30's focused fix 6 (2026-12-25) (names the step)
- in text: Step 30's focused check 6 and merge (2026-12-25) (names the step)
- in text: Step 14's review 2 (2026-12-25) (names the step)
- in text: Step 14's review 2 choices (2026-12-25) (names the step)
- in text: Step 14's fix round 2 (2026-12-26) (IDs here: R-0981, T-0311)
- in text: Step 14's fix round 2b (2026-12-26) (names the step)
- in text: Step 14's review 3 (2026-12-26) (names the step)
- in text: Step 14's review 3 choices (2026-12-26) (names the step)
- in text: Step 14's focused fix 3 (2026-12-26) (IDs here: R-0981, R-1270, T-0311)
- in text: Step 14's focused check 4 (2026-12-26) (names the step)
- in text: Step 14's focused check 4 choice (2026-12-26) (names the step)
- in text: Step 14's focused fix 4 (2026-12-26) (names the step)
- in text: Step 14's focused check 5 (2026-12-26) (names the step)
- in text: Step 14 merged (2026-12-26) (IDs here: T-0349)
- in text: Step 31's build part 2 (2026-12-26) (names the step)
- in text: Step 31 merged (2026-12-27) (names the step)
- in text: Step 15's review 2 (2026-12-27) (names the step)
- in text: Step 15's review 2 choices (2026-12-27) (names the step)
- in text: Step 15's focused fix 2 (2026-12-28) (IDs here: R-0716, T-0349)
- in text: Test timing races (2027-01-01) (IDs here: R-0981, T-0311)
- in text: Owner answers (2027-01-01) (IDs here: R-0981)
- in text: The connection bound fixed (2027-01-01) (IDs here: R-0981, R-1270, T-0311, T-0318)
- in text: Step 15's fix 3 (2027-01-01) (IDs here: R-0716, T-0349)
- in text: Step 15's focused check 4 (2027-01-02) (names the step)
- in text: Step 15's fix 4 (2027-01-02) (IDs here: R-0707, R-0716, R-0718, R-0983)
- in text: PR #49's fixes (2027-01-02) (IDs here: R-0981, T-0311)
- in text: Cached reads that decode by an old type, design (2027-01-02) (names the step)
- in text: Step 15's focused check 5 (2027-01-02) (IDs here: R-0716)
- in text: Step 15's fix 5 (2027-01-02) (IDs here: R-0716, R-0718, R-0982, R-0983, R-1245, R-1246, R-1262, R-1289)
- in text: PR #49's second fixes (2027-01-02) (IDs here: R-0981)
- in text: The cached types fix built (2027-01-02) (IDs here: R-0716)
- in text: PR #50's fixes (2027-01-02) (names the step)
- in text: PR #49's question 11 built (2027-01-02) (IDs here: R-0981, R-1270, T-0311, T-0318)
- in text: Step 29's autovacuum test flake (2026-12-27) (names the step)
- in text: Step 14's fix round 1 (2026-12-25) (IDs here: R-1221, T-0281, T-0318)
- in text: Step 14's fix 1 question (2026-12-25) (IDs here: T-0318)
- in text: Cutover defaults and pushing through (IDs here: R-0981, R-0983, T-0152; spans: 3 here; `--terminate-blockers` in 39, 50, 52; `migrate --resume` in 39, 52)
- in text: Same-meaning checks and `USING` views (IDs here: R-0981, R-0983; spans: 2 here; `--fast` in 39, 52, 59)

## Step 15: Reads

40 Decisions; 0 read, 40 in text.

- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0387, T-0021; spans: 24 here; `#[morm::test]` in 10, 12, 13, 14, 16, 20, 41, 45, 56; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02 third review, DJ3 (IDs here: T-0283; spans: 15 here)
- in text: Step 55 second review, EF1 to EF9 (IDs here: T-0304; spans: 5 here; 3 explained below)
- in text: Step 03's questions (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0116, R-0335; spans: 3 here)
- in text: Step 03's questions 10 to 12 (2026-12-09) (IDs here: R-1222, T-0283; spans: 11 here; 3 explained below)
- in text: Step 03's fix round 3 landed (2026-12-09) (IDs here: R-1222, T-0283; spans: 11 here; `Db::connect()` in 03, 10, 11, 12, 14)
- in text: Step 03's question 15 (2026-12-09) (names the step; spans: 6 here)
- in text: Step 03's fix round 6 landed (2026-12-09) (IDs here: T-0330; spans: 1 here)
- in text: Step 14's build part 2 (2026-12-25) (IDs here: R-1309, T-0347)
- in text: Step 14's part 2 questions (2026-12-25) (names the step)
- in text: Step 14's build part 3 (2026-12-25) (names the step)
- in text: Step 14's part 3 question (2026-12-25) (IDs here: R-1314, T-0348)
- in text: Step 14 merged (2026-12-26) (names the step)
- in text: Step 31's build part 2 (2026-12-26) (IDs here: R-1309, R-1314)
- in text: Step 31 merged (2026-12-27) (names the step)
- in text: Step 15 built (2026-12-27) (IDs here: R-1309)
- in text: Step 15's questions (2026-12-27) (IDs here: R-0387, R-1314, T-0348)
- in text: Step 15's part 2 (2026-12-27) (IDs here: R-0387, R-1314, T-0348)
- in text: Step 15's review 1 (2026-12-27) (IDs here: R-0392, T-0304)
- in text: Step 15's review 1 choices (2026-12-27) (IDs here: R-0392)
- in text: Step 15's fix round 1 (2026-12-27) (IDs here: R-0392, T-0304)
- in text: Step 15's fix round 1 question (2026-12-27) (names the step)
- in text: Step 15's S15-11 built (2026-12-27) (names the step)
- in text: Step 15's review 2 (2026-12-27) (IDs here: R-1314)
- in text: Step 15's review 2 choices (2026-12-27) (names the step)
- in text: Step 15's focused fix 2 (2026-12-28) (IDs here: R-0392, R-1314)
- in text: Step 15's fix 2 question (2026-12-28) (names the step)
- in text: Owner answers (2027-01-01) (names the step)
- in text: Step 15's fix 3 (2027-01-01) (IDs here: R-1314, T-0350)
- in text: Step 15's focused check 4 (2027-01-02) (names the step)
- in text: Step 15's fix 4 (2027-01-02) (IDs here: R-0393, R-1309, R-1314, R-1317, T-0350, T-0352)
- in text: Cached reads that decode by an old type, design (2027-01-02) (IDs here: R-1309)
- in text: Step 15's focused check 5 (2027-01-02) (IDs here: T-0350)
- in text: Step 15's fix 5 (2027-01-02) (IDs here: T-0350)
- in text: Step 15's focused check 6 (2027-01-02) (names the step)
- in text: The cached types fix built (2027-01-02) (IDs here: R-1309, R-1317, T-0350, T-0353)
- in text: PR #50's review 1 (2027-01-02) (IDs here: R-1309, R-1317)
- in text: PR #50's fixes (2027-01-02) (IDs here: R-1317, T-0353)
- in text: Step 15's focused check 3 (2026-12-31) (names the step)

## Step 16: Raw SQL, related rows and keyset pages

13 Decisions; 0 read, 13 in text.

- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0412, R-0415; spans: 25 here; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02 third review, DJ3 (IDs here: R-1223, T-0299; spans: 15 here)
- in text: Step 02 fourth review, DK5 (IDs here: R-1223, R-1224, T-0284, T-0299; spans: 4 here; `::warning::` in 02, 10, 12, 22, 41, 50; `application_name` in 02, 10, 12, 22, 41, 50)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0403; spans: 3 here)
- in text: Step 03's question 15 (2026-12-09) (names the step; spans: 6 here)
- in text: Step 03's fix round 6 landed (2026-12-09) (IDs here: T-0331; spans: 1 here)
- in text: Step 13 built (2026-12-23) (names the step)
- in text: Step 13's fix round 3 (2026-12-23) (IDs here: R-0412, R-1223)
- in text: Step 15's review 1 (2026-12-27) (names the step)
- in text: Step 15's fix round 1 (2026-12-27) (names the step)
- in text: Step 15's fix 3 (2027-01-01) (IDs here: R-1242)
- in text: Cached reads that decode by an old type, design (2027-01-02) (names the step)
- in text: Owner answers (2027-01-02) (names the step)

## Step 17: Inserts

28 Decisions; 0 read, 28 in text.

- in text: CK, identity a model still sends (IDs here: R-0352, T-0097; spans: 7 here)
- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-0352, R-0355, R-1202, T-0275; spans: 9 here; `DO UPDATE SET` in 19; `LOCK TABLE ... IN SHARE MODE` in 50)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0350; spans: 24 here; `#[morm::test]` in 10, 12, 13, 14, 16, 20, 41, 45, 56; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0340; spans: 3 here)
- in text: Step 03's questions 10 to 12 (2026-12-09) (IDs here: R-0340; spans: 11 here; 3 explained below)
- in text: Step 03's fix round 3 landed (2026-12-09) (IDs here: R-0340; spans: 11 here; `Db::connect()` in 03, 10, 11, 12, 14)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (names the step; spans: 9 here)
- in text: Step 04's fix round 2 landed (2026-12-10) (IDs here: R-1301, T-0337; spans: 3 here)
- in text: Step 04's question 5 (2026-12-10) (IDs here: R-1301; spans: 6 here)
- in text: Step 04's review 2 (2026-12-10) (IDs here: R-1301; spans: 5 here; `dec(p,s)` in 04; `pg_catalog` in 04; `varchar(n)` in 04; 1 explained below)
- in text: Step 04's fix round 3 landed (2026-12-10) (IDs here: R-1301, T-0337; spans: 6 here; `varchar(n)` in 04)
- in text: Steps 04 and 10, review 3 choices (2026-12-10) (IDs here: R-1301, T-0337; spans: 12 here; `SQL_ASCII` in 04, 41; `nightly.yml` in 10, 41; `release.yml` in 10, 41; `varchar(n)` in 04, 41)
- in text: Step 04's fix round 4 landed (2026-12-10) (IDs here: R-1301, T-0337; spans: 4 here)
- in text: Step 09's fix round 1 (2026-12-17) (IDs here: T-0337; spans: 1 here)
- in text: Step 07 built (2026-12-24) (names the step)
- in text: Step 07's review 1 (2026-12-24) (names the step)
- in text: Step 07's review 1 choices (2026-12-24) (names the step)
- in text: Step 07's fix round 1 (2026-12-24) (IDs here: R-1301, T-0337)
- in text: Step 07's focused fix 3 (2026-12-24) (names the step)
- in text: Step 07's focused check 4 (2026-12-24) (IDs here: R-1301, T-0337)
- in text: Step 07's check 4 choice (2026-12-24) (IDs here: R-1301, T-0337)
- in text: Step 07's focused fix 4 (2026-12-24) (IDs here: R-1301, T-0337)
- in text: Step 07's focused check 5 and merge (2026-12-24) (IDs here: R-1301, T-0337)
- in text: Step 14's questions (2026-12-25) (names the step)
- in text: Step 14's build part 2 (2026-12-25) (IDs here: R-1310)
- in text: Step 14's part 2 questions (2026-12-25) (names the step)
- in text: Step 14's build part 3 (2026-12-25) (IDs here: R-1313)
- in text: The cached types fix built (2027-01-02) (IDs here: R-1313)

## Step 18: Updates and deletes

9 Decisions; 0 read, 9 in text.

- in text: Step 02 third review, DJ3 (IDs here: T-0286; spans: 15 here)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0381, R-0384; spans: 3 here)
- in text: Step 03's questions 10 to 12 (2026-12-09) (IDs here: R-1227; spans: 11 here; 3 explained below)
- in text: Step 03's fix round 3 landed (2026-12-09) (IDs here: R-1227; spans: 11 here; `Db::connect()` in 03, 10, 11, 12, 14)
- in text: Step 03's question 15 (2026-12-09) (names the step; spans: 6 here)
- in text: Step 03's fix round 6 landed (2026-12-09) (IDs here: T-0332; spans: 1 here)
- in text: Step 07's review 1 (2026-12-24) (names the step)
- in text: Step 07's review 1 choices (2026-12-24) (names the step)
- in text: Step 07's fix round 1 (2026-12-24) (IDs here: R-0362, T-0342)

## Step 19: Upsert

4 Decisions; 0 read, 4 in text.

- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-1203, T-0277; spans: 10 here; `LOCK TABLE ... IN SHARE MODE` in 50)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0378; spans: 3 here)
- in text: Step 14's questions (2026-12-25) (names the step)
- in text: Step 14's build part 2 (2026-12-25) (IDs here: R-1312)

## Step 20: Transactions

72 Decisions; 0 read, 72 in text.

- in text: Step 02 review, DF1 to DF10 (IDs here: R-0435, R-0442, R-0767; spans: 14 here; `42P18` in 02; 1 explained below)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0436, R-0984; spans: 26 here; `debug_print_parse` in 10, 13, 14, 15, 16, 17, 41, 45, 56; 2 explained below)
- in text: Stale-statement design, SA to SH (IDs here: R-0984; spans: 23 here; `ltree` in 14, 56; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-0984; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-0984, T-0312; spans: 7 here; `'...'` in 14, 50, 55, 59; `<run>` in 38, 50, 52; `_morm.history` in 14, 38, 39, 52, 59; `_morm_retired_<migration>_<name>_<run>` in 38, 52)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-0984, T-0312; spans: 9 here; `down.sql` in 38, 52, 59; `up.sql` in 38, 52; 1 explained below)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-0984, T-0312; spans: 1 here)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-0984, T-0312; spans: 17 here; `pg_terminate_backend` in 14, 52, 59)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-0984, T-0312; spans: 5 here; `SHOW CONFIG` in 14, 59)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-0984, T-0312; spans: 7 here)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-0984, T-0312; spans: 3 here)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-0984, T-0312; spans: 14 here; 1 explained below)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-0984, T-0312; spans: 10 here; 1 explained below)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0984, T-0312; spans: 13 here; 1 explained below)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-0984, T-0312; spans: 15 here; `SslMode::Disable` in 10, 42; `crates/morm-core/morm.toml` in 10, 42, 50; `morm-admin init` in 10, 42, 50; `sslmode = "disable"` in 10, 42, 50)
- in text: `init` writes a found socket loudly (ER2) (IDs here: T-0312, T-0319; spans: 12 here; `# WARNING:` in 10, 42, 50, 59; `.env.example` in 10, 42, 50; `morm-admin init` in 10, 42, 50, 59)
- in text: `0A000` requests a repair once (IDs here: R-1271, T-0312, T-0319; spans: 12 here)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1271, T-0312, T-0319; spans: 8 here; 1 explained below)
- in text: Sixteenth review fixed (ET1) (IDs here: T-0319; spans: 3 here)
- in text: Overlapping reads of `<n>` are ordered by ticket (IDs here: R-1271, T-0319; spans: 4 here)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: R-1271, T-0319; spans: 3 here; 1 explained below)
- in text: A `servers` pool setting (IDs here: T-0319; spans: 13 here; `# WARNING:` in 10, 50; 2 explained below)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: R-1271, T-0319; spans: 10 here)
- in text: Three stale-copy cases closed (IDs here: R-1271, T-0319; spans: 6 here)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-0984, R-1271, T-0312, T-0319; spans: 9 here)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: R-1271, T-0319; spans: 8 here)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-0436, R-0441, R-0984, R-1271, T-0312, T-0319; spans: 12 here; 3 explained below)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: R-0441, R-0984, R-1271, T-0312, T-0319; spans: 6 here)
- in text: Twentieth review fixed (EX1 to EX6) (IDs here: R-1271, T-0319; spans: 6 here)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: R-1271, T-0319; spans: 7 here)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: R-1271, T-0319; spans: 3 here; 1 explained below)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1271, T-0312, T-0319; spans: 4 here)
- in text: The five answers' three open questions (2026-11-25) (IDs here: R-1271, T-0312, T-0319; spans: 4 here; 1 explained below)
- in text: The three answers' two open questions (2026-11-26) (IDs here: R-1271, T-0312, T-0319; spans: 7 here)
- in text: The two answers' open question (2026-11-26) (IDs here: R-1271, T-0312, T-0319; spans: 9 here; 1 explained below)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: R-1271, T-0312, T-0319; spans: 7 here)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: R-0984, R-1271, T-0312, T-0319; spans: 12 here)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: R-0984, R-1271, T-0312, T-0319; spans: 6 here)
- in text: The twenty-sixth review's fix (2026-11-26) (IDs here: R-1271, T-0319; spans: 2 here)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-0984, R-1271, T-0319; spans: 6 here)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-0984, R-1271, T-0319; spans: 3 here)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-0984, T-0312, T-0319; spans: 2 here)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-1271, T-0319; spans: 3 here)
- in text: The thirty-first review's fix (2026-12-02) (IDs here: R-0984, R-1271, T-0319; spans: 5 here)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-0984, R-1271, T-0319; spans: 2 here)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-0984, R-1271, T-0319; spans: 3 here)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-0984, R-1271, T-0319; spans: 6 here)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-0984, R-1271, T-0319; spans: 4 here; 1 explained below)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-1271, T-0319; spans: 3 here)
- in text: The thirty-fourth review's fix (2026-12-03) (IDs here: R-1271, T-0319; spans: 1 here; 1 explained below)
- in text: The thirty-sixth review's fix (2026-12-03) (IDs here: R-1271)
- in text: The thirty-seventh review's fix (2026-12-03) (IDs here: R-1271, T-0319; spans: 0 here; 2 explained below)
- in text: The thirty-eighth review's fix (2026-12-03) (IDs here: R-1271, T-0319; spans: 2 here)
- in text: The context budget (2026-12-04) (names the step; spans: 3 here)
- in text: The context budget, after PR #5's review (2026-12-04) (names the step; spans: 1 here)
- in text: Cross-step reads (2026-12-04) (names the step; spans: 2 here)
- in text: Step 14's budget (2026-12-04) (names the step)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0435; spans: 3 here)
- in text: Step 14's questions (2026-12-25) (IDs here: T-0312)
- in text: Step 14's build part 2 (2026-12-25) (IDs here: T-0312)
- in text: Step 14's part 2 questions (2026-12-25) (IDs here: T-0312)
- in text: Step 14's build part 3 (2026-12-25) (IDs here: T-0312)
- in text: Step 14 merged (2026-12-26) (IDs here: R-1316)
- in text: The connection bound fixed (2027-01-01) (IDs here: R-1271)
- in text: Step 15's fix 3 (2027-01-01) (IDs here: R-1316, T-0351)
- in text: Step 15's focused check 4 (2027-01-02) (IDs here: R-1316)
- in text: Step 15's fix 4 (2027-01-02) (IDs here: R-0630, R-1316, T-0351)
- in text: Step 15's focused check 5 (2027-01-02) (IDs here: R-1316)
- in text: Step 15's fix 5 (2027-01-02) (IDs here: R-1316, T-0351)
- in text: Owner answers (2027-01-02) (IDs here: R-1316)
- in text: The cached types fix built (2027-01-02) (IDs here: R-1316, T-0351)
- in text: Step 15's focused check 3 (2026-12-31) (names the step)

## Step 21: Pool deadlocks

1 Decisions; 0 read, 1 in text.

- in text: Step 02 third review, DJ3 (IDs here: T-0290; spans: 14 here; `varchar` in 02, 10, 13, 15, 16, 18, 41, 50, 56)

## Step 22: Locks, timeouts and cancellation

11 Decisions; 0 read, 11 in text.

- in text: Step 02 review, DF1 to DF10 (IDs here: R-0453; spans: 12 here; `42P18` in 02; `Type::UNKNOWN` in 02, 20; `UNKNOWN` in 02, 20; 1 explained below)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0471; spans: 22 here; `#[morm::test]` in 10, 12, 13, 14, 16, 20, 41, 45, 56; `($n::type)` in 14, 20; `UNKNOWN` in 10, 12, 13, 14, 15, 16, 17, 20, 41, 45, 56; `debug_print_parse` in 10, 13, 14, 15, 16, 17, 41, 45, 56; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02 third review, DJ3 (IDs here: T-0104; spans: 14 here; `varchar` in 02, 10, 13, 15, 16, 18, 41, 50, 56)
- in text: Step 02 fourth review, DK5 (IDs here: R-0677, T-0104; spans: 6 here)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: T-0104; spans: 4 here; 1 explained below)
- in text: Stale-statement design, SA to SH (IDs here: T-0104; spans: 17 here; `Error::SchemaMismatch` in 14, 20, 41, 44, 50, 52, 56; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `import` in 14, 20, 37, 38, 41, 44, 50, 52, 58, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0453, R-0472; spans: 3 here)
- in text: Step 03's review 1 (2026-12-09) (IDs here: R-0474; spans: 3 here; `.max()` in 03, 10; `.min()` in 03, 10; 1 explained below)
- in text: Step 03's question 15 (2026-12-09) (names the step; spans: 6 here)
- in text: Step 03's fix round 6 landed (2026-12-09) (IDs here: T-0333; spans: 1 here)
- in text: Step 15's fix 4 (2027-01-02) (IDs here: R-0677)

## Step 23: JSON output and schemas

3 Decisions; 0 read, 3 in text.

- in text: Step 07's fix round 1 (2026-12-24) (IDs here: R-0483, T-0341)
- in text: Step 07's fix 1 questions (2026-12-24) (IDs here: R-0483)
- in text: Step 07's focused fix 2 (2026-12-24) (IDs here: R-0483, T-0341)

## Step 24: Hooks and write ordering

3 Decisions; 0 read, 3 in text.

- in text: Step 09's review 1 (2026-12-17) (names the step)
- in text: Step 09's review 1 choices (2026-12-17) (names the step)
- in text: Step 09's fix round 1 (2026-12-17) (IDs here: R-0237, R-0296, R-0299; spans: 1 here)

## Step 25: Hooks on upsert, batches and shutdown

0 Decisions; 0 read, 0 in text.


## Step 26: Groups on queries

6 Decisions; 0 read, 6 in text.

- in text: Step 07's fix 1 questions (2026-12-24) (IDs here: R-0259)
- in text: Step 07's focused fix 2 (2026-12-24) (IDs here: R-0259)
- in text: Step 08 built (2026-12-24) (names the step)
- in text: Step 08's review 1 (2026-12-24) (IDs here: R-0281)
- in text: Step 08's fix round 1 (2026-12-24) (IDs here: R-0281)
- in text: Step 15's review 1 (2026-12-27) (IDs here: R-0259)

## Step 27: Transactional outbox

4 Decisions; 0 read, 4 in text.

- in text: A `servers` pool setting (names the step; spans: 10 here; `# WARNING:` in 10, 50; `MORM_POOL_SERVERS` in 10, 14, 20, 50; `servers = "several"` in 10, 14, 20, 50; `target_session_attrs = "read-write"` in 10, 11, 14, 20, 50; 2 explained below)
- in text: Step 03's questions (2026-12-09) (names the step; spans: 11 here)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-0511; spans: 3 here)
- in text: Step 03's review 1 (2026-12-09) (IDs here: R-0515; spans: 3 here; `.max()` in 03, 10; `.min()` in 03, 10; 1 explained below)

## Step 28: Registration and `morm-mgr`

23 Decisions; 0 read, 23 in text.

- in text: Step 28 built (2026-12-24) (IDs here: R-0046)
- in text: Step 28's question (2026-12-24) (IDs here: R-0046)
- in text: Step 28's review 1 (2026-12-24) (names the step)
- in text: Step 28's review 1 choices (2026-12-24) (names the step)
- in text: Step 28's fix round 3 (2026-12-24) (IDs here: R-0046)
- in text: Step 28's fix 3 question (2026-12-24) (names the step)
- in text: Step 28's review 3 (2026-12-24) (names the step)
- in text: Step 28's review 3 choices (2026-12-24) (names the step)
- in text: Step 28's focused fix 4 (2026-12-24) (IDs here: R-0046)
- in text: Step 28's focused check 5 (2026-12-24) (IDs here: R-0046)
- in text: Step 28's check 5 choices (2026-12-24) (IDs here: R-0046)
- in text: Step 28's focused fix 5 (2026-12-24) (IDs here: R-0046)
- in text: Step 28's focused check 6 (2026-12-24) (IDs here: R-0046)
- in text: Step 28's check 6 choices (2026-12-24) (names the step)
- in text: Step 08's fix round 1 (2026-12-24) (names the step)
- in text: Step 28's focused fix 6 (2026-12-24) (IDs here: R-0046)
- in text: Step 28's fix 6 questions (2026-12-24) (names the step)
- in text: Step 28's focused check 7 and merge (2026-12-24) (IDs here: R-0046)
- in text: Step 28's fix round 1 (2026-12-24) (IDs here: R-0045, R-0046)
- in text: Step 28's fix 1 questions (2026-12-24) (names the step)
- in text: Step 28's focused fix 2 (2026-12-24) (IDs here: R-0046)
- in text: Step 28's review 2 (2026-12-24) (names the step)
- in text: Step 28's review 2 choices (2026-12-24) (names the step)

## Step 29: Schema IR, catalog and scratch

32 Decisions; 0 read, 32 in text.

- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1174, T-0259; spans: 7 here; `apt-get` in 41; `drop now` in 33, 38, 39, 41, 50; `purge --now` in 38, 39, 50; 1 explained below)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1286, T-0327; spans: 9 here)
- in text: Step 09's focused check 6 (2026-12-23) (names the step)
- in text: Step 09's check 6 choices (2026-12-23) (names the step)
- in text: Step 09's fix 6 (2026-12-23) (IDs here: R-0545)
- in text: Step 09's focused check 7 (2026-12-23) (IDs here: R-0545)
- in text: Step 09's check 7 choices (2026-12-23) (IDs here: R-0545)
- in text: Step 09's focused fix 7 (2026-12-23) (IDs here: R-0545)
- in text: Step 09's focused check 8 and merge (2026-12-23) (IDs here: R-0545)
- in text: Step 13's fix 1 choice (2026-12-23) (IDs here: R-0528)
- in text: Step 29 built (2026-12-24) (IDs here: R-0545)
- in text: Step 29's review 1 (2026-12-24) (names the step)
- in text: Step 29's review 1 choices (2026-12-24) (names the step)
- in text: Step 29's fix round 1 (2026-12-24) (IDs here: R-1174)
- in text: Step 29's review 2 (2026-12-24) (IDs here: R-1187)
- in text: Step 29's review 2 choices (2026-12-24) (names the step)
- in text: Step 29's fix round 2 (2026-12-24) (IDs here: R-0543, R-0546)
- in text: Step 29's review 3 (2026-12-24) (IDs here: R-0543)
- in text: Step 29's review 3 choice (2026-12-24) (names the step)
- in text: Step 29's focused fix 3 (2026-12-24) (IDs here: R-0543)
- in text: Step 56's focused check 5 and merge (2026-12-24) (names the step)
- in text: Step 29's focused check 4 (2026-12-24) (names the step)
- in text: Step 29's check 4 choices (2026-12-24) (IDs here: R-0546)
- in text: Step 29's focused fix 4 (2026-12-25) (IDs here: R-0546)
- in text: Step 29's focused check 5 and merge (2026-12-25) (names the step)
- in text: Step 14 built in part (2026-12-25) (names the step)
- in text: Step 30's fix round 1 (2026-12-25) (names the step)
- in text: Step 30's fix round 5 (2026-12-25) (IDs here: R-1183)
- in text: Step 14's fix round 2b (2026-12-26) (names the step)
- in text: Step 29's autovacuum test flake (2026-12-27) (names the step)
- in text: Step 29's flake fixed (2026-12-27) (names the step)
- in text: Step 28's focused check 7 and merge (2026-12-24) (names the step)

## Step 30: Diff and typed ops

41 Decisions; 0 read, 41 in text.

- in text: Third review corrections (IDs here: T-0183; spans: 2 here; `down_map` in 51, 52, 58)
- in text: Ops can extend the engine (IDs here: R-0987; spans: 2 here)
- in text: CF to CI, a partition's key and identity (IDs here: R-1175; spans: 5 here; `import` in 33, 34, 39, 41, 44, 50)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-1132, T-0274; spans: 10 here)
- in text: Step 06's review 1 choices (2026-12-18) (names the step)
- in text: Step 06's fix round 1 (2026-12-23) (IDs here: R-0547)
- in text: Step 06's review 2 choices (2026-12-23) (names the step; spans: 1 here)
- in text: Step 29's focused check 5 and merge (2026-12-25) (names the step)
- in text: Step 30 built (2026-12-25) (names the step)
- in text: Step 30's questions (2026-12-25) (IDs here: R-1199, T-0274)
- in text: Step 30's review 1 (2026-12-25) (IDs here: R-1200)
- in text: Step 30's review 1 choices (2026-12-25) (names the step)
- in text: Step 30's fix round 1 (2026-12-25) (IDs here: R-1132, R-1199, T-0274)
- in text: Step 30's fix 1 question (2026-12-25) (names the step)
- in text: Step 30's focused fix 2 (2026-12-25) (IDs here: R-1132, T-0274)
- in text: Step 30's fix 2 questions (2026-12-25) (names the step)
- in text: Step 14's build part 3 (2026-12-25) (names the step)
- in text: Step 30's focused fix 3 (2026-12-25) (IDs here: R-1132, R-1199, T-0274)
- in text: Step 30's fix 3 question (2026-12-25) (names the step)
- in text: Step 30's focused fix 4 (2026-12-25) (IDs here: R-1132, T-0274)
- in text: Step 30's fix 4 question (2026-12-25) (IDs here: R-1132, T-0274)
- in text: Step 30's review 2 (2026-12-25) (names the step)
- in text: Step 30's review 2 choices (2026-12-25) (IDs here: R-1132, T-0274)
- in text: Step 30's fix round 5 (2026-12-25) (IDs here: R-1132, R-1199, T-0274)
- in text: Step 30's fix 5 question and step 41's room (2026-12-25) (names the step)
- in text: Step 30's focused fix 6 (2026-12-25) (IDs here: R-1132, T-0274)
- in text: Step 30's review 3 (2026-12-25) (names the step)
- in text: Step 30's review 3 choices (2026-12-25) (names the step)
- in text: Step 30's focused fix 7 (2026-12-25) (IDs here: R-1132, R-1199, T-0274)
- in text: Step 30's fix 7 question (2026-12-25) (names the step)
- in text: Step 30's focused check 4 (2026-12-25) (names the step)
- in text: Step 30's check 4 choice (2026-12-25) (IDs here: R-1132)
- in text: Step 30's focused check 5 (2026-12-25) (names the step)
- in text: Step 30's check 5 choice (2026-12-25) (IDs here: R-1132)
- in text: Step 30's focused check 6 and merge (2026-12-25) (names the step)
- in text: Step 14's review 2 (2026-12-25) (names the step)
- in text: Step 14's fix round 2 (2026-12-26) (names the step)
- in text: Step 32's part 2 (2026-12-27) (names the step)
- in text: Step 32's part 2 question (2026-12-27) (names the step)
- in text: Step 32's part 3 (2026-12-27) (names the step)
- in text: Step 14's fix round 1 (2026-12-25) (names the step)

## Step 31: `lint`

21 Decisions; 0 read, 21 in text.

- in text: Ops can extend the engine (IDs here: R-0988; spans: 1 here; `op_data` in 30, 32, 33)
- in text: Step 30's focused check 6 and merge (2026-12-25) (names the step)
- in text: Step 14 merged (2026-12-26) (names the step)
- in text: Step 31 built in part (2026-12-26) (IDs here: R-0263, R-0427)
- in text: Step 31's questions (2026-12-26) (IDs here: R-0263, R-0427)
- in text: Step 31's build part 2 (2026-12-26) (IDs here: R-0263, R-0427, R-0619, R-1315)
- in text: Step 31's part 2 question (2026-12-26) (names the step)
- in text: Step 31's review 1 (2026-12-26) (names the step)
- in text: Step 31's review 1 choices (2026-12-26) (names the step)
- in text: Step 31's fix round 1 (2026-12-26) (IDs here: R-0263, R-0619, R-1315)
- in text: Step 31's review 2 (2026-12-26) (names the step)
- in text: Step 31's review 2 choices (2026-12-26) (names the step)
- in text: Step 31's fix round 2 (2026-12-26) (IDs here: R-0263, R-0619)
- in text: Step 31's fix round 2 question (2026-12-26) (names the step)
- in text: Step 31's focused check 3 (2026-12-26) (names the step)
- in text: Step 31 merged (2026-12-27) (names the step)
- in text: Step 15 built (2026-12-27) (names the step)
- in text: Step 32's fix round 1 (2026-12-31) (IDs here: R-0619)
- in text: Step 32's fix round 2 (2026-12-31) (IDs here: R-0619)
- in text: Step 32 built (2026-12-27) (IDs here: R-0619)
- in text: Step 32's part 2 (2026-12-27) (IDs here: R-0619)

## Step 32: Proof pipeline, files and decisions

56 Decisions; 0 read, 56 in text.

- in text: Third review corrections (IDs here: R-0593; spans: 2 here; `down_map` in 51, 52, 58)
- in text: Ops can extend the engine (IDs here: R-0587, R-0989; spans: 2 here)
- in text: Cutover and view rewrites (IDs here: R-0593; spans: 1 here; `%TYPE` in 14, 59; `22003` in 14, 39, 50, 52, 59; `DROP VIEW` in 38, 39, 52; `LOCK TABLE` in 38, 39, 50, 52; `USING` in 14, 38, 39, 50, 52; `integer out of range` in 14, 52, 59; `pg_depend` in 14, 38, 39, 50, 52, 59)
- in text: Exit codes (IDs here: R-0588, R-0593; spans: 7 here)
- in text: Stale function search, wider (IDs here: T-0209; holds none of its spans: step 32 holds T-0209, a refusal and an open decision together, not the search's rules; spans: 0 here; `EXECUTE` in 33, 59; `integer out of range` in 59; `numeric field overflow` in 59; `pg_depend` in 33, 38, 59; `value too long` in 59)
- in text: One general walk (IDs here: R-1095, T-0210; spans: 4 here; `pg_depend` in 33, 38, 50, 59)
- in text: Step 29's review 1 choices (2026-12-24) (names the step)
- in text: Step 29's fix round 1 (2026-12-24) (IDs here: R-0595)
- in text: Step 29's review 2 choices (2026-12-24) (names the step)
- in text: Step 29's fix round 2 (2026-12-24) (IDs here: R-0595)
- in text: Step 29's review 3 (2026-12-24) (IDs here: R-0595)
- in text: Step 29's focused fix 3 (2026-12-24) (IDs here: R-0595)
- in text: Step 29's focused check 4 (2026-12-24) (IDs here: R-0595)
- in text: Step 29's focused fix 4 (2026-12-25) (IDs here: R-0595)
- in text: Step 30 built (2026-12-25) (names the step)
- in text: Step 30's review 1 (2026-12-25) (names the step)
- in text: Step 30's review 1 choices (2026-12-25) (names the step)
- in text: Step 30's fix round 1 (2026-12-25) (IDs here: R-0989, T-0209)
- in text: Step 30's fix 1 question (2026-12-25) (names the step)
- in text: Step 30's focused fix 2 (2026-12-25) (IDs here: R-0989, T-0209)
- in text: Step 30's fix 2 questions (2026-12-25) (names the step)
- in text: Step 30's focused fix 3 (2026-12-25) (IDs here: R-0989, T-0209)
- in text: Step 30's review 2 (2026-12-25) (names the step)
- in text: Step 30's fix round 5 (2026-12-25) (IDs here: R-0989)
- in text: Step 30's focused fix 6 (2026-12-25) (names the step)
- in text: Step 30's focused fix 7 (2026-12-25) (IDs here: R-0989)
- in text: Step 31's questions (2026-12-26) (names the step)
- in text: Step 31's build part 2 (2026-12-26) (IDs here: R-0594)
- in text: Step 31's part 2 question (2026-12-26) (names the step)
- in text: Step 31's fix round 1 (2026-12-26) (IDs here: R-0594)
- in text: Step 31's focused check 3 (2026-12-26) (names the step)
- in text: Step 31 merged (2026-12-27) (names the step)
- in text: Step 32's fix round 1 (2026-12-31) (IDs here: R-0587, R-0590, R-0591, R-0594, R-0595, R-0596, R-0602, R-0949)
- in text: Step 32's review 2 (2026-12-31) (names the step)
- in text: Step 32's fix round 2 (2026-12-31) (IDs here: R-0591, R-0595, R-0596, R-0602, R-0949)
- in text: Step 32's review 3 (2027-01-01) (names the step)
- in text: Owner answers (2027-01-01) (names the step)
- in text: Step 32's fix round 3 (2027-01-01) (IDs here: R-0591, R-0593, R-0595, R-0602, R-0949)
- in text: Step 32's focused check 4 (2027-01-01) (names the step)
- in text: Step 32's fix 4 (2027-01-02) (IDs here: R-0593, R-0595, R-0949)
- in text: Step 32's focused check 5 (2027-01-02) (names the step)
- in text: Step 32's fix 5 (2027-01-02) (IDs here: R-0593)
- in text: Step 32's focused check 6 (2027-01-02) (names the step)
- in text: Owner answers (2027-01-02) (names the step)
- in text: Step 32's fix 6 (2027-01-02) (IDs here: R-0593, R-0595)
- in text: Step 32's focused check 7 (2027-01-02) (IDs here: R-0593)
- in text: Step 32 built (2026-12-27) (names the step)
- in text: Step 32's questions (2026-12-27) (names the step)
- in text: Step 29's flake fixed (2026-12-27) (names the step)
- in text: Step 32's part 2 (2026-12-27) (IDs here: R-0587)
- in text: Step 32's part 2 question (2026-12-27) (names the step)
- in text: Step 32's part 3 (2026-12-27) (IDs here: R-0587)
- in text: Step 32's part 3 question (2026-12-27) (IDs here: R-0595)
- in text: Step 32's part 4 (2026-12-27) (IDs here: R-0595)
- in text: Step 32's review 1 (2026-12-27) (names the step)
- in text: Step 32's review 1 choices (2026-12-27) (names the step)

## Step 33: Migration execution and recovery

32 Decisions; 0 read, 32 in text.

- in text: Ops can extend the engine (IDs here: R-0608; spans: 2 here)
- in text: Exit codes (IDs here: R-0608; spans: 7 here)
- in text: Stale function search, wider (IDs here: R-0608; spans: 2 here; `integer out of range` in 59; `numeric field overflow` in 59; `value too long` in 59)
- in text: One general walk (IDs here: R-0597, R-0615, R-0950; spans: 5 here)
- in text: Rollback loss and the startup check (IDs here: R-0615; spans: 10 here)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: T-0261; spans: 8 here; `apt-get` in 41; `purge --now` in 38, 39, 50; 1 explained below)
- in text: CF to CI, a partition's key and identity (IDs here: T-0263; spans: 6 here)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1186, T-0264; spans: 9 here; 2 explained below)
- in text: `0A000` requests a repair once (IDs here: R-1285, T-0326; spans: 11 here; `"3s"` in 14, 20)
- in text: Step 29's fix round 1 (2026-12-24) (names the step)
- in text: Step 30's review 1 choices (2026-12-25) (names the step)
- in text: Step 30's fix round 1 (2026-12-25) (IDs here: R-0608, T-0211)
- in text: Step 30's fix 2 questions (2026-12-25) (names the step)
- in text: Step 30's focused fix 3 (2026-12-25) (IDs here: R-0598, T-0211)
- in text: Step 30's fix round 5 (2026-12-25) (IDs here: R-0598, R-0608)
- in text: Step 30's focused fix 6 (2026-12-25) (IDs here: R-0598, T-0211)
- in text: Step 30's review 3 (2026-12-25) (names the step)
- in text: Step 30's focused fix 7 (2026-12-25) (IDs here: R-0598, T-0211)
- in text: Step 31's review 2 (2026-12-26) (names the step)
- in text: Step 31's focused check 3 (2026-12-26) (names the step)
- in text: Step 32's fix round 1 (2026-12-31) (IDs here: R-0600)
- in text: Step 32's review 2 (2026-12-31) (IDs here: R-0600)
- in text: Step 32's fix round 2 (2026-12-31) (IDs here: R-0600)
- in text: Step 32's review 3 (2027-01-01) (IDs here: R-0600)
- in text: Step 32's fix round 3 (2027-01-01) (IDs here: R-0600)
- in text: Step 32's fix 4 (2027-01-02) (IDs here: R-0600)
- in text: Step 32's fix 6 (2027-01-02) (IDs here: R-0600)
- in text: PR #50's focused check (2027-01-02) (IDs here: R-1248)
- in text: Owner answers (2027-01-02, evening) (IDs here: R-1248)
- in text: Correction on composites (2027-01-02) (IDs here: R-1248)
- in text: Step 32's part 2 (2026-12-27) (names the step)
- in text: Step 32's review 1 choices (2026-12-27) (names the step)

## Step 34: Rollback and crash recovery

24 Decisions; 0 read, 24 in text.

- in text: "Full chain" is defined in step 34 (names the step)
- in text: One general walk (IDs here: R-0951; spans: 3 here; `BEGIN ATOMIC` in 32, 33, 38, 50, 59; `pg_depend` in 33, 38, 50, 59)
- in text: Rollback loss and the startup check (IDs here: R-0951; spans: 10 here)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1177; spans: 7 here; `apt-get` in 41; `drop now` in 33, 38, 39, 41, 50; `purge --now` in 38, 39, 50; 1 explained below)
- in text: CF to CI, a partition's key and identity (IDs here: R-1177; spans: 6 here)
- in text: Final check, CJ1 to CJ8 (IDs here: R-0951; spans: 9 here; 2 explained below)
- in text: Step 30 built (2026-12-25) (names the step)
- in text: Step 30's review 1 (2026-12-25) (names the step)
- in text: Step 30's review 1 choices (2026-12-25) (names the step)
- in text: Step 30's fix round 1 (2026-12-25) (IDs here: R-1098, T-0212)
- in text: Step 30's fix 2 questions (2026-12-25) (names the step)
- in text: Step 30's focused fix 3 (2026-12-25) (IDs here: R-1098, T-0212)
- in text: Step 30's review 2 (2026-12-25) (names the step)
- in text: Step 30's fix round 5 (2026-12-25) (IDs here: R-1098, R-1177, T-0212)
- in text: Step 30's focused fix 6 (2026-12-25) (IDs here: R-1098, T-0212)
- in text: Step 30's review 3 (2026-12-25) (names the step)
- in text: Step 30's focused fix 7 (2026-12-25) (IDs here: R-1098, T-0212)
- in text: Step 32's fix 4 (2027-01-02) (IDs here: R-0601)
- in text: Step 32's fix 6 (2027-01-02) (IDs here: R-0601)
- in text: Step 32's part 2 (2026-12-27) (names the step)
- in text: Step 32's part 2 question (2026-12-27) (names the step)
- in text: Step 32's part 3 (2026-12-27) (IDs here: R-0951)
- in text: Step 32's part 3 question (2026-12-27) (names the step)
- in text: Step 32's part 4 (2026-12-27) (IDs here: R-0951)

## Step 35: Managed objects: declarations

5 Decisions; 0 read, 5 in text.

- in text: Third review corrections (IDs here: R-0964, R-0990; spans: 2 here; `down_map` in 51, 52, 58)
- in text: How `plpgsql_check` runs (IDs here: R-1065, T-0191; spans: 4 here; `PERFORM 'PRAGMA:...'` in 50, 55, 59; `makemigrations` in 38, 50, 55, 59; `plpgsql_check` in 38, 50, 55, 59; `plpgsql_check.mode` in 55, 59)
- in text: Step 28 built (2026-12-24) (names the step)
- in text: Step 28's question (2026-12-24) (names the step)
- in text: Step 28's fix round 1 (2026-12-24) (IDs here: R-0530)

## Step 36: Managed objects: catalog and ops

1 Decisions; 0 read, 1 in text.

- in text: Managed type declarations (names the step; spans: 1 here; 7 explained below)

## Step 37: Managed objects: dependencies

3 Decisions; 0 read, 3 in text.

- in text: Composite dependents split (IDs here: R-1060, T-0186; spans: 1 here)
- in text: Fifth review corrections (IDs here: R-1060, T-0186; spans: 1 here)
- in text: Stale-statement design, SA to SH (IDs here: R-0994; spans: 17 here; `Error::SchemaMismatch` in 14, 20, 41, 44, 50, 52, 56; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `RECONNECT` in 12, 14, 20, 22, 38, 41, 50, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)

## Step 38: Retire, purge and down with data

15 Decisions; 0 read, 15 in text.

- in text: Online column swap carries views (IDs here: R-0571; spans: 2 here)
- in text: The source search covers every schema (IDs here: R-0572)
- in text: Cutover and view rewrites (IDs here: R-0572, T-0122; spans: 5 here; `%TYPE` in 14, 59; `22003` in 14, 39, 50, 52, 59; `integer out of range` in 14, 52, 59)
- in text: How `plpgsql_check` runs (IDs here: R-0572; spans: 5 here; `EXECUTE` in 35, 50, 55, 59; `PERFORM 'PRAGMA:...'` in 50, 55, 59; `plpgsql_check.mode` in 55, 59)
- in text: Exit codes (IDs here: R-0572; spans: 7 here)
- in text: Stale function search, wider (IDs here: R-0572; spans: 1 here; `EXECUTE` in 33, 59; `integer out of range` in 59; `numeric field overflow` in 59; `value too long` in 59)
- in text: One general walk (IDs here: T-0122; spans: 5 here)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1172, T-0258; spans: 8 here; `ON ONLY` in 29, 33, 34, 39, 41; `apt-get` in 41; 1 explained below)
- in text: Stale-statement design, SA to SH (IDs here: R-0995; spans: 18 here; `Error::SchemaMismatch` in 14, 20, 41, 44, 50, 52, 56; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1062; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1062; spans: 7 here; `'...'` in 14, 50, 55, 59; `cfg(test)` in 14, 20, 45; `standard_conforming_strings` in 12, 14, 20, 39, 50, 52, 59; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-0586, R-0995, R-1062; spans: 8 here; `SET standard_conforming_strings = off` in 14, 20, 50, 59; `morm-tests` in 14, 20, 59; `repo_policy.rs` in 14, 20, 55, 59; 1 explained below)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0995, T-0309; spans: 4 here)
- in text: Owner answers (2027-01-01) (names the step)
- in text: Step 32's fix round 3 (2027-01-01) (IDs here: R-0576)

## Step 39: Safe forms

21 Decisions; 0 read, 21 in text.

- in text: Online column swap carries views (IDs here: R-0566, R-1061, T-0187; spans: 2 here)
- in text: Cutover and view rewrites (IDs here: R-1061, T-0187; spans: 6 here; `%TYPE` in 14, 59; `integer out of range` in 14, 52, 59)
- in text: Online widening of a referenced key, designed (IDs here: R-0566, R-0567, R-1072, T-0123, T-0196; spans: 3 here; `currval` in 40, 41, 50, 52, 60; `lastval` in 40, 41, 50, 52, 60)
- in text: Step 60's scope and edge cases (BE to BH) (names the step; spans: 7 here; `new = old` in 52, 60)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1072; spans: 9 here; `new IS NOT DISTINCT FROM CAST(old AS <new type>)` in 41, 60)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1151, T-0243; spans: 6 here)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-0319, R-0560, R-0562, R-1151, R-1152, R-1157, T-0243, T-0247; spans: 12 here)
- in text: BZ and CA, and the pooler install (IDs here: R-1160, T-0253; spans: 9 here; `libevent` in 41; 1 explained below)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1179, R-1184, T-0262; spans: 9 here; `apt-get` in 41; 1 explained below)
- in text: CF to CI, a partition's key and identity (IDs here: R-1168, T-0254; spans: 6 here)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1159, R-1167, T-0249, T-0253, T-0270; spans: 9 here; 2 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1063; spans: 7 here; `'...'` in 14, 50, 55, 59; `<run>` in 38, 50, 52; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `cfg(test)` in 14, 20, 45)
- in text: Unknown `morm.toml` keys are refused (names the step; spans: 6 here; 1 explained below)
- in text: Step 29's review 1 choices (2026-12-24) (names the step)
- in text: Step 29's fix round 1 (2026-12-24) (IDs here: R-1064)
- in text: Step 30's questions (2026-12-25) (names the step)
- in text: Step 30's fix round 1 (2026-12-25) (IDs here: R-1168, T-0254)
- in text: Step 30's focused fix 6 (2026-12-25) (names the step)
- in text: Widening a referenced key is online in 0.1 (IDs here: R-0567; spans: 2 here; 1 explained below)
- in text: Cutover defaults and pushing through (IDs here: R-1061, R-1072, T-0196; spans: 5 here)
- in text: Same-meaning checks and `USING` views (IDs here: R-1070, R-1071, T-0194, T-0195; spans: 3 here)

## Step 40: Production mode, revert and squash

5 Decisions; 0 read, 5 in text.

- in text: Fourth review corrections (names the step; spans: 1 here; `down_map` in 51, 58)
- in text: What the walk lists, and its limit (IDs here: R-0952, R-1101, T-0217; spans: 3 here)
- in text: Online widening of a referenced key, designed (IDs here: T-0236; spans: 5 here)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-0583, R-0618, R-0996, T-0157; spans: 1 here)
- in text: Step 30's focused fix 6 (2026-12-25) (names the step)

## Step 41: Rolling deploys

79 Decisions; 0 read, 79 in text.

- in text: Third review corrections (IDs here: R-0997, R-0998, R-1000; spans: 2 here; `down_map` in 51, 52, 58)
- in text: Walk details (IDs here: R-0612; spans: 2 here)
- in text: `Decimal` and widening (IDs here: R-0612, T-0220; spans: 4 here; `rust_decimal` in 50)
- in text: Narrowing and type families (IDs here: R-0612, T-0220; spans: 12 here; 1 explained below)
- in text: Silent narrowing, closed (IDs here: R-1108, T-0224; spans: 10 here)
- in text: Rollback loss and the startup check (IDs here: R-0612, R-1108, T-0229; spans: 10 here)
- in text: Online widening of a referenced key, designed (IDs here: T-0221; spans: 5 here)
- in text: Step 60's families designed (BI to BR) (IDs here: R-0612; spans: 10 here)
- in text: BZ and CA, and the pooler install (IDs here: T-0257; spans: 10 here; 1 explained below)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1180; spans: 9 here; `purge --now` in 38, 39, 50; 1 explained below)
- in text: CF to CI, a partition's key and identity (IDs here: R-1180; spans: 6 here)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1110, R-1116, R-1180, T-0225; spans: 9 here; 2 explained below)
- in text: CK, identity a model still sends (IDs here: R-1116, R-1190, R-1194, T-0271, T-0272; spans: 7 here)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-1116, R-1194, T-0271; spans: 10 here)
- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-1194; spans: 9 here; `DO UPDATE SET` in 19; `LOCK TABLE ... IN SHARE MODE` in 50)
- in text: Parameter typing designed (DH2, A to K) (names the step; spans: 25 here; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02, DI1 and DI2 (IDs here: R-1117, R-1234, T-0297; spans: 13 here)
- in text: Step 02 third review, DJ2 (IDs here: R-1234, T-0297; spans: 1 here)
- in text: Step 02 third review, DJ3 (IDs here: R-1117, T-0297; spans: 15 here)
- in text: Step 02 fourth review, DK5 (IDs here: R-1234, T-0297; spans: 6 here)
- in text: Stale-statement design, SA to SH (IDs here: R-0997, R-1116; spans: 20 here; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `ltree` in 14, 56; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1116, T-0313; spans: 5 here; 3 explained below)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-1116; spans: 12 here; `# WARNING:` in 10, 42, 50, 59; `.env.example` in 10, 42, 50; `morm-admin init` in 10, 42, 50, 59)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (names the step; spans: 8 here; `morm-admin init` in 10, 29, 42, 50)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1116; spans: 8 here; 1 explained below)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (names the step; spans: 6 here; `--cfg morm_loom` in 14, 20; `loom` in 14, 20)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0997; spans: 4 here)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-1116; spans: 3 here)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-1116; spans: 6 here)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-1116; spans: 4 here; 1 explained below)
- in text: The thirty-third review's FK1 (2026-12-02) (IDs here: R-1116; spans: 2 here; 1 explained below)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-1116; spans: 2 here; `pg_prepared_xacts` in 14, 20, 50)
- in text: The context budget, after PR #5's review (2026-12-04) (names the step; spans: 1 here)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (names the step; spans: 9 here)
- in text: Step 10's fix round 1 landed (2026-12-10) (IDs here: R-1117, R-1234, T-0297; spans: 2 here)
- in text: Step 10's fix round 2 landed (2026-12-10) (IDs here: R-1234; spans: 4 here; `pg_catalog.set_config` in 10)
- in text: Step 10's review 3 (2026-12-10) (IDs here: R-1234; spans: 1 here; 1 explained below)
- in text: Steps 04 and 10, review 3 choices (2026-12-10) (IDs here: R-1234; spans: 16 here)
- in text: Step 10's fix round 3 landed (2026-12-10) (IDs here: R-1234, T-0297; spans: 2 here)
- in text: Step 10's focused check (2026-12-10) (names the step; spans: 0 here; 1 explained below)
- in text: S10-24 and step 14's budget (2026-12-10) (names the step; spans: 3 here)
- in text: Step 10's fix round 4 landed (2026-12-16) (IDs here: R-1234, T-0297; spans: 4 here)
- in text: S10-27 and S10-28 (2026-12-16) (IDs here: T-0297; spans: 4 here)
- in text: Step 10's fix round 5 landed (2026-12-16) (IDs here: R-1234, T-0297; spans: 2 here)
- in text: Step 12's fix round 1 (2026-12-18) (names the step)
- in text: Step 09's fix round 1 (2026-12-17) (names the step; spans: 1 here)
- in text: Step 13's review 3 choice (2026-12-23) (names the step)
- in text: Step 13's fix round 3 (2026-12-23) (IDs here: R-1305, T-0339)
- in text: Step 13's focused check 5 (2026-12-23) (IDs here: R-1305)
- in text: Step 13's check 5 choices (2026-12-23) (IDs here: T-0339)
- in text: Step 13's focused fix 5 (2026-12-23) (IDs here: R-0612, T-0220, T-0339)
- in text: Step 07's review 2 (2026-12-24) (names the step)
- in text: Step 28's focused check 5 (2026-12-24) (names the step)
- in text: Step 08's review 1 (2026-12-24) (names the step)
- in text: Step 08's review 1 choices (2026-12-24) (names the step)
- in text: Step 08's fix round 1 (2026-12-24) (names the step)
- in text: Step 08's review 2 (2026-12-24) (names the step)
- in text: Step 08's focused fix 2 (2026-12-24) (names the step)
- in text: Step 56's fix round 1 (2026-12-24) (names the step)
- in text: Step 29's fix round 1 (2026-12-24) (names the step)
- in text: Step 29's review 2 (2026-12-24) (names the step)
- in text: Step 30's fix round 1 (2026-12-25) (names the step)
- in text: Step 30's focused fix 2 (2026-12-25) (names the step)
- in text: Step 14's build part 3 (2026-12-25) (names the step)
- in text: Step 30's focused fix 3 (2026-12-25) (names the step)
- in text: Step 30's focused fix 4 (2026-12-25) (names the step)
- in text: Step 30's fix 4 question (2026-12-25) (names the step)
- in text: Step 30's review 2 (2026-12-25) (names the step)
- in text: Step 30's review 2 choices (2026-12-25) (names the step)
- in text: Step 30's fix round 5 (2026-12-25) (names the step)
- in text: Step 30's fix 5 question and step 41's room (2026-12-25) (names the step)
- in text: Step 30's focused fix 6 (2026-12-25) (names the step)
- in text: Step 30's review 3 (2026-12-25) (names the step)
- in text: Step 30's focused fix 7 (2026-12-25) (IDs here: R-1195, T-0272)
- in text: Step 15's part 2 (2026-12-27) (names the step)
- in text: Step 32's questions (2026-12-27) (names the step)
- in text: Step 14's fix round 1 (2026-12-25) (names the step)
- in text: Step 28's fix round 1 (2026-12-24) (names the step)
- in text: Step 28's focused fix 2 (2026-12-24) (names the step)

## Step 42: `morm-admin init` and project setup

6 Decisions; 0 read, 6 in text.

- in text: Per-transaction `search_path` (EQ2) (names the step; spans: 19 here)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-0107, R-1280, R-1281, T-0324; spans: 15 here)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1281, R-1287, T-0328; spans: 9 here)
- in text: `morm-mgr` is a member of the app's workspace (IDs here: R-0058, R-1287, T-0328; spans: 11 here; 1 explained below)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1280; spans: 6 here; `shape_cache = 0` in 10, 14, 20, 41, 50; `statement_cache = 0` in 10, 14, 20, 41, 50; 1 explained below)
- in text: Step 28's fix round 1 (2026-12-24) (IDs here: R-0058)

## Step 43: `morm-admin doctor`

0 Decisions; 0 read, 0 in text.


## Step 44: `morm-admin import`

5 Decisions; 0 read, 5 in text.

- in text: CF to CI, a partition's key and identity (IDs here: T-0267; spans: 6 here)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1181, T-0267; spans: 9 here; 2 explained below)
- in text: Stale-statement design, SA to SH (IDs here: R-1001; spans: 18 here; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `RECONNECT` in 12, 14, 20, 22, 38, 41, 50, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1001; spans: 5 here; 3 explained below)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1001; spans: 4 here)

## Step 45: `sql!`, `check-sql`, test support and the loop detector

13 Decisions; 0 read, 13 in text.

- in text: Step 02's proofs, DA to DE (names the step; spans: 12 here; `db.transaction(f).retry(n)` in 02; `spikes/` in 02)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0431, T-0296; spans: 25 here; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1243, T-0303; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1243; spans: 5 here; `'...'` in 14, 50, 55, 59; `<run>` in 38, 50, 52; `_morm.history` in 14, 38, 39, 52, 59; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `standard_conforming_strings` in 12, 14, 20, 39, 50, 52, 59; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: Step 15's questions (2026-12-27) (IDs here: T-0295)
- in text: Step 15's part 2 (2026-12-27) (IDs here: R-1232, T-0295)
- in text: Step 15's review 1 choices (2026-12-27) (IDs here: R-1232)
- in text: Step 15's fix round 1 (2026-12-27) (IDs here: R-1232)
- in text: Step 15's fix 3 (2027-01-01) (IDs here: R-1243)
- in text: Step 15's fix 4 (2027-01-02) (names the step)
- in text: Owner answers (2027-01-02) (names the step)
- in text: Step 28's fix 1 questions (2026-12-24) (names the step)
- in text: Step 28's focused fix 2 (2026-12-24) (IDs here: R-0431)

## Step 46: `morm-admin size`

0 Decisions; 0 read, 0 in text.


## Step 47: Telemetry

2 Decisions; 0 read, 2 in text.

- in text: Third review corrections (IDs here: R-0741; spans: 2 here; `down_map` in 51, 52, 58)
- in text: A `servers` pool setting (names the step; spans: 10 here; `# WARNING:` in 10, 50; `MORM_POOL_SERVERS` in 10, 14, 20, 50; `servers = "several"` in 10, 14, 20, 50; `target_session_attrs = "read-write"` in 10, 11, 14, 20, 50; 2 explained below)

## Step 48: Benchmarks

7 Decisions; 0 read, 7 in text.

- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1269; spans: 7 here; `"0s"` in 10, 14, 20, 50, 59; `"off"` in 10, 14, 20, 50, 55, 59; `stale_first_failure_max` in 10, 14, 20, 50, 59; 1 explained below)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1269; spans: 6 here; `"0s"` in 10, 11, 12, 14, 20, 50, 59; `"off"` in 10, 11, 12, 14, 20, 50, 59; `max_prepared_statements = 200` in 12, 14, 20, 59; `proptest` in 14, 20; `stale_first_failure_max` in 10, 14, 20, 50, 59; `stale_pending_expiry = 0` in 10, 14, 20, 50; `tx.set_local` in 10, 14, 20, 50, 59; 1 explained below)
- in text: Three stale-copy cases closed (IDs here: R-1269; spans: 2 here; `"several"` in 14, 20, 50; `RECONNECT` in 14, 20, 50; `end_confirm` in 14, 20; `servers = "several"` in 14, 20, 50)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-1269; spans: 4 here; `.retry(2)` in 14, 20, 50; `53300` in 14, 20; `RECONNECT` in 14, 20, 50; `no_extra` in 14, 20; `server_lifetime` in 14, 20, 50)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: R-1269; spans: 3 here; `--cfg morm_loom` in 14, 20; `Db::connect` in 14, 20, 41; `finish_take` in 14, 20, 41; `loom` in 14, 20; `on_moved` in 14, 20, 41)
- in text: Step 05's questions (2026-12-16) (names the step; spans: 5 here; `<> 0` in 05, 13; `int2[]` in 05, 13)
- in text: Step 05's fix round 1 (2026-12-17) (names the step; spans: 3 here; `Error::OutOfRange` in 05, 13, 50; `varchar` in 04, 05, 13, 50)

## Step 49: Lock-order detector and hardening

1 Decisions; 0 read, 1 in text.

- in text: "Full chain" is defined in step 34 (names the step)

## Step 50: README and 0.1.0

108 Decisions; 3 read, 105 in text.

- read: Repo settings (names no step; read by step 50 (publishing runs under the `crates-io` environment); step 01 is done)
- read: `github-release` stays (names the step)
- read: Release tags are limited (names no step; read by step 50; step 01 built the release workflow)
- in text: Third review corrections (IDs here: R-1008, R-1058; spans: 2 here; `down_map` in 51, 52, 58)
- in text: Cutover and view rewrites (IDs here: R-1069; spans: 4 here; `%TYPE` in 14, 59; `DROP VIEW` in 38, 39, 52; `integer out of range` in 14, 52, 59; `pg_get_viewdef` in 32, 38, 39, 52, 59)
- in text: How `plpgsql_check` runs (IDs here: R-1068, R-1091; spans: 7 here; `plpgsql_check.mode` in 55, 59)
- in text: Functions that reach a column indirectly (IDs here: R-1068, R-1085, R-1094; spans: 1 here; `integer out of range` in 59; `numeric field overflow` in 59)
- in text: One general walk (IDs here: R-1069, R-1100; spans: 4 here; `--resume` in 32, 33, 34, 38, 59)
- in text: What the walk lists, and its limit (IDs here: R-1094; spans: 2 here; `--resume` in 40, 59)
- in text: `Decimal` and widening (IDs here: R-1085; spans: 5 here)
- in text: Narrowing and type families (IDs here: R-1085, R-1107; spans: 12 here; 1 explained below)
- in text: Silent narrowing, closed (IDs here: R-0893, R-1109; spans: 10 here)
- in text: Rollback loss and the startup check (IDs here: R-0881, R-1106, R-1120; spans: 10 here)
- in text: Online widening of a referenced key, designed (IDs here: R-1130; spans: 4 here; `min(cutover_lock_timeout, deadlock_timeout / (2 × locks))` in 39, 40, 41, 52, 60)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1129; spans: 7 here; `_morm_new_<name>` in 14, 39, 41, 60; `format_type` in 14, 39, 41, 60; `new IS NOT DISTINCT FROM CAST(old AS <new type>)` in 41, 60)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1156; spans: 4 here; `_morm_new_<name>` in 14, 39, 52, 60; `pg_get_indexdef` in 39, 52, 60)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-1129, R-1155, R-1166; spans: 11 here; `GROUP BY` in 39, 52, 60)
- in text: BZ and CA, and the pooler install (IDs here: R-1166, R-1171; spans: 4 here; `ADD COLUMN` in 39, 41, 52, 60; `DROP COLUMN` in 39, 41, 52, 60; `DROP NOT NULL` in 39, 41, 52, 60; `SET NOT NULL` in 39, 41, 52, 60; `UPDATE ONLY` in 39, 41, 52, 60; `libevent` in 41; 1 explained below)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1182; spans: 7 here; `ON ONLY` in 29, 33, 34, 39, 41; `apt-get` in 41; `attnotnull` in 29, 33, 34, 38, 39, 41; 1 explained below)
- in text: CF to CI, a partition's key and identity (IDs here: R-1189; spans: 6 here)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1165, R-1189, R-1193; spans: 8 here; `down.sql` in 33, 34, 39, 41, 44, 52, 60; 2 explained below)
- in text: CK, identity a model still sends (IDs here: R-1189, R-1197; spans: 6 here; `OVERRIDING SYSTEM VALUE` in 17, 41)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-1196, R-1201; spans: 9 here; `SEQUENCE NAME` in 30, 41, 57)
- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-0832, R-1196; spans: 6 here; `DO UPDATE SET` in 19; `INSERT` in 17, 19, 41; `OVERRIDING SYSTEM VALUE` in 17, 19, 41; `last_value` in 17, 19, 41; `setval` in 17, 19, 41)
- in text: CO, the cost of the safe sequence move (IDs here: R-1196, R-1204; spans: 3 here)
- in text: Step 02 review, DF1 to DF10 (IDs here: R-0865; spans: 12 here; `42P18` in 02; `Type::UNKNOWN` in 02, 20; `UNKNOWN` in 02, 20; 1 explained below)
- in text: Step 02, DG1 to DG4 (IDs here: R-1211; spans: 8 here; `$1::text[]` in 02, 10, 13, 14; `MORM_DB_TIMEZONE` in 02, 10, 12, 13, 14; `UNKNOWN` in 02, 10, 12, 13, 14; 2 explained below)
- in text: Step 02, DI1 and DI2 (IDs here: R-1119, R-1210; spans: 8 here; `Etc/GMT` in 02, 10, 12, 41; `MORM_DB_TIMEZONE` in 02, 10, 12, 41; `Universal` in 02, 10, 12, 41; `Zulu` in 02, 10, 12, 41; `current_setting('TimeZone')` in 02, 10, 12, 41)
- in text: Step 02 third review, DJ2 (IDs here: R-1210; spans: 1 here)
- in text: Step 02 third review, DJ3 (IDs here: R-1119, R-1210, R-1236; spans: 15 here)
- in text: Step 02 fourth review, DK5 (IDs here: R-1210, R-1236, R-1239; spans: 6 here)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: R-1236, R-1240; spans: 2 here; `max_prepared_statements = 200` in 12, 22; `tests/tests/repo_policy.rs` in 12, 22; 1 explained below)
- in text: Step 02 sixth review, DM1 to DM5 (IDs here: R-1240; spans: 1 here; `$GITHUB_OUTPUT` in 12; `ALLOWED` in 12; `curl` in 12; `docker run --user` in 12; `exit 0` in 12; `if:` in 12; `no_file_under_github_hides_a_failure` in 12; `nothing_switches_a_job_or_step_off` in 12; `tests/tests/repo_policy.rs` in 12)
- in text: Stale-statement design, SA to SH (IDs here: R-1084, R-1254; spans: 21 here; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `ltree` in 14, 56; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1249, R-1250, R-1255; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1084, R-1249, R-1250, R-1254; spans: 7 here; `_morm.history` in 14, 38, 39, 52, 59; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `cfg(test)` in 14, 20, 45; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-1084, R-1249, R-1250; spans: 7 here; `down.sql` in 38, 52, 59; `morm-tests` in 14, 20, 59; `repo_policy.rs` in 14, 20, 55, 59; `up.sql` in 38, 52; 1 explained below)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-1249, R-1250; spans: 1 here)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-1249, R-1250, R-1258; spans: 15 here; `53300` in 14, 20, 55, 59; `55P03` in 14, 20, 52, 59; `pg_terminate_backend` in 14, 52, 59)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-1249, R-1258; spans: 5 here; `SHOW CONFIG` in 14, 59)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-1250, R-1253, R-1258; spans: 7 here)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-1253, R-1258; spans: 3 here)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-1253, R-1258, R-1268; spans: 11 here; `60s` in 10, 14, 20; `MORM_POOL_*` in 10, 14, 20; `stale_cooldown = "1s"` in 14, 20; 1 explained below)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1249, R-1250, R-1253, R-1258; spans: 10 here; 1 explained below)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1249, R-1250, R-1253, R-1258, R-1266, R-1267, R-1268, R-1274, T-0321; spans: 11 here; `max_prepared_statements = 200` in 12, 14, 20, 59; `proptest` in 14, 20; 1 explained below)
- in text: Unknown `morm.toml` keys are refused (IDs here: R-1276; spans: 6 here; 1 explained below)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-1253, R-1263, R-1268, R-1276, R-1279; spans: 16 here; `Error::Connect` in 10, 14, 20, 42; `SslMode::Disable` in 10, 42; `sslmode = "require"` in 10, 14, 20, 42)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-1258, R-1278, R-1284; spans: 14 here; `MORM_MIGRATION_URL` in 10, 14, 20, 41, 42, 59)
- in text: `0A000` requests a repair once (IDs here: R-1272, R-1278; spans: 10 here; `"1s"` in 10, 14, 20, 33; `"3s"` in 14, 20)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1278; spans: 9 here)
- in text: `morm-mgr` is a member of the app's workspace (IDs here: R-1278; spans: 10 here; `compiler-artifact` in 10, 42; 1 explained below)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1272, R-1283, R-1284; spans: 8 here; 1 explained below)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: R-1288; spans: 3 here; 1 explained below)
- in text: A `servers` pool setting (IDs here: R-1288, R-1291; spans: 14 here; 2 explained below)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: R-1288; spans: 9 here; `finish_take` in 14, 20)
- in text: Three stale-copy cases closed (IDs here: R-1253, R-1258, R-1268; spans: 5 here; `end_confirm` in 14, 20)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-1249, R-1253, R-1265, R-1268, R-1272; spans: 7 here; `53300` in 14, 20; `no_extra` in 14, 20)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-1253, R-1292, R-1293; spans: 10 here; `25P02` in 14, 20; `crates/morm/proptest-regressions/stale_faults/` in 14, 20; 3 explained below)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: R-1292; spans: 5 here; `t0 + W` in 14, 20)
- in text: Twentieth review fixed (EX1 to EX6) (IDs here: R-1293; spans: 6 here)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: R-1253, R-1293, R-1294; spans: 7 here)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: R-1253, R-1293, R-1294; spans: 3 here; 1 explained below)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1249, R-1253, R-1258, R-1268, R-1293, R-1294; spans: 4 here)
- in text: The five answers' three open questions (2026-11-25) (IDs here: R-1249, R-1253, R-1294; spans: 4 here; 1 explained below)
- in text: The three answers' two open questions (2026-11-26) (IDs here: R-1253, R-1294; spans: 7 here)
- in text: The two answers' open question (2026-11-26) (IDs here: R-1253, R-1294; spans: 8 here; `es_ES.utf8` in 14, 20; 1 explained below)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: R-1253, R-1268, R-1292; spans: 7 here)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: R-1253, R-1268, R-1272, R-1292; spans: 12 here)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: R-1253, R-1268, R-1272; spans: 6 here)
- in text: The twenty-sixth review's fix (2026-11-26) (IDs here: R-1249, R-1253, R-1268, R-1272, R-1288; spans: 2 here)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1249, R-1250, R-1258, R-1268, R-1272, R-1288, R-1294; spans: 6 here)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-1249, R-1250, R-1268, R-1288, R-1292, R-1294; spans: 3 here)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-1249, R-1250; spans: 2 here)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-1249, R-1250, R-1253, R-1268, R-1272, R-1288, R-1294; spans: 3 here)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-1292; spans: 2 here)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-1249, R-1250, R-1268, R-1288, R-1292, R-1294; spans: 3 here)
- in text: The read at open's leftovers (2026-12-02) (IDs here: R-1292; spans: 1 here)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-1249, R-1250, R-1268, R-1288, R-1292, R-1294; spans: 4 here; `at_end` in 14, 20, 41, 59; `max + 1` in 14, 20, 41, 59)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-1249, R-1250, R-1268, R-1288, R-1294; spans: 3 here; `max + 1` in 14, 20, 41, 59; 1 explained below)
- in text: The thirty-third review's FK1 (2026-12-02) (IDs here: R-1288; spans: 2 here; 1 explained below)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-1288; spans: 3 here)
- in text: The thirty-fourth review's fix (2026-12-03) (IDs here: R-1288; spans: 1 here; 1 explained below)
- in text: The thirty-fifth review's fix (2026-12-03) (IDs here: R-1288, R-1292, R-1294; spans: 1 here)
- in text: The thirty-sixth review's fix (2026-12-03) (IDs here: R-1249, R-1250, R-1268, R-1288, R-1292, R-1294)
- in text: The thirty-seventh review's fix (2026-12-03) (IDs here: R-1288; spans: 0 here; 2 explained below)
- in text: The thirty-eighth review's fix (2026-12-03) (IDs here: R-1288; spans: 1 here; `max + 1` in 14, 20)
- in text: The context budget (2026-12-04) (names the step; spans: 3 here)
- in text: The context budget, after PR #5's review (2026-12-04) (names the step; spans: 1 here)
- in text: Step 14's budget (2026-12-04) (names the step)
- in text: Step 03's API questions (2026-12-09) (names the step; spans: 16 here)
- in text: Step 03's fix round 2 landed (2026-12-09) (IDs here: R-1295; spans: 3 here)
- in text: Step 03's fix round 7 landed (2026-12-09) (IDs here: R-1218, R-1296; spans: 4 here)
- in text: Step 03's review 3 (2026-12-09) (IDs here: R-1296)
- in text: Step 03's S3-10 (2026-12-09) (IDs here: R-1296; spans: 2 here)
- in text: Step 03's question 17 (2026-12-09) (IDs here: R-1296; spans: 2 here)
- in text: Steps 04 and 10, the owner's answers (2026-12-10) (IDs here: R-1272; spans: 9 here)
- in text: Step 10's fix round 1 landed (2026-12-10) (IDs here: R-1119, R-1237, R-1272; spans: 2 here)
- in text: Step 10's fix round 3 landed (2026-12-10) (IDs here: R-1119, R-1237; spans: 2 here)
- in text: S10-24 and step 14's budget (2026-12-10) (names the step; spans: 2 here; `parse_ident` in 14, 41)
- in text: Step 10's fix round 4 landed (2026-12-16) (IDs here: R-1237; spans: 3 here; `parse_ident` in 14, 41)
- in text: Step 05's fix round 1 (2026-12-17) (names the step; spans: 5 here)
- in text: Step 09's fix 2 (2026-12-18) (names the step)
- in text: Step 13's fix round 3 (2026-12-23) (IDs here: R-1306, T-0340)
- in text: Step 13's focused check 5 (2026-12-23) (IDs here: R-1306)
- in text: Step 13's focused fix 5 (2026-12-23) (IDs here: R-1306)
- in text: Step 15's fix 4 (2027-01-02) (IDs here: R-1253)
- in text: Step 15's fix 5 (2027-01-02) (IDs here: R-1253)
- in text: Cutover defaults and pushing through (IDs here: R-1075; spans: 4 here; `migrate --resume` in 39, 52)

## Step 51: Managed enums: add and reorder

6 Decisions; 0 read, 6 in text.

- in text: Third review corrections (IDs here: T-0164; spans: 3 here)
- in text: Fourth review corrections (names the step; spans: 2 here)
- in text: Online widening of a referenced key, designed (IDs here: R-1025; spans: 1 here; `--fast` in 39, 40, 41, 50, 52, 60; `currval` in 40, 41, 50, 52, 60; `lastval` in 40, 41, 50, 52, 60; `min(cutover_lock_timeout, deadlock_timeout / (2 × locks))` in 39, 40, 41, 52, 60)
- in text: Unknown `morm.toml` keys are refused (names the step; spans: 6 here; 1 explained below)
- in text: Step 32's fix round 1 (2026-12-31) (names the step)
- in text: Owner answers (2027-01-01) (names the step)

## Step 52: Managed enums: online swap

19 Decisions; 0 read, 19 in text.

- in text: Third review corrections (IDs here: R-1047, R-1049, R-1051, R-1052, T-0175, T-0177; spans: 3 here)
- in text: Online column swap carries views (IDs here: R-1049; spans: 2 here)
- in text: Cutover and view rewrites (IDs here: R-1047, R-1049, R-1050, R-1051, R-1052, T-0175; spans: 7 here; `%TYPE` in 14, 59)
- in text: Online widening of a referenced key, designed (IDs here: R-1048, R-1049, R-1052, T-0179, T-0197; spans: 5 here)
- in text: Step 60's scope and edge cases (BE to BH) (names the step; spans: 8 here)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1047, R-1049, R-1052, T-0177, T-0246; spans: 6 here)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-1052, R-1154, T-0177; spans: 12 here)
- in text: BZ and CA, and the pooler install (IDs here: R-1161; spans: 9 here; `libevent` in 41; 1 explained below)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1162, T-0251; spans: 9 here; 2 explained below)
- in text: Stale-statement design, SA to SH (IDs here: R-1049, R-1050, T-0175; spans: 20 here; `RECONNECT` in 12, 14, 20, 22, 38, 41, 50, 59; `disable:check` in 14, 20, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1050, T-0175; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1050, T-0175; spans: 8 here; `'...'` in 14, 50, 55, 59; `cfg(test)` in 14, 20, 45; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-1050, T-0175; spans: 8 here; `SET standard_conforming_strings = off` in 14, 20, 50, 59; `morm-tests` in 14, 20, 59; `repo_policy.rs` in 14, 20, 55, 59; 1 explained below)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-1050, T-0175, T-0315; spans: 1 here)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-1050, T-0315; spans: 14 here; `53300` in 14, 20, 55, 59; `MORM_PGBOUNCER_ADMIN_URLS` in 14, 20, 50, 59; `RECONNECT` in 14, 20, 50, 55, 59; `server_lifetime` in 14, 20, 50, 59)
- in text: Unknown `morm.toml` keys are refused (names the step; spans: 6 here; 1 explained below)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1049, R-1050, T-0175, T-0176, T-0315; spans: 4 here)
- in text: Cutover defaults and pushing through (IDs here: R-1049, T-0197; spans: 5 here)
- in text: Same-meaning checks and `USING` views (IDs here: T-0178; spans: 3 here)

## Step 53: Managed enums: dependents

1 Decisions; 0 read, 1 in text.

- in text: Fourth review corrections (names the step; spans: 1 here; `down_map` in 51, 58)

## Step 54: Managed enums: domains and composite types

0 Decisions; 0 read, 0 in text.


## Step 55: Proofs of the managed enum design

19 Decisions; 0 read, 19 in text.

- in text: Five large steps split (names the step)
- in text: Fourth review corrections (names the step; spans: 1 here; `down_map` in 51, 58)
- in text: How `plpgsql_check` runs (names the step; spans: 8 here)
- in text: Step 55, EA and the stale-statement design (names the step; spans: 1 here)
- in text: Step 55 second review, EF1 to EF9 (names the step; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (names the step; spans: 5 here; `<run>` in 38, 50, 52; `_morm.history` in 14, 38, 39, 52, 59; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `cfg(test)` in 14, 20, 45; `standard_conforming_strings` in 12, 14, 20, 39, 50, 52, 59; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: Step 55 fourth review, EH1 to EH8 (names the step; spans: 7 here; `SET standard_conforming_strings = off` in 14, 20, 50, 59; `down.sql` in 38, 52, 59; `morm-tests` in 14, 20, 59; `up.sql` in 38, 52; 1 explained below)
- in text: Step 55 fifth review, EI1 to EI9 (names the step; spans: 1 here)
- in text: Step 55 sixth review, EJ1 to EJ9 (names the step; spans: 13 here; `55P03` in 14, 20, 52, 59; `MORM_PGBOUNCER_ADMIN_URLS` in 14, 20, 50, 59; `[migrations] pgbouncer_admin_urls` in 14, 20, 50, 52, 59; `pg_terminate_backend` in 14, 52, 59; `server_lifetime` in 14, 20, 50, 59)
- in text: Step 55 seventh review, EK1 to EK8 (names the step; spans: 3 here; `SHOW CONFIG` in 14, 59; `server_lifetime` in 12, 14, 20, 50, 59; `so_reuseport` in 12, 14, 20, 50, 59)
- in text: Step 55 eighth review, EL1 to EL7 (names the step; spans: 6 here; `server_lifetime` in 12, 14, 20, 50, 59)
- in text: Step 55 ninth review, EM1 to EM6 (names the step; spans: 3 here)
- in text: Step 55 tenth review, EN1 to EN5 (names the step; spans: 9 here; `1s` in 10, 14, 20, 50; `60s` in 10, 14, 20; `MORM_POOL_*` in 10, 14, 20; `stale_cooldown = "1s"` in 14, 20; `stale_first_failure_max` in 10, 14, 20, 50; 1 explained below)
- in text: Step 55 eleventh review, EO1 to EO10 (names the step; spans: 8 here; `"0s"` in 10, 14, 20, 50, 59; `stale_first_failure_max` in 10, 14, 20, 50, 59; 1 explained below)
- in text: Step 55 twelfth review, and one consolidated stale-session design (names the step; spans: 2 here)
- in text: The review process (2026-12-04) (names the step; spans: 1 here; 1 explained below)
- in text: Step 55 approved and merged (2026-12-04) (names the step)
- in text: The context budget (2026-12-04) (names the step; spans: 3 here)
- in text: The review cap (2026-12-04) (names the step; spans: 0 here; 2 explained below)

## Step 56: Enums, domains and composite types in Rust

30 Decisions; 0 read, 30 in text.

- in text: Third review corrections (IDs here: R-0961, R-0979, R-0980, R-1055, R-1056, T-0150, T-0180, T-0182; spans: 2 here; `down_map` in 51, 52, 58)
- in text: Fourth review corrections (IDs here: R-1055; spans: 1 here; `down_map` in 51, 58)
- in text: Composite dependents split (names the step; spans: 1 here)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0961, R-0978, R-1233, T-0148; spans: 25 here; `($n::type)` in 14, 20; `tx.transaction_timeout` in 14, 20; 2 explained below)
- in text: Step 02 third review, DJ3 (IDs here: R-1233; spans: 15 here)
- in text: Stale-statement design, SA to SH (IDs here: R-0977, R-0978, R-1241, T-0148, T-0150, T-0301; spans: 18 here; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `RECONNECT` in 12, 14, 20, 22, 38, 41, 50, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `import` in 14, 20, 37, 38, 41, 44, 50, 52, 58, 59; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1241, T-0301; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1241; spans: 4 here; `'...'` in 14, 50, 55, 59; `<run>` in 38, 50, 52; `_morm.history` in 14, 38, 39, 52, 59; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `cfg(test)` in 14, 20, 45; `standard_conforming_strings` in 12, 14, 20, 39, 50, 52, 59; `standard_conforming_strings = on` in 14, 20, 39, 59)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0977; spans: 3 here; `verify` in 14, 20, 38, 41, 44, 50, 52, 58)
- in text: Step 03's fix round 7 landed (2026-12-09) (IDs here: T-0335; spans: 4 here)
- in text: Step 04's review 1 choices (2026-12-10) (IDs here: R-1055; spans: 7 here; `__CHK_{table}_{name}__` in 06)
- in text: Step 06's review 2 choices (2026-12-23) (names the step; spans: 1 here)
- in text: Step 06's fix 2 (2026-12-23) (IDs here: R-0961; spans: 1 here)
- in text: Step 08's focused check 3 and merge (2026-12-24) (IDs here: R-1308, T-0343)
- in text: Step 56 built (2026-12-24) (names the step)
- in text: Step 56's questions (2026-12-24) (names the step)
- in text: Step 56's review 1 (2026-12-24) (names the step)
- in text: Step 56's review 1 choices (2026-12-24) (names the step)
- in text: Step 56's fix round 1 (2026-12-24) (IDs here: R-1241, R-1308, T-0149, T-0181, T-0301, T-0343)
- in text: Step 56's fix 1 questions (2026-12-24) (names the step)
- in text: Step 56's focused fix 2 (2026-12-24) (IDs here: R-1241, R-1308, T-0344, T-0345)
- in text: Step 56's review 2 (2026-12-24) (names the step)
- in text: Step 56's review 2 choices (2026-12-24) (names the step)
- in text: Step 56's fix round 3 (2026-12-24) (IDs here: R-1241, R-1308, T-0343, T-0344, T-0346)
- in text: Step 56's review 3 (2026-12-24) (names the step)
- in text: Step 56's review 3 choice (2026-12-24) (names the step)
- in text: Step 56's focused fix 4 (2026-12-24) (IDs here: R-1308, T-0343, T-0346)
- in text: Step 56's focused check 5 and merge (2026-12-24) (names the step)
- in text: Step 29's focused fix 4 (2026-12-25) (names the step)
- in text: Step 28's focused check 7 and merge (2026-12-24) (names the step)

## Step 57: Managed objects: enums, domains, composite types and sequences

4 Decisions; 0 read, 4 in text.

- in text: Fourth review corrections (IDs here: R-0991, R-1059, T-0185; spans: 1 here; `down_map` in 51, 58)
- in text: Composite dependents split (IDs here: R-1059, T-0185; spans: 1 here)
- in text: Fifth review corrections (IDs here: R-1059, T-0185; spans: 1 here)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-0966, T-0145; spans: 10 here)

## Step 58: Managed enums: removing values and inverses

5 Decisions; 0 read, 5 in text.

- in text: Third review corrections (IDs here: R-1015, T-0160; spans: 3 here)
- in text: Fourth review corrections (IDs here: R-1027; spans: 2 here)
- in text: Exit codes (IDs here: R-1015; spans: 7 here)
- in text: Stale-statement design, SA to SH (IDs here: R-1023; spans: 17 here; `Error::SchemaMismatch` in 14, 20, 41, 44, 50, 52, 56; `READ COMMITTED` in 12, 14, 20, 50, 52, 59; `RECONNECT` in 12, 14, 20, 22, 38, 41, 50, 59; `_morm_retired_<label>` in 14, 20, 52, 59; `disable:check` in 14, 20, 59; `ltree` in 14, 56; `performance_warnings` in 14, 20, 41, 50, 59; 2 explained below)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1023; spans: 4 here)

## Step 59: Managed enums: stale functions and standbys

39 Decisions; 0 read, 39 in text.

- in text: Third review corrections (IDs here: T-0172; spans: 2 here; `down_map` in 51, 52, 58)
- in text: Fourth review corrections (names the step; spans: 1 here; `down_map` in 51, 58)
- in text: Fifth review corrections (IDs here: R-1038, R-1039, T-0168; spans: 1 here)
- in text: Stale plpgsql, one general rule (IDs here: R-1038, R-1039, R-1040, T-0168)
- in text: Stale connections recover in morm apps (IDs here: R-1040)
- in text: The source search covers every schema (IDs here: R-1038)
- in text: Cutover and view rewrites (IDs here: R-1040, T-0193; spans: 5 here; `DROP VIEW` in 38, 39, 52; `LOCK TABLE` in 38, 39, 50, 52; `USING` in 14, 38, 39, 50, 52)
- in text: How `plpgsql_check` runs (IDs here: R-1038, R-1076, T-0192, T-0198, T-0205; spans: 8 here)
- in text: Exit codes (IDs here: R-1040, R-1076, R-1078, R-1080, T-0168, T-0184, T-0198, T-0202; spans: 7 here)
- in text: Functions that reach a column indirectly (IDs here: R-1038, R-1040, R-1092, T-0206, T-0207; spans: 3 here)
- in text: Stale function search, wider (IDs here: R-1040, R-1081, T-0184, T-0208; spans: 5 here)
- in text: One general walk (IDs here: T-0216; spans: 5 here)
- in text: What the walk lists, and its limit (IDs here: T-0206; spans: 3 here)
- in text: Walk details (IDs here: R-1102, T-0218, T-0219; spans: 2 here)
- in text: `Decimal` and widening (IDs here: R-1092; spans: 4 here; `rust_decimal` in 50)
- in text: Narrowing and type families (IDs here: R-1102, T-0218; spans: 12 here; 1 explained below)
- in text: Stale-statement design, SA to SH (IDs here: R-1039, R-1040, R-1080, R-1093, T-0168, T-0171, T-0172, T-0310; spans: 22 here; `Error::SchemaMismatch` in 14, 20, 41, 44, 50, 52, 56; `ltree` in 14, 56; 2 explained below)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1040, R-1080, R-1083, R-1093, T-0310; spans: 5 here; 3 explained below)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1040, R-1080, R-1083, R-1093, T-0310; spans: 8 here; `<run>` in 38, 50, 52; `_morm_retired_<migration>_<name>_<run>` in 38, 52; `cfg(test)` in 14, 20, 45)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-1040, R-1080, R-1093, T-0310; spans: 10 here; `up.sql` in 38, 52; 1 explained below)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-1040, R-1093; spans: 1 here)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-1040, R-1256, T-0316; spans: 18 here)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-1256, T-0316; spans: 6 here)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-1040, R-1256, T-0316; spans: 7 here)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1040; spans: 10 here; 1 explained below)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1040, R-1256, T-0316; spans: 11 here; `proptest` in 14, 20; `stale_pending_expiry = 0` in 10, 14, 20, 50; 1 explained below)
- in text: Unknown `morm.toml` keys are refused (names the step; spans: 6 here; 1 explained below)
- in text: `init` writes a found socket loudly (ER2) (IDs here: T-0316; spans: 14 here; `.env.example` in 10, 42, 50)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1040; spans: 6 here)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-1040; spans: 3 here)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-1040; spans: 2 here)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-1040; spans: 3 here)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-1040; spans: 2 here)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-1040; spans: 3 here)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-1040; spans: 6 here)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-1040; spans: 4 here; 1 explained below)
- in text: The context budget, after PR #5's review (2026-12-04) (names the step; spans: 1 here)
- in text: Cross-step reads (2026-12-04) (names the step; spans: 2 here)
- in text: Same-meaning checks and `USING` views (IDs here: T-0184; spans: 2 here; `USING` in 14, 39, 52)

## Step 60: Online widening of a referenced key

10 Decisions; 0 read, 10 in text.

- in text: Online widening of a referenced key, designed (IDs here: R-1121, R-1126, T-0230; spans: 5 here)
- in text: Step 60's scope and edge cases (BE to BH) (names the step; spans: 8 here)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1121, R-1122, R-1124, R-1127, R-1150, T-0242; spans: 10 here)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1126; spans: 6 here)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-1125, R-1126, R-1149, T-0232, T-0241, T-0252; spans: 12 here)
- in text: BZ and CA, and the pooler install (IDs here: R-1126; spans: 9 here; `libevent` in 41; 1 explained below)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1127, R-1150, T-0233, T-0239; spans: 9 here; 2 explained below)
- in text: Unknown `morm.toml` keys are refused (names the step; spans: 6 here; 1 explained below)
- in text: Workflow scope (2026-12-23) (names the step)
- in text: Step 30's focused fix 6 (2026-12-25) (names the step)

## Decisions that name no step and no ID

- `morm-core` added: `contracts.md` lists `morm-core` and what it holds; step 01 built the crate
- Crate names reserved: step 50's text says the names are reserved at `0.0.0`
- Repo settings: read by step 50 (publishing runs under the `crates-io` environment); step 01 is done
- Rust data hooks run from `morm-mgr`: step 41's text (`--hooks ./morm-mgr`) and steps 28 and 42
- `db.upsert_many` named: step 19's R-0947
- `morm::pg_outbox!()` given its own requirement: step 27's R-0511
- Doctor, `lint` and `import` rules gathered: the moved sentences are in steps 31, 43 and 44
- Empty CI suites get test obligations: the test obligations it added, in their steps
- Release tags are limited: read by step 50; step 01 built the release workflow
- Managed enums get full management: steps 51 to 60's text
- Managed enums take new steps: steps 51 to 60's text; `Error::SchemaChanged` in `contracts.md`
- Fallback variants have no label: step 56's text ("This variant has no label")
- Dependabot PRs merged (2026-12-16): a record of dependency bumps merged into main; the lock file holds them
- Dependency PRs merged (2026-12-23): a record of dependency bumps merged into main; the lock file holds them
- serde minimum (2026-12-23): a dependency floor in Cargo.toml set by a deps PR; no step text holds it
- serde_json minimum (2026-12-23): a dependency floor in Cargo.toml set by a deps PR; no step text holds it
- `import` never writes `TextEnum`: step 44's text
- Changing a domain or composite: step 57's text
- Reviews trace plan changes: `rules.md`'s review rule
- Managed functions are proven by a real call: steps 38 and 59's text
- Function paths are proven statically where it matters: step 59's text
- `plpgsql_check` closing rules: step 59's text (`morm_plpgsql_check`)
- Answering decisions at `migrate` and `rollback`: steps 32 and 33's text (`--decide`, `_morm.decisions`)
- Built-ins that run query text count as code: step 59's text (`query_to_xml`)
- A type change never breaks a running app: steps 05, 13 and 41's text
- The settings file is a real `morm.toml`, not a template: step 10's text (`crates/morm-core/morm.toml`)
- `sslmode` defaults to `require` (EQ1): step 10's text
- `morm-admin` always carries TLS: steps 10 and 42's text
- The `<n>`-returns case, probed (2026-12-02): a probe's record; the rule is in step 14's R-0981
- The fortieth review's fix (2026-12-04): records only (FR1, FR2 in `proofs-history.md`)
- The forty-first review's nits (2026-12-04): records only (nits)
- A cutover gives way to live transactions: step 39's text (R-1072)
- Repo tooling moved to later work: `later-defo-build.plan`; nothing for a step to build
- Pinned commands and the failure-hiding check: step 01's text; step 01 is done
- `TextEnum` labels keep the Rust spelling: step 56's text
- Power-cut safety (2026-12-04): `coordinator-briefs.md`'s common rules and `rules.md`'s "Commit and push in small steps"; it binds how agents work, not what a step builds

## Code spans in no step file, and why

- `crates-io`: read: step 50 lists the Decisions that hold it
- `CARGO_REGISTRY_TOKEN`: read: step 50 lists the Decisions that hold it
- `v*`: read: step 50 lists the Decisions that hold it
- `contents: write`: read: step 50 lists the Decision that holds it; step 01 built it
- `github-release`: read: step 50 lists the Decision that holds it; step 01 built it
- `Decoders<M>`: in `contracts.md` as `Decoders<M: Model>`
- `migrate --fast`: in the step text as `--fast` on `migrate`
- `docker logs`: a record of the PR body's PgBouncer line (CJ5)
- `AsyncFnOnce + Clone`: in step 20 as `AsyncFnOnce(&Tx) -> Result<T> + Clone`
- `db.transaction(f).retry(n)`: the shape DA replaced
- `42P18`: a record of the first design's failure, which DH2 replaced
- `Type::UNKNOWN`: the first design, which DH2 replaced
- `UNKNOWN`: the first design, which DH2 replaced
- `unnest($1)`: DG3's untyped lists, which DH2 replaced
- `array_length($1, 1)`: DG3's untyped lists, which DH2 replaced
- `{M::F.field}`: in the step text as `${v: M::F.field}`
- `${v: RustType}`: in the step text as `${v: T}`
- `1.22.x`: a record of the apt version the fallback named, which DL1 ended
- `ALTER PROCEDURE ... SECURITY <current>`: the step text writes the no-op `ALTER` in its own words (R-1039)
- `ALTER FUNCTION ... COST <same>`: the step text writes the no-op `ALTER` in its own words (R-1039)
- `_morm_retired_<label>`: replaced by `_morm_retired_<random>_<label>` (R-0995)
- `U&''`: a record of the escaped pragma forms; the step refuses them by its own rule
- `E''`: a record of the escaped pragma forms; the step refuses them by its own rule
- `READ_AS_TEXT`: replaced by `READ_AS` in the same Decision
- `test-hooks`: removed by the tenth review's fix; T-0314 uses `stale_cooldown = "1s"`
- `stale_cooldown = "off"`: refused: step 14's settings list `"off"` among the refused values
- `crates/morm-core/morm.example.toml`: replaced by a real `morm.toml` ("The settings file is a real `morm.toml`")
- `morm.example.toml`: replaced by a real `morm.toml` in the same Decision
- `cargo build -p app`: in step 42 as `cargo build -p <app>`
- `MORM_DB_<FIELD>`: in step 10 as each field's own variable, such as `MORM_DB_HOST`
- `"primary"`: in step 10's `target_session_attrs` line
- `servers = "auto" | "one" | "several"`: in step 10 and step 14 (R-1289) as separate values
- `Tx::transaction`: in `contracts.md` as `impl Tx`'s `transaction`
- `2 x max`: in step 14 as `2 × max`
- `4 x max + 4`: in step 20 as `4 × max + 4`
- `zh_TW`: a record of the name test the next Decision removed
- `LATIN2`: a record of the name test this Decision removed
- `pg_upgrade`: a record of the probe; the rule is in R-0981's text
- `VACUUM FREEZE`: a record of the probe; the rule is in R-0981's text
- `FREEZE`: a record of the probe; the rule is in R-0981's text
- `COMMENT ... IS NULL`: in step 14 as `COMMENT ON SCHEMA _morm IS NULL`
- `FL2_OFF=1`: a model switch, a record
- `FO_OFF=1`: a model switch, a record
- `changed()`: in step 14 as `changed`
- `probes/xmin_probe10.sh`: a probe, a record
- `model/xid.rs`: the kept model, a record
- `plans/models/step-55/`: the kept model, a record
- `actionlint`: moved to later work by the same Decision
- `coordinator-briefs.md`: the review process binds reviews and the coordinator, not a step's build
- `archive.ubuntu.com`: a record of where the pooler install failed
- `plans/backlog.md`: the review cap binds reviews and the coordinator, not a step's build
- `plans/tools/autosave.sh`: power-cut safety binds agents and the coordinator, not a step's build
- `autosave/`: power-cut safety binds agents and the coordinator, not a step's build
- `autosave/<worktree>`: power-cut safety binds agents and the coordinator, not a step's build
- `core.fsync=all`: power-cut safety: a setting of the owner's local repo, not a step's build
- `Db::connect(url).await`: the Decision's example of a plain call; step 10 writes `Db::connect().await` and `connect_to(url)` (R-0333)
- `Db::options().max_conns(10).connect(url).await`: the Decision's example; step 10 writes it with the plan's option names, `Db::options().min(10).max(90).connect_to(url).await` (R-0333)
- `connect_to(..)`: in steps 10 to 12 as `connect_to(url)`
- `impl Into<T>`: S3-2's form for `.set`, which question 16 replaced with the registered `IntoField<T>` (`contracts.md`)
- `tests/tests/workspace.rs`: a record of where PRs #8 and #9 conflict, for the coordinator's merge, not a step's build

## Code spans in no step the Decision binds, and why

- CB to CD, retiring children, inherited objects and the bench install, `bench.yml`: CD's fallback, built in CI at `f45bb28` (step 01's workflows); step 48 runs `bench.yml` as it is
- Step 02 review, DF1 to DF10, `varchar(n)`: a column type in proof 9's matrix, which step 02 ran; it's done
- Twenty-second review fixed (EZ1 to EZ6), `_morm_retired_a`: an example of what Postgres answers without the reset; the rule is R-1294's, in step 50
- The thirty-ninth review's fix (2026-12-03), `CLUSTER`: a probe's record, which says "the step text needs nothing"
- The thirty-ninth review's fix (2026-12-03), `wal_level`: a probe's record, which says "the step text needs nothing"
- Widening a referenced key is online in 0.1, `later-defo-build.plan`: the file the work moved from; step 60 holds the design
- Managed type declarations, `#[pg_domain]`: the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)
- Managed type declarations, `#[pg_composite]`: the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)
- Managed type declarations, `#[pg_enum]`: the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)
- Managed type declarations, `morm::pg_sequence!`: the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)
- Managed type declarations, `OWNED BY`: the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)
- Managed type declarations, `lossy`: the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)
- Managed type declarations, `#[pg_type(name = "...")]`: the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)

## Bindings that hold none of the Decision's code spans, and why

- step 01, Step 02 sixth review, DM1 to DM5: step 01 is done; the CI rules DM fixed are in its workflows
- step 02, Step 02 seventh review, DN1 to DN4: step 02 is done; DN's CI rules are in step 01's workflows
- step 32, Stale function search, wider: step 32 holds T-0209, a refusal and an open decision together, not the search's rules
