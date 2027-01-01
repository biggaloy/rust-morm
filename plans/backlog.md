# Review backlog (the next version's queue)

Owner decision, 2026-12-04 (INDEX Decisions "The review cap (2026-12-04)"). A step gets at most three full reviews. Every nit, and anything still open after a step's last review, is queued here instead of holding the step. After the whole build (after step 50), the queue runs as a next-version hardening pass: each entry gets fixed and checked, then removed from this file.

An entry that would make the library behave wrongly, lose data or mislead a user is never queued without the owner's say; the owner decides whether it's fixed in the step or queued with a loud README notice, and that's recorded in the entry.

Each entry: where it came from (review file and finding), what's wrong, the recommended fix, its grade (`nit` or `blocks`, and the owner's decision if `blocks`), and the step or file it touches.

## Queue

### From PR #5's review 2 (`reviews/context-budget-review-2.md`, 2026-12-04), all nits (CC3 done at PR #5's merge: `decisions_by_step.md` regenerated on `main`)

- **CC1** (`tools/check_step_refs.py`): finds only mentions written with a step number; steps 10, 29, 33, 42 and 59 name step 50's `sslmode` notices by topic. Fix: also match the notices' topics, or list them by hand. Nothing lost against `main`.
- **CC2** (PR #5's body): line numbers one or two out for steps 14 and 20; `rules.md` given as 2,196 tokens, now 2,200. Records only.
- **CC4** (every step's reading line; the step-agent brief): "the sections under Reads" and "whole or one part" should say "the files and sections under Reads" and "whole or by part".
- **CC5** (step 50's `####` headings): say they're grouping headings for reads, not README headings.
- **CC6** (CI, the fix-round brief): the new tools (`check_proofs_split.py`, `check_moves.py`, `decisions_by_step.py`, `check_step_refs.py`, `budget.py`) aren't run in CI, and the fix-round brief names only `check_coverage.py`.

### From step 03's review 1 (`reviews/step-03-review-1.md`, 2026-12-09), nits

- **S3-7** (`tools/manifest.json`, `coverage.md`): R-0116's text still shows the old `db.pool("replica").select::<Order>()` shape. Fix: copy the step file's current text.
- **S3-8** (PR #7's body, `tests/tests/contracts.rs`, `tests/tests/no_alloc.rs`, README): stale records (the stub list, "Parallel groups", "Db has no constructor until step 11"); some public calls lack a "use this when" line, chiefly the `morm::convert` constructors and the `Decoders` accessors. Fix: update the records; add the lines.

### From step 03's focused check (`reviews/step-03-check-1.md`, 2026-12-09), nit

- **S3-12** (PR #7's body, "Fix round 8"): says all three new pass cases cover `update`, `delete`, `delete_ids` and `.set`; `registering_lifetimes_types_and_consts_together` only calls `Changes::set`. Fix: correct the sentence, or add the write-by-key calls to that case.

### From step 04's review 1 (`reviews/step-04-review-1.md`, 2026-12-10), nit

- **S4-10** (PR #8's body): says 10 model tests (there are 11); question 2's premise is wrong (R-0326 already names checks). Fix: correct the body.

### From step 10's review 1 (`reviews/step-10-review-1.md`, 2026-12-10), nits

- **S10-13** (PR #9's body): update for the test additions and choice 9's `prefer` wording.
- **S10-14** (`morm-admin`'s `main.rs`): the "Step 31 adds the commands" comment.

### From step 04's review 2 (`reviews/step-04-review-2.md`, 2026-12-10), nit

- **S4-15** (PR #8's body, fix round 1 section): the S4-5 bullet and choice 19 still say `WriteOnly` counts as its inner type; fix round 2 made both void. Fix: mark them corrected in place.

### From step 10's review 2 (`reviews/step-10-review-2.md`, 2026-12-10), nit

- **S10-17** (PR #9's body): record refusing an empty `search_path`, and accepting one of spaces only (choice 27), as choices; the S10-1 line overstates what `options()` escapes.

### From step 04's review 3 (`reviews/step-04-review-3.md`, 2026-12-10), nit

- **S4-20** (PR #8's body): the "Requirements covered" and "Owner decisions" summaries are stale for fix rounds 2 and 3.

### From step 10's review 3 (`reviews/step-10-review-3.md`, 2026-12-10), nits

- **S10-22** (R-0109): with `target_session_attrs` set, the driver runs `SHOW transaction_read_only` before morm sets a non-ASCII `search_path`; say so (nothing depends on it).
- **S10-23** (PR #9's body): "What's built" is stale; "one function decides" is two complementary functions.

### From step 10's focused check (`reviews/step-10-check-1.md`, 2026-12-10), nits

- **S10-25** (PR #9's body): choice 27 still says the parser cuts names at 63 bytes; the S10-19 bullet overstates the guarantee.
- **S10-26** (the loader's `search_path` message): says any ASCII control character "would end the value early"; true only for the whitespace controls and NUL.

### From step 04's focused check (`reviews/step-04-check-1.md`, 2026-12-10), nit

- **S4-24** (PR #8's body): choice 39's "a number on another type is read as before" is safe only because no public type reaches it (a domain over `numeric(12,2)` rounds); choice 43 reads as if users may implement the hidden `DefaultLiteral`. Fix: say why it's safe and that the trait isn't for user impls.

### From step 04's focused check 2 (`reviews/step-04-check-2.md`, 2026-12-10), nit

- **S4-26** (the macro's comment and error for a quoted default on another `sql`): still says a quoted default is read "or with no `sql`"; since question 7 that holds only for morm's text types mapping to one of the five text types.

### From step 04's focused check 3 (`reviews/step-04-check-3.md`, 2026-12-16), graded blocks but harmless (after review 3, so queued)

- **S4-27** (`cast_rounds`, R-0775, choice 52): recognises only `float4`, `real`, `float8` and `double precision` as a `CAST`; a user type spelling it `float`, `float(24)`, `FLOAT4` or `pg_catalog.float4` skips the float check. Harmless: it only affects fields that don't hold the literal, where the database fills the value. Fix: read every spelling with a `const fn` using R-1212's `float(p)` rule, or keep exact matching and say so in choice 52, the doc comment and step 13's user-type docs.

### From step 10's focused check 2 (`reviews/step-10-check-2.md`, 2026-12-16), nits

- **S10-29** (step 14's Reads): step 14 no longer reads step 10's `MORM_POOL_*` variable table, which its text and tests use; nothing built changes.
- **S10-30** (T-0297): says the error names "the two encodings", looser than R-1234.
- **S10-31** (R-1237): "a few characters" can be written two ways; in `EUC_TW` every plane-1 character can.
- **S10-32** (R-1234): in a `SQL_ASCII` database whose role path isn't valid UTF-8, Postgres's error comes before morm's `SQL_ASCII` refusal (17.11), or the login fails (18.6). Loud either way.

### From step 10's focused check 3 (`reviews/step-10-check-3.md`, 2026-12-16), nit

- **S10-33** (`budget.py`): only a line starting `#` counts as a heading, so an indented `#` heading or a setext (underlined) heading added to `contracts.md` after a skipped section is skipped silently. Fix: have `budget.py` refuse those two heading forms in `contracts.md`.

### From step 05's review 1 (`reviews/step-05-review-1.md`, 2026-12-16), nits

- **S5-10** (PR #14's body): no "use this when" lines for `{Model}Ref::from_row_named` and `from_row_as`; its `decisions_by_step.py` count is stale.
- **S5-11** (`crates/morm`): `__private::pg_error` is dead code; a `usize` behind a type alias is refused with five generic errors that don't say why.

### From step 11's review 1 (`reviews/step-11-review-1.md`, 2026-12-17), nits

- **S11-6** (R-0652's text): its example line has no `warning:` prefix, while step 03's warning sink prints `morm: warning: …`; step 50's README should quote the line as printed.
- **S11-7** (PR #15's body): the `decisions_by_step` line is stale, and "Leftovers" doesn't mention S11-3.

### From step 05's review 2 (`reviews/step-05-review-2.md`, 2026-12-17), nit

- **S5-15** (PR #14's body): the S5-4 line says `String` on `citext`/`bpchar` and `char` on `varchar`/`char(1)` fail until step 13, but they read today; the top section still says "No IDs added or changed".

### From step 05's review 3 (`reviews/step-05-review-3.md`, 2026-12-17), nits

- **S5-18** (shape CHECK): on element types with no equality operator (`json[]`, `xml[]`, `point[]`), `array_position` refuses a NULL element with 42883 instead of 23514 naming the CHECK. Fix: `array_position("c"::text[], NULL)`.
- **S5-19** (step 06): a list column `v` and a column `v_shape` with `#[col(check)]` both get `__CHK_t_v_shape__` (the same holds for `_range__`); Postgres refuses the table (42710), and R-0329's remedy, an explicit `name`, doesn't fit. Fix in step 06's naming.

### From step 11's review 2 (`reviews/step-11-review-2.md`, 2026-12-17), nit

- **S11-10** (PR #15's body): says `pool.rs` has 16 integration tests (now 19), and that a closing connection keeps its budget slot, which doesn't hold once the pool closes (S11-8).

### From step 05's focused check 6 (`reviews/step-05-check-6.md`, 2026-12-17), nit

- **S5-22** (`fit`, R-0201): a `Vec<u8>` on `uuid[]` is refused with "Use `u128`" instead of the `int2[]`/`bytea` message. Fix: send `IntColumn::Uuid` to `BytesNotBytea` in `fit`'s `Kind::Bytes` arm, with a trybuild case.

### From step 11's fix 2 (2026-12-17), CI hardening

- **CI timeouts** (`.github/workflows/`): no job sets `timeout-minutes`, so a hung job (the `msrv` job hung 20 minutes in `setup-rust` on `180b4d8`'s first run) would run for 6 hours. Fix: a `timeout-minutes` on every job, sized from its usual run time.

### From step 09's review 1 (`reviews/step-09-review-1.md`, 2026-12-17), nits

- **S9-8** (rules): `NonZero*` types take no `min`/`max`, and `char` takes no `choices`; PR #16's body names `Box<str>` and `Cow<str>` fields, which no model can have before step 13.
- **S9-9** (PR #16's body): the end-to-end wording is slightly imprecise.

### From step 11's focused check 4 (`reviews/step-11-check-4.md`, 2026-12-17), nit

- **S11-12** (PR #15's body, choice 30): says a server message naming none of the login statement's functions can't be caused on a stock server; revoking `USAGE` on `pg_catalog` causes one. The code handles it. Fix: correct the record, and add a real-server test for that case.

### From step 06's review 1 (`reviews/step-06-review-1.md`, 2026-12-17), nit

- **S6-10** (PR #17's body, tests): stale `decisions_by_step.py` totals; the merge with PR #16 conflicts in four files, not only the shared helpers and `FEATURES`; `option_alias.rs` says its table comes from the metadata but it's written by hand.

### From step 12's review 1 (`reviews/step-12-review-1.md`, 2026-12-18), nits

- **S12-7** (`tests/tests/hold.rs`): the `db.close()` test doesn't check that idle and checked-out connections are closed.
- **S12-8** (PR #23's body): "about a minute" for keepalives is untrue until S12-3's fix; extra tags on context/info IDs.
- **Test leftovers** (`tests/tests/pooler.rs`, `pooler_old.rs`, `pooler_timezone.rs`, `standby.rs`): each writes a `morm.toml` into a per-process temp dir and never deletes it (`hold.rs` and `pool.rs` do).

### From step 12's review 2 (`reviews/step-12-review-2.md`, 2026-12-23), nit

- **S12-13** (step 11's test `a_pool_closed_while_a_dropped_statement_is_closing_keeps_its_share_until_it_ends`): an earlier race; a refused `connect()` has already opened its first connection, which closes in the background, so counting backends at once can still see it. Fix: poll the count until it reaches 2, with a deadline. Can go into step 12's next fix round.

### From step 06's review 2 (`reviews/step-06-review-2.md`, 2026-12-23), nit

- **S6-14** (step 06): the clash message for a feature's CHECK, and R-0329's text, don't mention `check_name`, now the simplest remedy; R-0317's "`a, b` and `a, b DESC` are allowed" needs a `name` under R-0329.

### From step 09's focused check 5 (`reviews/step-09-check-5.md`, 2026-12-23), nit

- **S9-19** (PR #16's body, choice 28): says `-5::integer` stores -5 for every type; Postgres reads it as `-(5::T)`, so `-32768::smallint` fails every insert with "smallint out of range" (loud, no wrong value). Fix: correct the note.

### From step 12's review 3 (`reviews/step-12-review-3.md`, 2026-12-23), nit

- **S12-15** (README): says notices are logged "as tokio-postgres logs them", but the log target is now `morm::connect`, so `RUST_LOG=tokio_postgres=info` no longer shows them. Fix: name the target in the README.

### From step 06's review 3 (`reviews/step-06-review-3.md`, 2026-12-23), nit

- **S6-16** (default kind check): `'5'` on smallint, `'NaN'` on float8, `'t'` on boolean, and `5` or `true` on text are now refused on an `Option` field, as they already were without `Option`; choice 25 in PR #17's body names only `'5'`, and the error gives no way to write `'NaN'` (though `'NaN'::float8` compiles). Fix: name all five in the record and point the message at the cast form.

### From step 12's focused check 4 (`reviews/step-12-check-4.md`, 2026-12-23), nit

- **S12-17** (fixed in step 12 fix 4, 2026-12-23) (PR #23's body, choice 22): leaves out that `notification()` finding the loss itself on a hold that wasn't listening does return `ConnectionLost` (other uses are still told). Fix: complete the record.

### From step 06's focused check 4 (`reviews/step-06-check-4.md`, 2026-12-23), nit

- **S6-18** (fixed in step 06 fix 4, 2026-12-23) (R-0367, PR #17's body): "a fraction is left to Postgres, which rounds it" is wrong for an integer field over a `numeric` column with no scale: Postgres keeps `1.5` and the whole-number range check refuses the insert. Behaviour follows the owner's decision; fix the wording.
- **S6-20** (R-0367, the doc comment on `int_range_check`, manifest): "one with digits after the point" read literally covers `1.0` and `1.5e1`, which the code counts by value as integers and accepts. Reword to "one whose value has a fraction (`1.5`, not `1.0` or `1.5e1`)" in the same places. From step 06 check 6.
- **S6-22** (tests/ui/fail/model_rule_default_breaks_a_bound_or_choices.rs, the rules' default message): the case's defaults are also refused by S6-15 now (the rules' refusals fire first, so it still shows them); its comment and the message "Change the default or the rule" don't say the default must also be of the column's kind. From step 06 check 7.
- **S6-23** (the rules code's generated `value` parameter): a `clean` function named `value`, written `clean = "value"`, is shadowed by the parameter on every kind of field (E0618; rustc names the shadowing; `self::value` works). Fix with a `Span::mixed_site()` parameter, or refuse a bare `value` with a message pointing to `self::value`. From step 06 check 8.

### From step 09's focused check 6 (`reviews/step-09-check-6.md`, 2026-12-23), nit

- **S9-22** (rules): Postgres joins two string literals separated by a newline (`'0' -- c` newline `'5'`), but morm leaves that default unchecked. Predates fix 5; also happens with no comment.

### From step 13's review 1 (`reviews/step-13-review-1.md`, 2026-12-23), nits

- **S13-12** (PR #24's body): choice 5 is inaccurate (see S13-2), and choice 2 is superseded by the owner's answer (b) on `Param`.
- **S13-13** (`contracts.md`, `Param` (b)): `str` and `[T]` have no `Fits<Self>`; every user `SqlType` will need one, which `contracts.md` should say; `Own` can fold into `Free`. For the fix round writing in (b).
- **S13-14** (two test types): `float4` listed in `CARRIES` for an `f64` is a deliberate lossy declaration for the S4-17 tests, but the comment reads as advice to copy it.

### From step 13's review 2 (`reviews/step-13-review-2.md`, 2026-12-23), nits

- **S13-16** (`SqlType` rustdoc; step 50's R-1296): the rustdoc doesn't say a user type needs `Fits<Self>` to be a free parameter, and R-1296's line doesn't say a free `&v` needs `morm::field_value!`.
- **S13-17** (PR #24's body): open question 2 (collation) isn't marked answered (a).

### From step 12's nightly-fix check (`reviews/step-12-nightly-check.md`, 2026-12-23), nits

- **S12-18** (`tests/tests/repo_policy.rs`, the restart guard): names `hold.rs` and `pool.rs` by hand and reads `MORM_TEST_DSN` only on the job; a new restarting test in another file, a DSN set on the step or the workflow, `cargo test --locked`, `--all`, `--package morm-tests`, or tests run from a script all pass it without the variable. Find the test files that call `restart_server(`, treat a DSN at any level alike, count those command forms.
- **S12-19** (`tests/src/lib.rs:132`, `ci.yml`'s integration job comment): both still name only step 11 as needing the restart command.
- **S12-20** (INDEX "Step 12's nightly fix", PR #27's body): the panic comes halfway through the test, so its termination half ran and passed and only the restart half went untested. INDEX corrected 2026-12-23; the PR body still overstates it.

### From the serde-minimum PR (#28, 2026-12-23), nit

- **Deps-1** (`tests/Cargo.toml` line 47): `tokio = { version = "1", ... }` names the yanked 1.0.0 as its minimum. The crate is `publish = false` and the lock file has 1.54.2, so no user is affected; raise it to `1.54.1` to match `crates/morm`, so no `Cargo.toml` names a yanked minimum.

### From step 13's focused check 6 (`reviews/step-13-check-6.md`, 2026-12-23), nits

- **S13-25** (cast and type check): `serial[]` and `"serial"[]` are taken as `int4[]`, so a `Vec<i32>` on either compiles, but Postgres refuses them ("array of serial is not implemented") when the table is created. Refuse them at compile time.
- **S13-26** (`canonical_type`): `canonical_type("pg_catalog.serial")` gives `int4` while `canonical` gives `serial`; the cast and integer check refuse it, and Postgres refuses the column. Make the two agree (no type) and PR #24's "stay no type" literally true.

### From step 28's review 1 (`reviews/step-28-review-1.md`, 2026-12-24), nits

- **S28-8** (PR #29's body): says "the first run failed" (five pushes failed before `6c3a7c9`), and implies `sql!` already registers through the macro, though the fixture's `QueryMeta` is hand-written; step 45 wires `sql!` to it.
- **S28-9** (CI's clippy): never compiles the `cfg(morm_mgr)` code with `-D warnings`.

### From step 07's review 1 (`reviews/step-07-review-1.md`, 2026-12-24), nits

- **S7-7** (`Range`'s `Deserialize`): accepts an inclusive flag on an unbounded side and drops it; no stored value changes.
- **S7-8** (tests): no test reads a view through `from_row_as`.
- **S7-9** (PR #30's body; tests): claims a derive written above `#[model]` is caught; true by the same mechanism, but no test compiles such a derive (the tests crate's serde has no derive feature).
- **S7-10** (PR #30's body): the probe claim needs S7-5's caveat.

### From step 28's review 3 (`reviews/step-28-review-3.md`, 2026-12-24), nits

- **S28-20** (morm-admin's second-morm message): shows identical versions when the two morms differ only in source; name the sources too.
- **S28-21** (morm-admin): a dependency that is only a `dylib` builds, then fails at run time with a cryptic loader error; refuse it before building, naming it.

### From step 07's focused check 5 (`reviews/step-07-check-5.md`, 2026-12-24), nit

- **S7-13** (`contracts.md`): the comment above `OrDefault` doesn't say step 17 also makes it an `ExactShape`, and `Body`, `ExactShape` and `ExactSeed` aren't recorded in contracts at all; R-1301 states it plainly.

### From step 28's focused check 5 (`reviews/step-28-check-5.md`, 2026-12-24), nit

- **S28-25** (morm-admin, choice 30): the code handles `dep?/feature` in `required-features`, but cargo rejects `?` there, so that branch never runs; drop it or note why it stays.

### From step 08's review 1 (`reviews/step-08-review-1.md`, 2026-12-24), nits

- **S8-8** (`groups()`): lists a model-level group that guards no field.
- **S8-9** (README): doesn't say an app that only uses `sudo` still needs `morm::groups!();` and `G` in scope.
- **S8-10** (PR #31's body): "step 06" should say step 04 (fixed in fix round 1 if touched).

### From step 28's focused check 7 (`reviews/step-28-check-7.md`, 2026-12-24), nits

- **S28-28** (PR #29's body): says incompatible exact requirements stop "with choice 37's hint"; they stop in the featureless `cargo metadata` run, with the crate-lines hint (which doesn't mislead, since cargo names the member).
- **S28-29** (`crates/morm-admin/src/mgr.rs`, comments on `same_decl()` and `required_features()`): say cargo "unifies those to one version or stops"; a semver-incompatible pair builds both versions (the README is right).

### From step 08's focused check 3 (`reviews/step-08-check-3.md`, 2026-12-24), nit

- **S8-13** (README "Groups" bullet): says a model with no groups takes a global group "of any `groups!`" but not that a scoped-only model does too; "as its name does in `from_names`" holds only for the app's own groups. Say "of any `groups!`" in the scoped-only sentence too.

### From step 56's review 1 (`reviews/step-56-review-1.md`, 2026-12-24), nits

- **S56-6** (TextEnum CHECK): an `Option<Vec<TextEnum>>` field gets the `array_remove` form, which choice 3 reserves for lists of `Option`s; harmless, as step 05's shape CHECK refuses NULL elements.
- **S56-7** (pg_types errors): bad composite text and the `unknown`-variant write error name no field; naming one would be a contract change.
- **S56-8** (PgDomain message): the refused-carrier message says "sent only as text", though a domain is sent as its base type.
- **S56-9** (PgComposite): a struct with no fields compiles but can't be read back; a raw-identifier field serializes as `r#name`.

### From step 29's review 2 (`reviews/step-29-review-2.md`, 2026-12-24), nit

- **S29-16** (`default_text.rs`): treats a vertical tab as whitespace when continuing a string, as Postgres 17 and 18 do; 15 and 16 don't, where such a default only fails with a syntax error (nothing reaches past its column).

### From step 56's review 2 (`reviews/step-56-review-2.md`, 2026-12-24), nits

- **S56-13** (`contracts.md` `SqlType`): doesn't say `CAST_LIST` can hold a refusal message; add when step 41's budget has room.
- **S56-14** (`decisions_by_step.md`): regenerate after PR #33 merges, since main's "Step 56's focused fix 2" entry names IDs only on the branch.

### From step 56's focused check 5 (`reviews/step-56-check-5.md`, 2026-12-24), nit

- **S56-19** (composite `uuid` message): reads "its `sql` is `uuid[]`, a `uuid`" on a list; drop ", a `uuid`" and update the `.stderr`.

### From step 29's focused check 5 (`reviews/step-29-check-5.md`, 2026-12-25), nit

- **S29-24** (`crates/morm-migrate/tests/catalog.rs`): no test proves choice 22's ordering (client_encoding pinned before the other settings are read and restored); add a non-ASCII `search_path` to `a_session_in_another_client_encoding_reads_every_name_right` and check it's unchanged after `read` and `read_in`.

### From step 14's review 1 (`reviews/step-14-review-1.md`, 2026-12-25), nits

- **S14-10** (held connections): a held connection behind the connection generation clears its caches before every cached run.
- **S14-11** (CI loom step): passes vacuously if its `RUSTFLAGS` is lost; make it fail when no loom test ran.
- **S14-12** (morm): leftover `Pooled::start` and `finished` API, and a doc comment still naming `__client()`.
- **S14-13** (stale machine): a replacement's run skips `before_run`.
- **S14-14** (stale machine): `end_read` checks the epoch in force rather than the call's epoch.
- **S14-15** (PR #35's body): stale numbers.

### From step 30's focused check 6 (`reviews/step-30-check-6.md`, 2026-12-25), nits

- **S30-33** (README, S30-30's route): when the table is made again under a different owner, the restore gives the old owner its privileges as an ordinary grant and the new owner none on its own sequence; the route should say to revoke the old owner's grant and grant the new owner its own.
- **S30-34** (README, S30-30's route): with several roles dropped, each refused `migrate` names one; say to repeat until `migrate` runs.

### From step 14's review 2 (`reviews/step-14-review-2.md`, 2026-12-25), nits (fixed in fix round 2 if done)

- **S14-19** (PR #35's body, choice 22): Postgres treats `\v` as whitespace from 17, not 16; the code is unaffected.
- **S14-20** (`crates/morm/src/stale/loom.rs` notes): over-broad claims that property (1) holds with both orderings weakened (a loom limit, not the memory model) and that loom tries every value a load may read.
- **S14-21** (PR #35's body): the merged step 41 figure is now 173,469.

### From step 31's review 1 (`reviews/step-31-review-1.md`, 2026-12-26), nits (to be fixed in fix round 1)

- **S31-11** (`morm-admin`): `--help` needs a valid `morm.toml`.
- **S31-12** (lint): finding subjects name the schema inconsistently.
- **S31-13** (step 32's R-0594): could name the function and test it removes.
- **S31-14** (PR #39's body): the CI line leaves out the failing `ci` summary job.

### From step 14's focused check 4 (`reviews/step-14-check-4.md`, 2026-12-26), nits (fixed in fix 4, `af9b155`)

- **S14-26** (`exec.rs`): the old connection's close wait is capped at 60 s even when `wait_timeout` is longer.
- **S14-27** (`connect.rs`): cancel sockets use the driver's default keepalives.
- **S14-28** (`connect.rs`): a `target_session_attrs` refusal reads "error communicating with the server".

### From step 31's review 2 (`reviews/step-31-review-2.md`, 2026-12-26), nits (to be fixed in fix round 2)

- **S31-18** (lint sizes): the row estimate ignores fillfactor; over-counts, should be documented.
- **S31-19** (`morm-admin`): `mgr lint help` is refused.
- **S31-20** (PR #39's body): earlier sections describe the code before fix round 1.

### From step 31's focused check 3 (`reviews/step-31-check-3.md`, 2026-12-26), nits (to be fixed when main is taken in)

- **S31-21** (lint sizes): `Sizes::read`'s rustdoc says every difference from the planner errs toward reporting; false for narrow typmod columns (a never-analyzed 30,000-row table read as 8,476). Correct the doc or count typmod widths.
- **S31-22** (README, `contracts.md`): a relative `MORM_MIGRATIONS_DIR` also resolves against the loaded file's folder; say so.
- **S31-23** (PR #39's body): the member-folder question still listed as open; the owner answered (a).

### From step 14's focused check 5 (`reviews/step-14-check-5.md`, 2026-12-26), nits

- **S14-29** (`connect.rs`), owner chose (c) for the hardening pass: when an earlier address's server answer (53300, no TLS, old PgBouncer) is followed by the last address failing another way, keep the per-address list but still retry on 53300, give the `sslmode` notice and the old-PgBouncer `Error::Config` when any address said so.
- **S14-30** (`connect.rs`): a host name rustls can't use as a server name reads "error communicating with the server" instead of "error performing TLS handshake".
- **S14-31** (S14-25's tests, CI): a skip only prints and returns, so CI can't show they ran; make a CI-only variable turn the skip into a failure.

### From step 15's review 1 (`reviews/step-15-review-1.md`, 2026-12-27), nits (S15-9 to S15-12 to be fixed in fix round 1)

- **S15-8** (reads): `fetch_json` and `stream_json` include `#[col(secret)]` columns; step 26 builds R-0259 and T-0067, which cover it. Check there.
- **S15-9** (reads): a negative limit reaches Postgres and fails there.
- **S15-10** (PR #40's body): two stale lines.
- **S15-11** (reads): a bad `.q()` fragment or alias returns `Error::Config`.
- **S15-12** (T-0283's test): uses a `str` where the obligation's example is an interval.

### From step 15's review 2 (`reviews/step-15-review-2.md`, 2026-12-27), nits (to be fixed in focused fix 2)

- **S15-15** (PR #40's body): CI line says "queued"; budget given as 174,769.
- **S15-16** (`pooler_reads.rs`): a doc comment above the wrong item.
- **S15-17** (README, R-0392): a flattened field sorts by its path; not said.
- **S15-18** (reads): the None-key message suggests an unquoted column name.

### From step 32's review 1 (`reviews/step-32-review-1.md`, 2026-12-27), nits (the cheap ones to be fixed in fix round 1)

- **S32-12** (T-0209's test): returns before finding any decision, so "both" is never shown.
- **S32-13** (`lint_refusals`): matches a lossy decision to its op by table-name substring.
- **S32-14** (`resolve`): its own BEGIN … COMMIT would end a caller's transaction.
- **S32-15** (meta.json): data-effect values aren't validated.
- **S32-16** (files): no fsync when writing.
- **S32-17** (tests): one test leaves its temp folder.
- **S32-18** (CLI): Ctrl-C at a prompt may wait for Enter; SIGTERM not handled.
- **S32-19** (decisions): a list's lines recorded with any answer.
- **S32-20** (PR #41's body): stale lines; choice numbers differ from the brief's.

### From step 15's focused check 3 (`reviews/step-15-check-3.md`, 2026-12-31), nits (S15-26 to be fixed in fix 3)

- **S15-24** (README): with the caches off, `.count()`, `.exists()` and `.filter_cols(..)` are refused too on a model with a `READ_AS = ""` column; the notice doesn't say so.
- **S15-25** (`Types::at_open`): one type missing from a database fails the whole lookup and logs a server error at each open; goes away if by-name lookups go.
- **S15-26** (step 20's text): inside a transaction behind a pooler, step 20 must pass `Route::Direct`, or the describe's COMMIT commits the user's transaction.
- **S15-27** (`DESCRIBES`): a leftover `_morm_describe_<n>` on a PgBouncer session can make another process's describe fail with 42P05.

### From step 32's review 2 (`reviews/step-32-review-2.md`, 2026-12-31), nits (all fixed in fix round 2)

- **S32-27** (`min_postgres`): a call to a user's own function, such as `app.uuidv7()`, is taken for Postgres's.
- **S32-28** (makemigrations): `integer` to `serial` is refused with only Postgres's raw error.
- **S32-29** (PR #41's body): the CI line is missing; one test comment is wrong.
- **S32-30** (fingerprint test): the pinned hash covers only a few object kinds.
- **S32-31** (messages): cite plan steps 51 and 57; `rebase-chain` says "nothing to do" after finishing a stopped rebase.
- **S32-32** (down): unrestored column options are named only in a code comment.

### From step 32's review 3 (`reviews/step-32-review-3.md`, 2027-01-01), nits (S32-37 recommended for the last fix, the cheap ones with it)

- **S32-37** (`tokens`, `effect.rs`): a carriage return ending a comment, an `E''` string continued on the next line, a non-ASCII dollar tag, `standard_conforming_strings = off`, or a `STABLE` function calling a deleting one can hide a loss when no made-up row fits the table.
- **S32-38** (R-0949): a down that swaps two names of one type, or drops and adds an identity, is sealed `none`; the README names neither.
- **S32-39** (README): `pg_attver` is stock Postgres's own option, not "some server builds'".
- **S32-40** (`features.rs`): false hits on `json_object(keys, value)` and `json(format)`.
- **S32-41** (PR #41's body): says no open question; Q8 is open.

### From PR #48's focused check (`reviews/pr-48-check.md`, 2027-01-01), nit

- **P48-10** (T-0147's test, `raising_the_generation…`): passes with a bare `Sync` at every checkout; compare the three backends' `state_change` before and after a `db.hold()` (about seven lines, tried).
