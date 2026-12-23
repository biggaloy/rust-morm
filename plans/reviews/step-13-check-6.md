# Step 13, focused check 6 (fix 5): PR #24 at `89d034c`

A focused check under "Review cap": only `git diff 4d6c47b origin/step-13-types`. Read on `origin/main` (`f58b4ff`): `reviews/step-13-check-5.md`, INDEX Decisions "Step 13's check 5 choices" and "Step 13's focused fix 5", `briefs/step-13-fix-5.md`, and PR #24's "Fix 5" section (choices 31 to 33). I didn't read or run `plans/models/`.

## Summary

- **Blocks:** none.
- **Nits** (for `plans/backlog.md`): S13-25 and S13-26. Both are about corners of the serial names that Postgres refuses loudly. Neither changes data or misleads a user.
- **S13-20 is fixed.** The time crate's types are in every list of timestamp families and mapped types. The new T-0220 cases are right.
- **S13-21 is fixed.** T-0339 keeps the switch to a build under the test crate's own `cfg` flag. It rules out a cargo feature, a setting, a public function an app can call and an environment variable.
- **S13-22 and S13-23 are fixed** as asked.
- **S13-24 is fixed.** The six quoted lower-case serial names are read as the bare names in the cast, the integer check, the type check, the foreign-key comparison and the sequence name. `"SERIAL"` and `pg_catalog.serial` stay refused, and R-1212 says so.
- **Ready to merge?** Yes. CI is green on `89d034c` in both runs, every checker is at 0, and PR #24 is `MERGEABLE`/`CLEAN`.

## Checks run

- **CI on `89d034c`:** both runs were green, 26 of 26 jobs each: push run 51392933168 and pull-request run 51392949241.
- **Checkers on the PR head:**
  - `check_coverage.py --step 13 --code crates tests benches fuzz .github` and the plain form: 1306 requirements, 340 test obligations, 0 problems.
  - `check_step_refs.py`: 0 gaps.
  - `budget.py`: 0 over the cap. Step 41 is at 179,673 (100%).
  - `decisions_by_step.py`: 329 Decisions, 0 gaps.
- **Changed IDs:** I compared `manifest.json` entry by entry. Changed: R-0201, R-0612, R-1103, R-1207, R-1212, R-1213, R-1302, R-1306, T-0220, T-0223, T-0338, T-0339 and T-0340. None are new or gone. This matches the PR body.
- **Mergeability:** GitHub reports `MERGEABLE`/`CLEAN`, and `git merge-tree --write-tree origin/main origin/step-13-types` writes a tree with no conflicts.
- **A probe unit test,** run locally and not committed, called `cast_name`, `int_column`, `canonical` and `canonical_type` on 13 spellings. The results are below.
- **A scratch crate on the PR head, built against morm by path:**
  - These compile:
    - `i32` on `"serial"` as a key;
    - `i64` on `"bigserial"` as a key, with an `i32` foreign key to the `"serial"` key;
    - `i16` on `"smallserial"`;
    - `Option<i32>` on `"serial4"`;
    - an `i32` foreign key on `"serial4"` to the `"serial"` key.
  - An `i64` on `"serial8"` with a foreign key to the `"serial"` key is refused, because the types differ (`int8` against `int4`), as on the bare names.
  - These are refused with the right message:
    - `i32` on `"SERIAL"` and on `pg_catalog.serial`, by the integer check;
    - `String` on `"serial"`: "`int4` isn't one of them".
  - `String` on `"SERIAL"` compiles, as on any type morm doesn't know.
- **On a throwaway 18.6:**
  - `CREATE TABLE q (a "serial", b "serial4", c "bigserial", d "serial8", e "smallserial", f "serial2")` gives `integer`, `integer`, `bigint`, `bigint`, `smallint` and `smallint` columns, each with a sequence `q_<col>_seq`.
  - `"SERIAL"`, `pg_catalog.serial` and `pg_catalog."serial"` are "type does not exist".
  - `"serial"[]` and `serial[]` are "array of serial is not implemented".
  - `"serial"(3)` is "type modifier is not allowed for type "integer"".

## S13-20

- **The lists.** These now name `OffsetDateTime` beside `DateTime<Utc>`, and `PrimitiveDateTime` beside `NaiveDateTime`:
  - R-1103's and R-0612's families;
  - R-1207's and R-1302's cross-carrying;
  - T-0223's reads.

  R-1213 maps all four of the time crate's types as chrono's four, so T-0334's "each type R-1213 lists" now covers them. T-0338 gains a closing clause for the two cross-carried time fields (choice 32), which `tests/time_types.rs` reads. Both `contracts.md` comments name them too.
- **Nothing still lists chrono's types alone.** I searched every step file, `contracts.md` and `rules.md` for chrono's type names and found:
  - step 05's R-0186, which lists both crates;
  - step 05's "such as `DateTime<Utc>` on `timestamp`", step 41's T-0220 refusal cases and step 45's `NaiveDateTime` into `timestamptz`, which are single examples, not lists;
  - nothing else.
- **The code's own lists agree.** `RangeElem`'s doc and `convert.rs` name the time types. `time_types.rs` already gives `OffsetDateTime` `tstzrange` and `PrimitiveDateTime` `tsrange`.
- **T-0220's new cases are right against R-0612.** These pass:
  - an `OffsetDateTime` built against `timestamptz(3)` on `timestamptz(6)`;
  - a `PrimitiveDateTime` "likewise", that is, against `timestamp(0)` on `timestamp(3)`.

  Each is in its family with any precision, as the chrono cases beside them are.

## S13-21

T-0339 now reads "a switch that exists only in a build under the test crate's own `cfg` flag, as registration is behind `cfg(morm_mgr)`, and never as a cargo feature, a setting, a public function an app can call or an environment variable". That is the recommended wording, and it rules out each of the leaky forms. R-1305 is unchanged (choice 33). That is fine, since T-0339 is where the switch is named. The branch has no such switch yet, so nothing in code has to match.

## S13-22 and S13-23

- **R-1306 and T-0340** both say "every Postgres matrix in the workflows (`ci.yml`, `nightly.yml` and `release.yml`)".
- **R-0201** lists `_numeric` beside `_int2`, `_int4` and `_int8`.

## S13-24

- **The cast:** `base_cast` reads the six names through `named`, which takes a bare word in any case or a quoted name exactly, and only at position 0 with nothing after it.
  - `"serial"` casts to `int4`, `"bigserial"` and `"serial8"` to `int8`, and `"smallserial"` and `"serial2"` to `int2`.
  - `"SERIAL"`, `pg_catalog.serial` and `public.serial` keep their spelling, so they are no type. The unit table pins all of this.
- **The integer check (`int_column`):** a quoted lower-case name gives its integer type. `"SERIAL"`, `pg_catalog.serial` and `pg_catalog."serial"` are `Other`, which is pinned in `an_integer_column_is_read_in_every_spelling`.
- **The type check:** this is the cast. A `String` on `"serial"` is refused as on `int4` (scratch crate above).
- **The foreign-key comparison and the defaults:** `canonical` and `canonical_type` map a lone quoted serial name to its integer type, which is pinned in `column_types_are_compared_as_postgres_names_them`. The scratch crate's foreign keys compare as on the bare names.
- **The sequence name:** `taken` treats a quoted lower-case serial name as having a sequence, and a bare one in any case. `an_explicit_name_postgres_already_holds_is_refused` pins `inv_t_seq` for a `"bigserial"` field. This matches Postgres's `q_<col>_seq` above.
- **R-1212** says "bare or quoted in lower case as Postgres reads them".
- **Choice 31** (only the lower-case quoted spelling) matches Postgres. See Checks run.

## Findings

### S13-25 · nit · R-1212 · `crates/morm-core/src/cast.rs`, `crates/morm-macros/src/sql_type.rs`

morm takes `serial[]` as `int4[]`, and with fix 5 `"serial"[]` too:

- `cast_name` gives `int4[]` for both.
- `int_column` gives `(Int4, list)`, so a `Vec<i32>` on either compiles.

Postgres refuses both: "array of serial is not implemented" on 18.6. `canonical_type` also reads the two differently: `int4[]` for the bare name and `"serial"[]` for the quoted one. The bare form predates fix 5, and fix 5 only extends it to the quoted spelling.

No such column can exist, so a model can't match one. A table morm builds from this would be refused by Postgres when it is created. Nothing is lost, and nobody is misled.

**Fix:** refuse a serial name, bare or quoted, followed by `[]` or `array`, with a message saying that Postgres has no arrays of serial.

### S13-26 · nit · PR body (fix 5), choice 31 · `crates/morm-macros/src/sql_type.rs`

The PR body says `"SERIAL"` and `pg_catalog.serial` "stay no type" everywhere morm reads a type. That holds for `cast_name` and `int_column`. It doesn't hold for these two readers, which predate fix 5:

- `canonical_type("pg_catalog.serial")` is `int4`, because `known_type` includes the serial names, and that is what the foreign-key comparison and the default-kind check use.
- `canonical` gives `serial`.

It's harmless:

- an integer field on `pg_catalog.serial` is refused by the integer check;
- a `String` on it compiles, as on a type morm doesn't know;
- Postgres refuses the column ("type "pg_catalog.serial" does not exist").

**Fix:** have `canonical_type` and `canonical` leave a serial name after `pg_catalog.` as written, or correct the record.

## Cleanup

Removed:

- the throwaway 18.6 cluster and its log;
- the scratch crate, its target directory and the probe's diff files, all under `.claude/scratch/` in my worktree;
- the socket directory `~/.claude/scratch/chk6`;
- the local branch.

The probe unit test was never committed, and the worktree was restored before I branched. Nothing is left running.
