# Step 06, focused check 5 (fix 4): PR #17 at `c172982`

This is a focused check of step 06's fix 4 on PR #17 (branch `step-06-bases-indexes`, head `c172982`), under "Review cap". It covers only what fix 4 changed, `git diff 95cd43f origin/step-06-bases-indexes`:

- `non_decimal_number` and its call in `parse_col`, in `model_core.rs`;
- `int_range_check`'s doc comment;
- the unit test `non_decimal_numbers_are_told_apart`;
- R-0367's last sentence, and its `manifest.json` text;
- the new trybuild case `model_default_not_in_decimal`, and comments in two other cases.

I read `plans/reviews/step-06-check-4.md`, INDEX Decisions "Step 06's check 4 choice" and `plans/briefs/step-06-fix-4.md` on origin/main. On the branch I read R-0367, R-0775 and R-0201 (for what R-0367's new sentence touches), and the PR body's "Fix 4" section. I didn't read `plans/models/`.

I ran three kinds of probe:

- **Probe models**, compiled inside the PR's `morm-tests` crate at `c172982`.
- **SQL probes** on throwaway Postgres 18.6 and 17.11 servers.
- **The same SQL on Postgres 15.15**, built from postgresql.org's tarball. Its SHA-256 `5753aaeb…13aaa` matched the published one.

Nothing was committed to the PR branch. The servers, the build, the probe file and the target folder were in the worktree's scratch folder, and all of it has been deleted.

## Verdict

S6-17 (a) is built as decided. Every default that is wholly a hex, octal or binary number, or a number with `_`, is refused on every field with a clear message. Decimal defaults compile as before.

Choices 30 to 32 are sound. On choice 30, such a number inside an expression can't fail silently on Postgres 15. It fails loudly, at `CREATE TABLE`. Details below.

One finding blocks, S6-19. It's wording only. R-0367's new S6-18 clause says a fraction on a `numeric` column is left to Postgres, and that the range CHECK refuses the row "if a fraction is left after the column's scale". On a `numeric` with a scale, R-0775 and the code refuse that default at compile time. So R-0367 now contradicts R-0775.

S6-19 wouldn't make the library behave wrongly, lose data or mislead a user. The code is stricter than the sentence, and R-0367 isn't user-facing text. So under "Review cap" (item 4, after review 3), the owner may queue it rather than hold the merge.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-19 | blocks (wording only) | R-0367 (S6-18's clause); `int_range_check`'s doc comment; PR body fix 4 | "on a `numeric` column the range CHECK refuses the row if a fraction is left after the column's scale" implies `1.5` on `Option<u32>` with `sql = "numeric(20,0)"` is rounded to `2` and inserted. R-0775 makes it a compile error ("doesn't fit `numeric(20,0)`"), and the code does too. Only on a `numeric` with no scale does a fraction reach Postgres, and there the range CHECK refuses it |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 06 --code crates tests benches fuzz .github`, and plain (PR head) | 1302 requirements, 338 test obligations, 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap |
| `decisions_by_step.py` (PR head) | 264 Decisions, 794 bindings, 0 gaps. The committed file is unchanged |
| CI on `c172982` | Green: push run 51293579447 and pull_request run 51293591032, 19/19 jobs each. The superseded runs on `d2ae463` were cancelled |
| Merge with `origin/main` | Clean (`git merge-tree`) against `29e1f66`, and again against `00c3e67`, main when this was written. GitHub showed `mergeable: UNKNOWN` while computing |
| `manifest.json` | Changes only R-0367's `text` and `block`, matching the step file |

## S6-17 (a), as decided

`non_decimal_number` is true when the trimmed default, after one optional sign, meets three conditions:

- it starts with a digit or `.`;
- it has only ASCII letters, digits, `_`, `.`, `+` and `-`;
- it is either `0x`, `0o` or `0b` (any case) followed by at least one character, or it contains `_`.

`parse_col` runs this check on every field: model, base and flattened-set sites alike. It reports the error at the default's span, and the field's "isn't a literal" error is then left out (choice 32).

### Refused, in the probe model and the trybuild case

Every one of these gave the new message, and only it:

- On `Option` fields: `0x186A0`, `100_000`, `0o17` and `0b101` (the trybuild case), plus `1e1_0` and `-0X7fff` (probe).
- On plain fields: `0x10`, `1_000`, `0O17` and `0B101` (the trybuild case).
- On a `db_set` field: `0x10` (probe).
- On an `OrDefault` field: `0b1` (probe).

The unit test covers signs, case, spacing, `1_000.5` and `.5_0`.

The message names the default and the field. It says why: Postgres 15 doesn't read these forms, and morm checks only decimal. It says what to do: "Write it in decimal, without `_`".

### Still compiles, in the probe model

These compiled at `c172982`:

- on `Option<i16>`: `007`, `1E3` and `+5`;
- `-0` on `Option<u8>`;
- `1.5e3` on `Option<f64>`;
- `12` on a plain `i32`;
- `1.5` on `Option<u32>` with `sql = "numeric"`.

The pass case `option_literal_defaults_within_their_range` only had comments changed, and it still passes in CI.

Nothing PG 15 reads is refused. The new rule matches only forms that start with a digit or `.` and contain `_`, or start with a radix prefix. On 15.15, every such form fails with "trailing junk after numeric literal" (`0x10`, `1_000`, `0o17`, `0b101`, `-0x10`, and `0b1` in a `SELECT`).

## Choices 30 to 32

### Choice 30: a non-decimal number inside a larger expression

Choice 30 is sound. Here is what happens on 15 against 16 and later, for the owner.

**Inside an expression.** I tried six defaults: `0x10 + 1`, `(0x10)`, `0x10::int4`, `coalesce(null, 1_000)`, `abs(-0b101)` and `(0x186A0)`.

- **18.6 and 17.11:** each `CREATE TABLE` succeeds. The inserts store 17, 16, 16, 1000 and 5. `(0x186A0)` on `smallint` fails the first insert ("smallint out of range"), as `(100000)` does.
- **15.15:** every one fails at `CREATE TABLE` with "trailing junk after numeric literal". Postgres 15 refuses any digit run followed by letters or `_` when it parses the statement. So it can't read such a number as something else without an error.

**Where it shows.** Step 29's scratch build creates the tables, so the failure shows there when the scratch server is 15. If the scratch server is 16 or later and the target is 15, it shows instead when the migration is applied to the target. Either way it's loud, never silent.

**Quoted text.** A related case is text that the server reads as a number. It's outside choice 30, which is about number tokens.

- **Folded at `CREATE TABLE`:** a constant cast is folded when the table is created, so `'0x10'::int4` and `'1_000'::numeric` fail `CREATE TABLE` on 15.15 ("invalid input syntax"). Both work on 18.6 and 17.11.
- **Built at run time:** `('0x' || '10')::int4` creates on 15.15 and fails only at the first insert ("invalid input syntax for type integer"). That passes a scratch build on 15 and fails later. It's still loud.
- **No version difference:** `'0x10'::float8` gives 16 on all three servers.

Any non-literal default can fail at the first insert, as R-0367 already leaves to Postgres, so this isn't a finding.

### Choices 31 and 32

**Choice 31** (any number with `_` is refused, a fraction or exponent included): sound. On 15.15, `1_000` fails at `CREATE TABLE`. So do `1_0e4` and `.5_0`, by the same lexer rule.

**Choice 32** (one error per such default, replacing "isn't a literal"): sound. `refused` is set, which skips the non-`Option` error. The trybuild `.stderr` shows one error each on `e` to `h`.

## R-0367's new wording

What matches the code:

- **"An integer one, written in decimal (`100000`, `-1`, `1e10`), must also be within …":** true. The range check reads only `number`'s decimal forms.
- **"A number default in hex, octal or binary (`0x186A0`, `0o17`, `0b101`, any case) or with `_` (`100_000`) is a compile error on every field, saying to write it in decimal: Postgres 15 doesn't read these forms":** true. A whole default is refused on every field kind (above), with that message. "A number default" fits choice 30, since a number inside an expression isn't the default.
- **"where an integer column rounds it":** true. The fraction compiles, and `int2`/`int4`/`int8` round it.

What doesn't: the `numeric` clause, which is S6-19.

## Findings

### S6-19 (blocks, wording only): the `numeric` clause contradicts R-0775

- **IDs:** R-0367 (fix 4's S6-18 clause) and its `manifest.json` text; the doc comment on `int_range_check` in `crates/morm-macros/src/model_core.rs`; the PR body's fix 4 S6-18 bullet.
- **What's wrong:** R-0367 now reads: "one with digits after the point is left to Postgres, where an integer column rounds it, and on a `numeric` column the range CHECK refuses the row if a fraction is left after the column's scale (all of it on a `numeric` with no scale)."
  - **What the clause implies:** take `numeric(20,0)`. Its scale would round `1.5` to `2`, no fraction is left, and so the default compiles and inserts.
  - **What R-0775 says:** "On any field, a literal its `numeric(p, s)` column would store rounded is a compile error."
  - **What R-0201 allows:** an integer field may sit only on a `numeric` with scale 0 or below, or with none.
  - **Where a fraction ends up:** with a scale, R-0775 refuses it at compile time. With no scale, it reaches Postgres and the range CHECK refuses it. It is never "left after the column's scale" with some of it removed.
- **Evidence:** in a probe model at `c172982`, `#[col(sql = "numeric(20,0)", default = "1.5")] a: Option<u32>` is refused with "`default = "1.5"` on `a` doesn't fit `numeric(20,0)`, which keeps 0 digits after the point, so Postgres would store it rounded …". With `sql = "numeric"` it compiles. Check 4 found the range CHECK refuses that insert on 18.6 and 17.11.
- **Why it blocks:** under "Review process", requirement text is *blocks*. Here two requirements contradict each other, and the sentence fix 4 wrote isn't what the code does.
- **Impact, for the owner:**
  - It wouldn't make the library behave wrongly or lose data, since the code refuses more than the sentence says.
  - It wouldn't mislead a user, since R-0367 isn't README text.
  - So under "Review cap" item 4 it may go to the backlog instead of holding the merge.
- **Recommended fix:** one clause, in R-0367, its `manifest.json` text, the `int_range_check` comment and the PR body. For example: "one with digits after the point is left to Postgres, where an integer column rounds it; on a `numeric` column with a scale R-0775 refuses it at compile time, and on one with no scale the range CHECK refuses the row." No code or test change.

## Is PR #17 ready to merge?

The code is. S6-17 is built as decided, and choices 30 to 32 are sound:

- CI is green on `c172982` (both runs).
- The checkers show 0 problems.
- The PR merges cleanly with `origin/main` (`00c3e67`).

The one thing left is S6-19, a wording fix to R-0367. It needs either the one-clause fix (no code change; a short check of that sentence would do), or the owner's word that it's queued in the backlog under "Review cap" item 4. Either way, it's the only thing standing before the merge.
