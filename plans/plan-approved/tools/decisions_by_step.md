# INDEX Decisions, step by step

Made by `tools/decisions_by_step.py`, which says how it checks. For each step: every Decision that names it or one of its IDs, and whether the step reads it through its "Reads" list ("read") or holds it in its own text ("in text"). Decisions that name no step or ID are placed at the end.

## Step 01: Repo bootstrap and CI

6 Decisions; 0 read, 6 in text.

- in text: The repo is public (names the step)
- in text: `github-release` stays (IDs here: R-0795)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: R-0792)
- in text: Step 02 sixth review, DM1 to DM5 (names the step)
- in text: `0A000` requests a repair once (names the step)
- in text: Finishing step 01's review (names the step)

## Step 02: Proofs of the risky parts

12 Decisions; 0 read, 12 in text.

- in text: Step 02's proofs, DA to DE (names the step)
- in text: Step 02 review, DF1 to DF10 (names the step)
- in text: Step 02, DG1 to DG4 (names the step)
- in text: Step 02, DH1, and wall-clock time in 0.1 (names the step)
- in text: Step 02, DH2, DH3 and DH5: no guessing, detect every mismatch that can be detected (names the step)
- in text: Step 02, DI1 and DI2 (names the step)
- in text: Step 02 third review, DJ2 (names the step)
- in text: Step 02 third review, DJ3 (names the step)
- in text: Step 02 fourth review, DK5 (names the step)
- in text: Step 02 fifth review, DL1 to DL7 (names the step)
- in text: Step 02 sixth review, DM1 to DM5 (names the step)
- in text: Step 02 seventh review, DN1 to DN4 (names the step)

## Step 03: Freeze the contracts

2 Decisions; 0 read, 2 in text.

- in text: Step 55 approved and merged (2026-12-04) (names the step)
- in text: The context budget (2026-12-04) (names the step)

## Step 04: `#[model]`, names and types

0 Decisions; 0 read, 0 in text.


## Step 05: Type inference and decoding

4 Decisions; 0 read, 4 in text.

- in text: Narrowing and type families (IDs here: R-0202, R-0925)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1131, T-0237)
- in text: Step 02 review, DF1 to DF10 (IDs here: R-0186)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0201)

## Step 06: Bases, indexes and constraint names

0 Decisions; 0 read, 0 in text.


## Step 07: Views, input, patch and secret

0 Decisions; 0 read, 0 in text.


## Step 08: Group declarations and masks

0 Decisions; 0 read, 0 in text.


## Step 09: Declarative rules and `clean`

0 Decisions; 0 read, 0 in text.


## Step 10: Config, TLS and connecting

18 Decisions; 0 read, 18 in text.

- in text: Rollback loss and the startup check (IDs here: R-0060)
- in text: Step 02, DG1 to DG4 (IDs here: R-0060, R-1205, R-1206)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0060, R-1205, R-1206)
- in text: Step 02, DI1 and DI2 (IDs here: R-1235, T-0298)
- in text: Step 02 third review, DJ2 (IDs here: R-1205)
- in text: Step 02 third review, DJ3 (IDs here: R-1205)
- in text: Step 02 fourth review, DK5 (IDs here: R-1205)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-0060)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-0060)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0060, R-1261, R-1273, T-0320)
- in text: Unknown `morm.toml` keys are refused (IDs here: R-1261, R-1273, R-1275, T-0320, T-0322)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-0060, R-0111, R-1261, R-1277, T-0322, T-0323)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-0060, R-0062, R-0102, R-1273, R-1277, T-0320, T-0323, T-0325)
- in text: `0A000` requests a repair once (IDs here: R-1277)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1277, T-0323)
- in text: `morm-mgr` is a member of the app's workspace (IDs here: R-0111)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1277, R-1282, T-0325)
- in text: A `servers` pool setting (IDs here: R-0060, R-1273, R-1290, T-0320)

## Step 11: `morm::Pool`

4 Decisions; 0 read, 4 in text.

- in text: Stale-statement design, SA to SH (IDs here: R-0975)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0975)
- in text: A `servers` pool setting (names the step)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-0975)

## Step 12: `db.hold()`, jobs and PgBouncer

17 Decisions; 0 read, 17 in text.

- in text: Step 02, DG1 to DG4 (IDs here: R-0670)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0670)
- in text: Step 02, DI1 and DI2 (IDs here: R-0670)
- in text: Step 02 third review, DJ2 (IDs here: R-0670)
- in text: Step 02 third review, DJ3 (IDs here: R-0670)
- in text: Step 02 fourth review, DK5 (IDs here: R-0670, R-1238, T-0300)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: R-1238, T-0300)
- in text: Step 02 sixth review, DM1 to DM5 (IDs here: R-1238, T-0300)
- in text: Step 02 seventh review, DN1 to DN4 (IDs here: R-1238)
- in text: Stale-statement design, SA to SH (IDs here: R-0697, R-1238, R-1244)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1238)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1238)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-1238)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-1238)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-1238)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1238)
- in text: A `servers` pool setting (names the step)

## Step 13: Numbers and special types

9 Decisions; 0 read, 9 in text.

- in text: Five large steps split (names the step)
- in text: Narrowing and type families (IDs here: T-0223)
- in text: Silent narrowing, closed (IDs here: R-0424)
- in text: Rollback loss and the startup check (IDs here: R-0424, R-1103, T-0223)
- in text: Step 02's proofs, DA to DE (names the step)
- in text: Step 02, DG1 to DG4 (IDs here: T-0278)
- in text: Parameter typing designed (DH2, A to K) (IDs here: T-0278)
- in text: Step 02 third review, DJ3 (IDs here: R-1207, R-1208, R-1213, T-0278, T-0280)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1213)

## Step 14: Statement caches and fragments

26 Decisions; 0 read, 26 in text.

- in text: Third review corrections (IDs here: R-0433)
- in text: Step 60's families designed (BI to BR) (IDs here: R-0434)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-0434)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0433, R-0716)
- in text: A `servers` pool setting (names the step)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (names the step)
- in text: Twenty-second review fixed (EZ1 to EZ6) (names the step)
- in text: The EZ fix round's five open questions (2026-11-25) (names the step)
- in text: The five answers' three open questions (2026-11-25) (names the step)
- in text: The three answers' two open questions (2026-11-26) (names the step)
- in text: The two answers' open question (2026-11-26) (names the step)
- in text: The twenty-third review's fix (2026-11-26) (names the step)
- in text: The twenty-fourth review's fix (2026-11-26) (names the step)
- in text: The twenty-fifth review's fix (2026-11-26) (names the step)
- in text: The twenty-seventh review's fix (2026-11-26) (names the step)
- in text: The twenty-eighth review's fix (2026-11-27) (names the step)
- in text: The twenty-ninth review's fix (2026-11-27) (names the step)
- in text: The thirtieth review's fix (2026-11-27) (names the step)
- in text: The thirty-second review's fix (2026-12-02) (names the step)
- in text: The read at open's leftovers, written in (2026-12-02) (names the step)
- in text: xid wraparound, written in (2026-12-02) (names the step)
- in text: The thirty-third review's fix (2026-12-03) (names the step)
- in text: The thirty-fourth review's fix (2026-12-03) (names the step)
- in text: The thirty-seventh review's fix (2026-12-03) (names the step)
- in text: The thirty-eighth review's fix (2026-12-03) (names the step)
- in text: The context budget (2026-12-04) (names the step)

## Step 15: Reads

3 Decisions; 0 read, 3 in text.

- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0387, T-0021)
- in text: Step 02 third review, DJ3 (IDs here: T-0283)
- in text: Step 55 second review, EF1 to EF9 (IDs here: T-0304)

## Step 16: Raw SQL, related rows and keyset pages

3 Decisions; 0 read, 3 in text.

- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0412, R-0415)
- in text: Step 02 third review, DJ3 (IDs here: R-1223, T-0299)
- in text: Step 02 fourth review, DK5 (IDs here: R-1223, R-1224, T-0284, T-0299)

## Step 17: Inserts

3 Decisions; 0 read, 3 in text.

- in text: CK, identity a model still sends (IDs here: R-0352, T-0097)
- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-0352, R-0355, R-1202, T-0275)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0350)

## Step 18: Updates and deletes

1 Decisions; 0 read, 1 in text.

- in text: Step 02 third review, DJ3 (IDs here: T-0286)

## Step 19: Upsert

1 Decisions; 0 read, 1 in text.

- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-1203, T-0277)

## Step 20: Transactions

28 Decisions; 0 read, 28 in text.

- in text: Step 02 review, DF1 to DF10 (IDs here: R-0435, R-0442, R-0767)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0436)
- in text: Stale-session state machine, MA to ME, and a commented settings template (names the step)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-0436, R-0441)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: R-0441)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (names the step)
- in text: Twenty-second review fixed (EZ1 to EZ6) (names the step)
- in text: The EZ fix round's five open questions (2026-11-25) (names the step)
- in text: The five answers' three open questions (2026-11-25) (names the step)
- in text: The three answers' two open questions (2026-11-26) (names the step)
- in text: The two answers' open question (2026-11-26) (names the step)
- in text: The twenty-third review's fix (2026-11-26) (names the step)
- in text: The twenty-fourth review's fix (2026-11-26) (names the step)
- in text: The twenty-fifth review's fix (2026-11-26) (names the step)
- in text: The twenty-sixth review's fix (2026-11-26) (names the step)
- in text: The twenty-seventh review's fix (2026-11-26) (names the step)
- in text: The twenty-eighth review's fix (2026-11-27) (names the step)
- in text: The twenty-ninth review's fix (2026-11-27) (names the step)
- in text: The thirtieth review's fix (2026-11-27) (names the step)
- in text: The thirty-first review's fix (2026-12-02) (names the step)
- in text: The thirty-second review's fix (2026-12-02) (names the step)
- in text: The read at open's leftovers, written in (2026-12-02) (names the step)
- in text: xid wraparound, written in (2026-12-02) (names the step)
- in text: The thirty-third review's fix (2026-12-03) (names the step)
- in text: The thirty-fourth review's fix (2026-12-03) (names the step)
- in text: The thirty-seventh review's fix (2026-12-03) (names the step)
- in text: The thirty-eighth review's fix (2026-12-03) (names the step)
- in text: The context budget (2026-12-04) (names the step)

## Step 21: Pool deadlocks

1 Decisions; 0 read, 1 in text.

- in text: Step 02 third review, DJ3 (IDs here: T-0290)

## Step 22: Locks, timeouts and cancellation

6 Decisions; 0 read, 6 in text.

- in text: Step 02 review, DF1 to DF10 (IDs here: R-0453)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0471)
- in text: Step 02 third review, DJ3 (IDs here: T-0104)
- in text: Step 02 fourth review, DK5 (IDs here: R-0677, T-0104)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: T-0104)
- in text: Stale-statement design, SA to SH (IDs here: T-0104)

## Step 23: JSON output and schemas

0 Decisions; 0 read, 0 in text.


## Step 24: Hooks and write ordering

0 Decisions; 0 read, 0 in text.


## Step 25: Hooks on upsert, batches and shutdown

0 Decisions; 0 read, 0 in text.


## Step 26: Groups on queries

0 Decisions; 0 read, 0 in text.


## Step 27: Transactional outbox

1 Decisions; 0 read, 1 in text.

- in text: A `servers` pool setting (names the step)

## Step 28: Registration and `morm-mgr`

0 Decisions; 0 read, 0 in text.


## Step 29: Schema IR, catalog and scratch

2 Decisions; 0 read, 2 in text.

- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1174, T-0259)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1286, T-0327)

## Step 30: Diff and typed ops

4 Decisions; 0 read, 4 in text.

- in text: Third review corrections (IDs here: T-0183)
- in text: Ops can extend the engine (IDs here: R-0987)
- in text: CF to CI, a partition's key and identity (IDs here: R-1175)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-1132, T-0274)

## Step 31: `lint`

1 Decisions; 0 read, 1 in text.

- in text: Ops can extend the engine (IDs here: R-0988)

## Step 32: Proof pipeline, files and decisions

6 Decisions; 0 read, 6 in text.

- in text: Third review corrections (IDs here: R-0593)
- in text: Ops can extend the engine (IDs here: R-0587, R-0989)
- in text: Cutover and view rewrites (IDs here: R-0593)
- in text: Exit codes (IDs here: R-0588, R-0593)
- in text: Stale function search, wider (IDs here: T-0209)
- in text: One general walk (IDs here: R-1095, T-0210)

## Step 33: Migration execution and recovery

9 Decisions; 0 read, 9 in text.

- in text: Ops can extend the engine (IDs here: R-0608)
- in text: Exit codes (IDs here: R-0608)
- in text: Stale function search, wider (IDs here: R-0608)
- in text: One general walk (IDs here: R-0597, R-0615, R-0950)
- in text: Rollback loss and the startup check (IDs here: R-0615)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: T-0261)
- in text: CF to CI, a partition's key and identity (IDs here: T-0263)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1186, T-0264)
- in text: `0A000` requests a repair once (IDs here: R-1285, T-0326)

## Step 34: Rollback and crash recovery

6 Decisions; 0 read, 6 in text.

- in text: "Full chain" is defined in step 34 (names the step)
- in text: One general walk (IDs here: R-0951)
- in text: Rollback loss and the startup check (IDs here: R-0951)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1177)
- in text: CF to CI, a partition's key and identity (IDs here: R-1177)
- in text: Final check, CJ1 to CJ8 (IDs here: R-0951)

## Step 35: Managed objects: declarations

2 Decisions; 0 read, 2 in text.

- in text: Third review corrections (IDs here: R-0964, R-0990)
- in text: How `plpgsql_check` runs (IDs here: R-1065, T-0191)

## Step 36: Managed objects: catalog and ops

1 Decisions; 0 read, 1 in text.

- in text: Managed type declarations (names the step)

## Step 37: Managed objects: dependencies

3 Decisions; 0 read, 3 in text.

- in text: Composite dependents split (IDs here: R-1060, T-0186)
- in text: Fifth review corrections (IDs here: R-1060, T-0186)
- in text: Stale-statement design, SA to SH (IDs here: R-0994)

## Step 38: Retire, purge and down with data

13 Decisions; 0 read, 13 in text.

- in text: Online column swap carries views (IDs here: R-0571)
- in text: The source search covers every schema (IDs here: R-0572)
- in text: Cutover and view rewrites (IDs here: R-0572, T-0122)
- in text: How `plpgsql_check` runs (IDs here: R-0572)
- in text: Exit codes (IDs here: R-0572)
- in text: Stale function search, wider (IDs here: R-0572)
- in text: One general walk (IDs here: T-0122)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1172, T-0258)
- in text: Stale-statement design, SA to SH (IDs here: R-0995)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1062)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1062)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-0586, R-0995, R-1062)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0995, T-0309)

## Step 39: Safe forms

16 Decisions; 0 read, 16 in text.

- in text: Online column swap carries views (IDs here: R-0566, R-1061, T-0187)
- in text: Cutover and view rewrites (IDs here: R-1061, T-0187)
- in text: Online widening of a referenced key, designed (IDs here: R-0566, R-0567, R-1072, T-0123, T-0196)
- in text: Step 60's scope and edge cases (BE to BH) (names the step)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1072)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1151, T-0243)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-0319, R-0560, R-0562, R-1151, R-1152, R-1157, T-0243, T-0247)
- in text: BZ and CA, and the pooler install (IDs here: R-1160, T-0253)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1179, R-1184, T-0262)
- in text: CF to CI, a partition's key and identity (IDs here: R-1168, T-0254)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1159, R-1167, T-0249, T-0253, T-0270)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1063)
- in text: Unknown `morm.toml` keys are refused (names the step)
- in text: Widening a referenced key is online in 0.1 (IDs here: R-0567)
- in text: Cutover defaults and pushing through (IDs here: R-1061, R-1072, T-0196)
- in text: Same-meaning checks and `USING` views (IDs here: R-1070, R-1071, T-0194, T-0195)

## Step 40: Production mode, revert and squash

4 Decisions; 0 read, 4 in text.

- in text: Fourth review corrections (names the step)
- in text: What the walk lists, and its limit (IDs here: R-0952, R-1101, T-0217)
- in text: Online widening of a referenced key, designed (IDs here: T-0236)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-0583, R-0618, R-0996, T-0157)

## Step 41: Rolling deploys

31 Decisions; 0 read, 31 in text.

- in text: Third review corrections (IDs here: R-0997, R-0998, R-1000)
- in text: Walk details (IDs here: R-0612)
- in text: `Decimal` and widening (IDs here: R-0612)
- in text: Narrowing and type families (IDs here: R-0612)
- in text: Silent narrowing, closed (IDs here: R-1108)
- in text: Rollback loss and the startup check (IDs here: R-0612, R-1108)
- in text: Step 60's families designed (BI to BR) (IDs here: R-0612)
- in text: BZ and CA, and the pooler install (IDs here: T-0257)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1180)
- in text: CF to CI, a partition's key and identity (IDs here: R-1180)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1110, R-1116, R-1180)
- in text: CK, identity a model still sends (IDs here: R-1116, R-1190, R-1194)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-1116, R-1194)
- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-1194)
- in text: Parameter typing designed (DH2, A to K) (names the step)
- in text: Step 02, DI1 and DI2 (IDs here: R-1117, R-1234)
- in text: Step 02 third review, DJ2 (IDs here: R-1234)
- in text: Step 02 third review, DJ3 (IDs here: R-1117)
- in text: Step 02 fourth review, DK5 (IDs here: R-1234)
- in text: Stale-statement design, SA to SH (IDs here: R-0997, R-1116)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1116)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-1116)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (names the step)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1116)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (names the step)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0997)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-1116)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-1116)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-1116)
- in text: The thirty-third review's FK1 (2026-12-02) (IDs here: R-1116)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-1116)

## Step 42: `morm-admin init` and project setup

5 Decisions; 0 read, 5 in text.

- in text: Per-transaction `search_path` (EQ2) (names the step)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-0107, R-1280, R-1281, T-0324)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1281, R-1287, T-0328)
- in text: `morm-mgr` is a member of the app's workspace (IDs here: R-0058, R-1287, T-0328)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1280)

## Step 43: `morm-admin doctor`

0 Decisions; 0 read, 0 in text.


## Step 44: `morm-admin import`

5 Decisions; 0 read, 5 in text.

- in text: CF to CI, a partition's key and identity (IDs here: T-0267)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1181, T-0267)
- in text: Stale-statement design, SA to SH (IDs here: R-1001)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1001)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1001)

## Step 45: `sql!`, `check-sql`, test support and the loop detector

4 Decisions; 0 read, 4 in text.

- in text: Step 02's proofs, DA to DE (names the step)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0431, T-0296)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1243, T-0303)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1243)

## Step 46: `morm-admin size`

0 Decisions; 0 read, 0 in text.


## Step 47: Telemetry

2 Decisions; 0 read, 2 in text.

- in text: Third review corrections (IDs here: R-0741)
- in text: A `servers` pool setting (names the step)

## Step 48: Benchmarks

5 Decisions; 0 read, 5 in text.

- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1269)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1269)
- in text: Three stale-copy cases closed (IDs here: R-1269)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-1269)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: R-1269)

## Step 49: Lock-order detector and hardening

1 Decisions; 0 read, 1 in text.

- in text: "Full chain" is defined in step 34 (names the step)

## Step 50: README notices on migrations, and 0.1.0

51 Decisions; 3 read, 48 in text.

- read: Repo settings (names no step; read by step 50 (publishing runs under the `crates-io` environment); step 01 is done)
- read: `github-release` stays (names the step)
- read: Release tags are limited (names no step; read by step 50; step 01 built the release workflow)
- in text: Functions that reach a column indirectly (IDs here: R-1085)
- in text: `Decimal` and widening (IDs here: R-1085)
- in text: Narrowing and type families (IDs here: R-1085, R-1107)
- in text: Rollback loss and the startup check (IDs here: R-1106)
- in text: Online widening of a referenced key, designed (IDs here: R-1130)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1129)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1156)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-1129, R-1155, R-1166)
- in text: BZ and CA, and the pooler install (IDs here: R-1166, R-1171)
- in text: CB to CD, retiring children, inherited objects and the bench install (IDs here: R-1182)
- in text: CF to CI, a partition's key and identity (IDs here: R-1189)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1165, R-1189)
- in text: CK, identity a model still sends (IDs here: R-1189, R-1197)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-1196, R-1201)
- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-1196)
- in text: CO, the cost of the safe sequence move (IDs here: R-1196, R-1204)
- in text: Step 02, DI1 and DI2 (IDs here: R-1119)
- in text: Step 02 third review, DJ3 (IDs here: R-1119)
- in text: Step 02 fifth review, DL1 to DL7 (names the step)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: T-0321)
- in text: An overlapping read never counts; multi-server pools only rise (names the step)
- in text: A `servers` pool setting (names the step)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (names the step)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (names the step)
- in text: Twenty-second review fixed (EZ1 to EZ6) (names the step)
- in text: The EZ fix round's five open questions (2026-11-25) (names the step)
- in text: The five answers' three open questions (2026-11-25) (names the step)
- in text: The three answers' two open questions (2026-11-26) (names the step)
- in text: The two answers' open question (2026-11-26) (names the step)
- in text: The twenty-third review's fix (2026-11-26) (names the step)
- in text: The twenty-fourth review's fix (2026-11-26) (names the step)
- in text: The twenty-fifth review's fix (2026-11-26) (names the step)
- in text: The twenty-sixth review's fix (2026-11-26) (names the step)
- in text: The twenty-seventh review's fix (2026-11-26) (names the step)
- in text: The twenty-eighth review's fix (2026-11-27) (names the step)
- in text: The twenty-ninth review's fix (2026-11-27) (names the step)
- in text: The thirtieth review's fix (2026-11-27) (names the step)
- in text: The thirty-second review's fix (2026-12-02) (names the step)
- in text: The read at open's leftovers, written in (2026-12-02) (names the step)
- in text: xid wraparound, written in (2026-12-02) (names the step)
- in text: The thirty-third review's fix (2026-12-03) (names the step)
- in text: The thirty-fourth review's fix (2026-12-03) (names the step)
- in text: The thirty-fifth review's fix (2026-12-03) (names the step)
- in text: The thirty-sixth review's fix (2026-12-03) (names the step)
- in text: The thirty-seventh review's fix (2026-12-03) (names the step)
- in text: The thirty-eighth review's fix (2026-12-03) (names the step)
- in text: The context budget (2026-12-04) (names the step)
- in text: Cutover defaults and pushing through (IDs here: R-1075)

## Step 51: Managed enums: add and reorder

4 Decisions; 0 read, 4 in text.

- in text: Third review corrections (IDs here: T-0164)
- in text: Fourth review corrections (names the step)
- in text: Online widening of a referenced key, designed (IDs here: R-1025)
- in text: Unknown `morm.toml` keys are refused (names the step)

## Step 52: Managed enums: online swap

19 Decisions; 0 read, 19 in text.

- in text: Third review corrections (IDs here: R-1047, R-1049, R-1051, R-1052, T-0175, T-0177)
- in text: Online column swap carries views (IDs here: R-1049)
- in text: Cutover and view rewrites (IDs here: R-1047, R-1049, R-1050, R-1051, R-1052, T-0175)
- in text: Online widening of a referenced key, designed (IDs here: R-1048, R-1049, R-1052, T-0179, T-0197)
- in text: Step 60's scope and edge cases (BE to BH) (names the step)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1047, R-1049, R-1052, T-0177, T-0246)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-1052, R-1154, T-0177)
- in text: BZ and CA, and the pooler install (IDs here: R-1161)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1162, T-0251)
- in text: Stale-statement design, SA to SH (IDs here: R-1049, R-1050, T-0175)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1050, T-0175)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1050, T-0175)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-1050, T-0175)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-1050, T-0175, T-0315)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-1050, T-0315)
- in text: Unknown `morm.toml` keys are refused (names the step)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1049, R-1050, T-0175, T-0176, T-0315)
- in text: Cutover defaults and pushing through (IDs here: R-1049, T-0197)
- in text: Same-meaning checks and `USING` views (IDs here: T-0178)

## Step 53: Managed enums: dependents

1 Decisions; 0 read, 1 in text.

- in text: Fourth review corrections (names the step)

## Step 54: Managed enums: domains and composite types

0 Decisions; 0 read, 0 in text.


## Step 55: Proofs of the managed enum design

18 Decisions; 0 read, 18 in text.

- in text: Five large steps split (names the step)
- in text: Fourth review corrections (names the step)
- in text: How `plpgsql_check` runs (names the step)
- in text: Step 55, EA and the stale-statement design (names the step)
- in text: Step 55 second review, EF1 to EF9 (names the step)
- in text: Step 55 third review, EG1 to EG8 (names the step)
- in text: Step 55 fourth review, EH1 to EH8 (names the step)
- in text: Step 55 fifth review, EI1 to EI9 (names the step)
- in text: Step 55 sixth review, EJ1 to EJ9 (names the step)
- in text: Step 55 seventh review, EK1 to EK8 (names the step)
- in text: Step 55 eighth review, EL1 to EL7 (names the step)
- in text: Step 55 ninth review, EM1 to EM6 (names the step)
- in text: Step 55 tenth review, EN1 to EN5 (names the step)
- in text: Step 55 eleventh review, EO1 to EO10 (names the step)
- in text: Step 55 twelfth review, and one consolidated stale-session design (names the step)
- in text: The review process (2026-12-04) (names the step)
- in text: Step 55 approved and merged (2026-12-04) (names the step)
- in text: The context budget (2026-12-04) (names the step)

## Step 56: Enums, domains and composite types in Rust

9 Decisions; 0 read, 9 in text.

- in text: Third review corrections (IDs here: R-0961, R-0979, R-0980, R-1055, R-1056, T-0150, T-0180, T-0182)
- in text: Fourth review corrections (IDs here: R-1055)
- in text: Composite dependents split (names the step)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0961, R-0978, R-1233, T-0148)
- in text: Step 02 third review, DJ3 (IDs here: R-1233)
- in text: Stale-statement design, SA to SH (IDs here: R-0977, R-0978, R-1241, T-0148, T-0150, T-0301)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1241, T-0301)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1241)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0977)

## Step 57: Managed objects: enums, domains, composite types and sequences

4 Decisions; 0 read, 4 in text.

- in text: Fourth review corrections (IDs here: R-0991, R-1059, T-0185)
- in text: Composite dependents split (IDs here: R-1059, T-0185)
- in text: Fifth review corrections (IDs here: R-1059, T-0185)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: R-0966, T-0145)

## Step 58: Managed enums: removing values and inverses

5 Decisions; 0 read, 5 in text.

- in text: Third review corrections (IDs here: R-1015, T-0160)
- in text: Fourth review corrections (IDs here: R-1027)
- in text: Exit codes (IDs here: R-1015)
- in text: Stale-statement design, SA to SH (IDs here: R-1023)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1023)

## Step 59: Managed enums: stale functions and standbys

32 Decisions; 0 read, 32 in text.

- in text: Fourth review corrections (names the step)
- in text: Fifth review corrections (IDs here: R-1038, R-1039)
- in text: Stale plpgsql, one general rule (IDs here: R-1038, R-1039, R-1040)
- in text: Stale connections recover in morm apps (IDs here: R-1040)
- in text: The source search covers every schema (IDs here: R-1038)
- in text: Cutover and view rewrites (IDs here: R-1040)
- in text: How `plpgsql_check` runs (IDs here: R-1038, R-1076)
- in text: Exit codes (IDs here: R-1040, R-1076, R-1078, R-1080)
- in text: Functions that reach a column indirectly (IDs here: R-1038, R-1040, R-1092)
- in text: Stale function search, wider (IDs here: R-1040, R-1081)
- in text: Walk details (IDs here: R-1102)
- in text: `Decimal` and widening (IDs here: R-1092)
- in text: Narrowing and type families (IDs here: R-1102)
- in text: Stale-statement design, SA to SH (IDs here: R-1039, R-1040, R-1080, R-1093)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1040, R-1080, R-1083, R-1093)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1040, R-1080, R-1083, R-1093)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-1040, R-1080, R-1093)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-1040, R-1093)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-1040, R-1256)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-1256)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-1040, R-1256)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1040)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1040, R-1256)
- in text: Unknown `morm.toml` keys are refused (names the step)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1040)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-1040)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-1040)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-1040)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-1040)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-1040)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-1040)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-1040)

## Step 60: Online widening of a referenced key

8 Decisions; 0 read, 8 in text.

- in text: Online widening of a referenced key, designed (IDs here: R-1121, R-1126, T-0230)
- in text: Step 60's scope and edge cases (BE to BH) (names the step)
- in text: Step 60's families designed (BI to BR) (IDs here: R-1121, R-1122, R-1124, R-1127, R-1150, T-0242)
- in text: BS to BU, the same rules in steps 39 and 52 (IDs here: R-1126)
- in text: BV to BY, inherited columns, foreign-key indexes, merges and partitioned safe forms (IDs here: R-1125, R-1126, R-1149, T-0232, T-0241, T-0252)
- in text: BZ and CA, and the pooler install (IDs here: R-1126)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1127, R-1150, T-0233, T-0239)
- in text: Unknown `morm.toml` keys are refused (names the step)

## Step 61: The stale-session machine

61 Decisions; 0 read, 61 in text.

- in text: Third review corrections (IDs here: R-0764, R-0981, R-0983)
- in text: Stale connections recover in morm apps (IDs here: R-0981)
- in text: Cutover and view rewrites (IDs here: R-0981, R-0983)
- in text: Step 02, DG1 to DG4 (IDs here: R-1104)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0718, R-1104, T-0222)
- in text: Stale-statement design, SA to SH (IDs here: R-0718, R-0981)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-0981, R-0982, R-1246)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-0981, R-1245)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-0981)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-0981)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-0981)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-0981, R-1246)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-0982, R-1245, R-1246)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-0718, R-0981, R-0982, R-1245, R-1246)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-0981, R-1246)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-0718, R-0982, R-1245, R-1246)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0718, R-0981, R-1245, R-1246, R-1270)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-0718, R-0982, R-1245)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-0981, R-0982, R-1245, R-1270)
- in text: `0A000` requests a repair once (IDs here: R-0718, R-1245, R-1270)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-0718, R-1245, R-1270)
- in text: Sixteenth review fixed (ET1) (IDs here: R-0982, R-1270)
- in text: Overlapping reads of `<n>` are ordered by ticket (IDs here: R-0981, R-0982, R-1246, R-1270)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: R-0981, R-0982, R-1246, R-1270)
- in text: A `servers` pool setting (IDs here: R-1270, R-1289)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: R-0981, R-0982, R-1246, R-1270, R-1289)
- in text: Three stale-copy cases closed (IDs here: R-0718, R-0982, R-1246, R-1270)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-0718, R-0981, R-1270)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: R-0718, R-0982, R-1246, R-1270)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-0718, R-0981, R-0982, R-1245, R-1246, R-1270)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: R-0981, R-1270)
- in text: Twentieth review fixed (EX1 to EX6) (IDs here: R-0981, R-1270)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (names the step)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: R-0981, R-1270)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-0718, R-0981, R-1245, R-1246, R-1270)
- in text: The five answers' three open questions (2026-11-25) (IDs here: R-0981, R-1245, R-1270)
- in text: The three answers' two open questions (2026-11-26) (IDs here: R-0981, R-1245, R-1270)
- in text: The two answers' open question (2026-11-26) (IDs here: R-0981, R-1245, R-1270)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: R-0718, R-1245)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: R-0718, R-1245)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: R-0718)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1246)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-0981)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-0981, R-1245)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-0981, R-0982, R-1246, R-1270)
- in text: The thirty-first review's fix (2026-12-02) (IDs here: R-0981)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-0981, R-1270)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-0981, R-1270)
- in text: The read at open's leftovers (2026-12-02) (IDs here: R-0981)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-0981, R-0982, R-1270)
- in text: The `<n>`-returns case (2026-12-02) (IDs here: R-0981)
- in text: xid wraparound (2026-12-02) (IDs here: R-0981)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-0981, R-0982, R-1270)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-0981, R-1270)
- in text: The thirty-fourth review's fix (2026-12-03) (IDs here: R-0981, R-1270)
- in text: The thirty-sixth review's fix (2026-12-03) (IDs here: R-0981, R-1270)
- in text: The thirty-seventh review's fix (2026-12-03) (IDs here: R-0981, R-1270)
- in text: The thirty-eighth review's fix (2026-12-03) (IDs here: R-0981)
- in text: The context budget (2026-12-04) (names the step)
- in text: Cutover defaults and pushing through (IDs here: R-0981, R-0983)
- in text: Same-meaning checks and `USING` views (IDs here: R-0981, R-0983)

## Step 62: Stale-session settings and tests

52 Decisions; 0 read, 52 in text.

- in text: Third review corrections (IDs here: T-0152)
- in text: Cutover and view rewrites (IDs here: T-0152)
- in text: Parameter typing designed (DH2, A to K) (IDs here: T-0151)
- in text: Stale-statement design, SA to SH (IDs here: T-0151, T-0152, T-0153)
- in text: Step 55 second review, EF1 to EF9 (IDs here: T-0152, T-0153)
- in text: Step 55 third review, EG1 to EG8 (IDs here: T-0314)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: T-0314)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: T-0311)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: T-0311)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: T-0311)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: T-0311)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: T-0306)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: T-0306, T-0314, T-0317)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1262, T-0306, T-0317)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1262, T-0152, T-0306, T-0311, T-0314, T-0317, T-0318)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-1262, T-0318)
- in text: `init` writes a found socket loudly (ER2) (IDs here: T-0318)
- in text: `0A000` requests a repair once (IDs here: T-0318)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: T-0318)
- in text: Sixteenth review fixed (ET1) (IDs here: T-0318)
- in text: Overlapping reads of `<n>` are ordered by ticket (IDs here: T-0318)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: T-0318)
- in text: A `servers` pool setting (IDs here: R-1262, T-0318, T-0329)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: T-0318)
- in text: Three stale-copy cases closed (IDs here: T-0318)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: T-0311, T-0318)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: T-0318)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: T-0318)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: T-0318)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: T-0311)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: T-0153, T-0311)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: T-0151, T-0306, T-0311, T-0314, T-0318)
- in text: The five answers' three open questions (2026-11-25) (IDs here: T-0151, T-0153, T-0318)
- in text: The three answers' two open questions (2026-11-26) (IDs here: T-0151, T-0153, T-0318)
- in text: The two answers' open question (2026-11-26) (IDs here: T-0151, T-0153, T-0318)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: T-0151, T-0153, T-0318)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: T-0151, T-0153)
- in text: The twenty-fifth review's fix (2026-11-26) (names the step)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1262, T-0311)
- in text: The twenty-eighth review's fix (2026-11-27) (names the step)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: T-0152, T-0311)
- in text: The thirtieth review's fix (2026-11-27) (names the step)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: T-0311)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: T-0311)
- in text: xid wraparound, written in (2026-12-02) (IDs here: T-0311)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: T-0311)
- in text: The thirty-fourth review's fix (2026-12-03) (names the step)
- in text: The thirty-seventh review's fix (2026-12-03) (names the step)
- in text: The thirty-eighth review's fix (2026-12-03) (names the step)
- in text: The thirty-ninth review's fix (2026-12-03) (IDs here: T-0311)
- in text: The context budget (2026-12-04) (names the step)
- in text: Cutover defaults and pushing through (IDs here: T-0152)

## Step 63: Stale state inside a transaction

52 Decisions; 0 read, 52 in text.

- in text: Step 02 review, DF1 to DF10 (names the step)
- in text: Parameter typing designed (DH2, A to K) (IDs here: R-0984)
- in text: Stale-statement design, SA to SH (IDs here: R-0984)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-0984)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-0984, T-0312)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-0984, T-0312)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-0984, T-0312)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-0984, T-0312)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-0984, T-0312)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-0984, T-0312)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-0984, T-0312)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-0984, T-0312)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-0984, T-0312)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-0984, T-0312)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-0984, T-0312)
- in text: `init` writes a found socket loudly (ER2) (IDs here: T-0312)
- in text: `0A000` requests a repair once (IDs here: R-1271, T-0312)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1271, T-0312)
- in text: Overlapping reads of `<n>` are ordered by ticket (IDs here: R-1271)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: R-1271)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: R-1271)
- in text: Three stale-copy cases closed (IDs here: R-1271)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-0984, R-1271, T-0312)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: R-1271)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-0984, R-1271, T-0312)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: R-0984, R-1271, T-0312)
- in text: Twentieth review fixed (EX1 to EX6) (IDs here: R-1271)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: R-1271)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: R-1271)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1271, T-0312)
- in text: The five answers' three open questions (2026-11-25) (IDs here: R-1271, T-0312)
- in text: The three answers' two open questions (2026-11-26) (IDs here: R-1271, T-0312)
- in text: The two answers' open question (2026-11-26) (IDs here: R-1271, T-0312)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: R-1271, T-0312)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: R-0984, R-1271, T-0312)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: R-0984, R-1271, T-0312)
- in text: The twenty-sixth review's fix (2026-11-26) (IDs here: R-1271)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-0984, R-1271)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-0984, R-1271)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-0984, T-0312)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-1271)
- in text: The thirty-first review's fix (2026-12-02) (IDs here: R-0984, R-1271)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-0984, R-1271)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-0984, R-1271)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-0984, R-1271)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-0984, R-1271)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-1271)
- in text: The thirty-fourth review's fix (2026-12-03) (IDs here: R-1271)
- in text: The thirty-sixth review's fix (2026-12-03) (IDs here: R-1271)
- in text: The thirty-seventh review's fix (2026-12-03) (IDs here: R-1271)
- in text: The thirty-eighth review's fix (2026-12-03) (IDs here: R-1271)
- in text: The context budget (2026-12-04) (names the step)

## Step 64: The stale-session simulation

40 Decisions; 0 read, 40 in text.

- in text: Step 02 review, DF1 to DF10 (names the step)
- in text: Stale-session state machine, MA to ME, and a commented settings template (names the step)
- in text: `init` writes a found socket loudly (ER2) (IDs here: T-0319)
- in text: `0A000` requests a repair once (IDs here: T-0319)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: T-0319)
- in text: Sixteenth review fixed (ET1) (IDs here: T-0319)
- in text: Overlapping reads of `<n>` are ordered by ticket (IDs here: T-0319)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: T-0319)
- in text: A `servers` pool setting (IDs here: T-0319)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: T-0319)
- in text: Three stale-copy cases closed (IDs here: T-0319)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: T-0319)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (IDs here: T-0319)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: T-0319)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: T-0319)
- in text: Twentieth review fixed (EX1 to EX6) (IDs here: T-0319)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: T-0319)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: T-0319)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: T-0319)
- in text: The five answers' three open questions (2026-11-25) (IDs here: T-0319)
- in text: The three answers' two open questions (2026-11-26) (IDs here: T-0319)
- in text: The two answers' open question (2026-11-26) (IDs here: T-0319)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: T-0319)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: T-0319)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: T-0319)
- in text: The twenty-sixth review's fix (2026-11-26) (IDs here: T-0319)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: T-0319)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: T-0319)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: T-0319)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: T-0319)
- in text: The thirty-first review's fix (2026-12-02) (IDs here: T-0319)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: T-0319)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: T-0319)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: T-0319)
- in text: xid wraparound, written in (2026-12-02) (IDs here: T-0319)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: T-0319)
- in text: The thirty-fourth review's fix (2026-12-03) (IDs here: T-0319)
- in text: The thirty-seventh review's fix (2026-12-03) (IDs here: T-0319)
- in text: The thirty-eighth review's fix (2026-12-03) (IDs here: T-0319)
- in text: The context budget (2026-12-04) (names the step)

## Step 65: Rolling deploys: tests

22 Decisions; 0 read, 22 in text.

- in text: `Decimal` and widening (IDs here: T-0220)
- in text: Narrowing and type families (IDs here: T-0220)
- in text: Silent narrowing, closed (IDs here: T-0224)
- in text: Rollback loss and the startup check (IDs here: T-0229)
- in text: Online widening of a referenced key, designed (IDs here: T-0221)
- in text: Final check, CJ1 to CJ8 (IDs here: T-0225)
- in text: CK, identity a model still sends (IDs here: T-0271, T-0272)
- in text: CL and CM, `BY DEFAULT` identity and `serial` to identity (IDs here: T-0271)
- in text: Parameter typing designed (DH2, A to K) (names the step)
- in text: Step 02, DI1 and DI2 (IDs here: T-0297)
- in text: Step 02 third review, DJ2 (IDs here: T-0297)
- in text: Step 02 third review, DJ3 (IDs here: T-0297)
- in text: Step 02 fourth review, DK5 (IDs here: T-0297)
- in text: Step 55 second review, EF1 to EF9 (IDs here: T-0313)
- in text: `init` writes a found socket loudly (ER2) (names the step)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (names the step)
- in text: No `<n>` read inside a transaction; a failed start read fails the pool (EV2, EV4) (names the step)
- in text: The EZ fix round's five open questions (2026-11-25) (names the step)
- in text: The thirty-second review's fix (2026-12-02) (names the step)
- in text: The read at open's leftovers, written in (2026-12-02) (names the step)
- in text: xid wraparound, written in (2026-12-02) (names the step)
- in text: The thirty-third review's fix (2026-12-03) (names the step)

## Step 66: Stale functions and standbys: tests

31 Decisions; 0 read, 31 in text.

- in text: Third review corrections (IDs here: T-0172)
- in text: Fourth review corrections (names the step)
- in text: Fifth review corrections (IDs here: T-0168)
- in text: Stale plpgsql, one general rule (IDs here: T-0168)
- in text: Cutover and view rewrites (IDs here: T-0193)
- in text: How `plpgsql_check` runs (IDs here: T-0192, T-0198, T-0205)
- in text: Exit codes (IDs here: T-0168, T-0184, T-0198, T-0202)
- in text: Functions that reach a column indirectly (IDs here: T-0206, T-0207)
- in text: Stale function search, wider (IDs here: T-0184, T-0208)
- in text: One general walk (IDs here: T-0216)
- in text: What the walk lists, and its limit (IDs here: T-0206)
- in text: Walk details (IDs here: T-0218, T-0219)
- in text: Narrowing and type families (IDs here: T-0218)
- in text: Stale-statement design, SA to SH (IDs here: T-0168, T-0171, T-0172, T-0310)
- in text: Step 55 second review, EF1 to EF9 (IDs here: T-0310)
- in text: Step 55 third review, EG1 to EG8 (IDs here: T-0310)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: T-0310)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: T-0316)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: T-0316)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: T-0316)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: T-0316)
- in text: Unknown `morm.toml` keys are refused (names the step)
- in text: `init` writes a found socket loudly (ER2) (IDs here: T-0316)
- in text: The twenty-seventh review's fix (2026-11-26) (names the step)
- in text: The twenty-eighth review's fix (2026-11-27) (names the step)
- in text: The twenty-ninth review's fix (2026-11-27) (names the step)
- in text: The thirtieth review's fix (2026-11-27) (names the step)
- in text: The thirty-second review's fix (2026-12-02) (names the step)
- in text: The read at open's leftovers, written in (2026-12-02) (names the step)
- in text: xid wraparound, written in (2026-12-02) (names the step)
- in text: Same-meaning checks and `USING` views (IDs here: T-0184)

## Step 67: README: the guide, its tables and the settings notices

58 Decisions; 0 read, 58 in text.

- in text: Third review corrections (IDs here: R-1058)
- in text: How `plpgsql_check` runs (IDs here: R-1068, R-1091)
- in text: Functions that reach a column indirectly (IDs here: R-1068, R-1094)
- in text: One general walk (IDs here: R-1100)
- in text: What the walk lists, and its limit (IDs here: R-1094)
- in text: Silent narrowing, closed (IDs here: R-0893, R-1109)
- in text: Rollback loss and the startup check (IDs here: R-0881, R-1120)
- in text: Final check, CJ1 to CJ8 (IDs here: R-1193)
- in text: CN, chosen keys through `insert_stream` and `upsert` (IDs here: R-0832)
- in text: Step 02 review, DF1 to DF10 (IDs here: R-0865)
- in text: Step 02, DI1 and DI2 (IDs here: R-1210)
- in text: Step 02 third review, DJ2 (IDs here: R-1210)
- in text: Step 02 third review, DJ3 (IDs here: R-1210)
- in text: Step 02 fourth review, DK5 (IDs here: R-1210, R-1239)
- in text: Step 02 fifth review, DL1 to DL7 (names the step)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-1258)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-1258)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-1253, R-1258)
- in text: Step 55 ninth review, EM1 to EM6 (IDs here: R-1253, R-1258)
- in text: Step 55 tenth review, EN1 to EN5 (IDs here: R-1253, R-1258, R-1268)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1253, R-1258)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1253, R-1258, R-1266, R-1267, R-1268, R-1274)
- in text: Unknown `morm.toml` keys are refused (IDs here: R-1276)
- in text: Per-transaction `search_path` (EQ2) (IDs here: R-1253, R-1263, R-1268, R-1276, R-1279)
- in text: `init` writes a found socket loudly (ER2) (IDs here: R-1258, R-1278, R-1284)
- in text: `0A000` requests a repair once (IDs here: R-1278)
- in text: `morm-migrate` always carries TLS; `morm-mgr` turns on `tls` (IDs here: R-1278)
- in text: `morm-mgr` is a member of the app's workspace (IDs here: R-1278)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1283, R-1284)
- in text: An overlapping read never counts; multi-server pools only rise (names the step)
- in text: A `servers` pool setting (IDs here: R-1291)
- in text: Three stale-copy cases closed (IDs here: R-1253, R-1258, R-1268)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-1253, R-1265, R-1268)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-1253)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: R-1253, R-1294)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: R-1253, R-1294)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1253, R-1258, R-1268, R-1294)
- in text: The five answers' three open questions (2026-11-25) (IDs here: R-1253, R-1294)
- in text: The three answers' two open questions (2026-11-26) (IDs here: R-1253, R-1294)
- in text: The two answers' open question (2026-11-26) (IDs here: R-1253, R-1294)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: R-1253, R-1268)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: R-1253, R-1268)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: R-1253, R-1268)
- in text: The twenty-sixth review's fix (2026-11-26) (IDs here: R-1253, R-1268)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1258, R-1268, R-1294)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-1268, R-1294)
- in text: The twenty-ninth review's fix (2026-11-27) (names the step)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-1253, R-1268, R-1294)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-1268, R-1294)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-1268, R-1294)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-1268, R-1294)
- in text: The thirty-third review's fix (2026-12-03) (names the step)
- in text: The thirty-fourth review's fix (2026-12-03) (names the step)
- in text: The thirty-fifth review's fix (2026-12-03) (IDs here: R-1294)
- in text: The thirty-sixth review's fix (2026-12-03) (IDs here: R-1268, R-1294)
- in text: The thirty-seventh review's fix (2026-12-03) (names the step)
- in text: The thirty-eighth review's fix (2026-12-03) (names the step)
- in text: The context budget (2026-12-04) (names the step)

## Step 68: README: notices on sessions, SQL, transactions and enums

54 Decisions; 0 read, 54 in text.

- in text: Third review corrections (IDs here: R-1008)
- in text: Cutover and view rewrites (IDs here: R-1069)
- in text: One general walk (IDs here: R-1069)
- in text: Step 02, DG1 to DG4 (IDs here: R-1211)
- in text: Step 02 third review, DJ3 (IDs here: R-1236)
- in text: Step 02 fourth review, DK5 (IDs here: R-1236)
- in text: Step 02 fifth review, DL1 to DL7 (IDs here: R-1236, R-1240)
- in text: Step 02 sixth review, DM1 to DM5 (IDs here: R-1240)
- in text: Stale-statement design, SA to SH (IDs here: R-1084, R-1254)
- in text: Step 55 second review, EF1 to EF9 (IDs here: R-1249, R-1250, R-1255)
- in text: Step 55 third review, EG1 to EG8 (IDs here: R-1084, R-1249, R-1250, R-1254)
- in text: Step 55 fourth review, EH1 to EH8 (IDs here: R-1084, R-1249, R-1250)
- in text: Step 55 fifth review, EI1 to EI9 (IDs here: R-1249, R-1250)
- in text: Step 55 sixth review, EJ1 to EJ9 (IDs here: R-1249, R-1250)
- in text: Step 55 seventh review, EK1 to EK8 (IDs here: R-1249)
- in text: Step 55 eighth review, EL1 to EL7 (IDs here: R-1250)
- in text: Step 55 eleventh review, EO1 to EO10 (IDs here: R-1249, R-1250)
- in text: Stale-session state machine, MA to ME, and a commented settings template (IDs here: R-1249, R-1250)
- in text: `0A000` requests a repair once (IDs here: R-1272)
- in text: Fifteenth review fixed (ES1 to ES5) (IDs here: R-1272)
- in text: An overlapping read never counts; multi-server pools only rise (IDs here: R-1288)
- in text: A `servers` pool setting (IDs here: R-1288)
- in text: The stale-session machine runs its steps under a short pool lock (EU1), in one consolidated rewrite (IDs here: R-1288)
- in text: Retries run unnamed; one attempt per stale thing; open in slot after `53300` (IDs here: R-1249, R-1272)
- in text: `SchemaChanged` fails the whole transaction; held connections never read `<n>` (EW1, EW2) (IDs here: R-1292, R-1293)
- in text: A stale-session error inside a savepoint stays catchable (B4) (IDs here: R-1292)
- in text: Twentieth review fixed (EX1 to EX6) (IDs here: R-1293)
- in text: A hand-made enum swap without relabel is stated, not cured (EY2) (IDs here: R-1293)
- in text: Twenty-second review fixed (EZ1 to EZ6) (IDs here: R-1293)
- in text: The EZ fix round's five open questions (2026-11-25) (IDs here: R-1249, R-1293)
- in text: The five answers' three open questions (2026-11-25) (IDs here: R-1249)
- in text: The three answers' two open questions (2026-11-26) (names the step)
- in text: The two answers' open question (2026-11-26) (names the step)
- in text: The twenty-third review's fix (2026-11-26) (IDs here: R-1292)
- in text: The twenty-fourth review's fix (2026-11-26) (IDs here: R-1272, R-1292)
- in text: The twenty-fifth review's fix (2026-11-26) (IDs here: R-1272)
- in text: The twenty-sixth review's fix (2026-11-26) (IDs here: R-1249, R-1272, R-1288)
- in text: The twenty-seventh review's fix (2026-11-26) (IDs here: R-1249, R-1250, R-1272, R-1288)
- in text: The twenty-eighth review's fix (2026-11-27) (IDs here: R-1249, R-1250, R-1288, R-1292)
- in text: The twenty-ninth review's fix (2026-11-27) (IDs here: R-1249, R-1250)
- in text: The thirtieth review's fix (2026-11-27) (IDs here: R-1249, R-1250, R-1272, R-1288)
- in text: The thirty-second review's FJ2 (2026-12-02) (IDs here: R-1292)
- in text: The thirty-second review's fix (2026-12-02) (IDs here: R-1249, R-1250, R-1288, R-1292)
- in text: The read at open's leftovers (2026-12-02) (IDs here: R-1292)
- in text: The read at open's leftovers, written in (2026-12-02) (IDs here: R-1249, R-1250, R-1288, R-1292)
- in text: xid wraparound, written in (2026-12-02) (IDs here: R-1249, R-1250, R-1288)
- in text: The thirty-third review's FK1 (2026-12-02) (IDs here: R-1288)
- in text: The thirty-third review's fix (2026-12-03) (IDs here: R-1288)
- in text: The thirty-fourth review's fix (2026-12-03) (IDs here: R-1288)
- in text: The thirty-fifth review's fix (2026-12-03) (IDs here: R-1288, R-1292)
- in text: The thirty-sixth review's fix (2026-12-03) (IDs here: R-1249, R-1250, R-1288, R-1292)
- in text: The thirty-seventh review's fix (2026-12-03) (IDs here: R-1288)
- in text: The thirty-eighth review's fix (2026-12-03) (IDs here: R-1288)
- in text: The context budget (2026-12-04) (names the step)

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
