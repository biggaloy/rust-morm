# Step 04, focused check 2 (fix round 5)

PR #8, branch `step-04-model-core`, head `8b28c80`. This is a focused check, not a full review. Scope: the lines `git diff 7d7861a origin/step-04-model-core` touched (commits `0be4520`, `e07f8c4` and `8b28c80`).

I read `reviews/step-04-check-1.md` (S4-21 to S4-23), INDEX Decisions "Step 04's question 7" and "Step 04's focused check" (2026-12-10) on origin/main, and PR #8's "Fix round 5" section. I didn't read or run `plans/models/`. Grades follow "Review process" in `coordinator-briefs.md`.

## Verdict

Fix round 5 does what was decided, read literally:

- question 7 (a), which closes S4-21;
- S4-22;
- S4-23.

On real servers, every field type and literal the macro now accepts gives a model default equal to what Postgres stores. That holds on Postgres 18.6 and 17.11: 26 columns, 0 differ.

There's one gap. S4-22's fix makes the float rounding check name the field type's hidden `DefaultLiteral`, on fields that never hold the literal. A user type on `double precision` or `real` (R-1218) has no `DefaultLiteral`. So `Option<T>` with `not_null` and `db_set` no longer compile with a numeric default on such a column. Those are the ways out morm's own error names for that type. This is S4-25.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S4-25 | blocks | R-0775, R-0367; choice 50 | On `real` or `double precision`, an `Option`, `OrDefault` or `db_set` field of a user type with a numeric default no longer compiles. The error is "can't take a numeric literal `default`", and its note recommends the `Option<T>` with `not_null` the user wrote. It compiled at `7d7861a`, and R-0775's text doesn't refuse it |
| S4-26 | nit | R-0367 | S4-16's message for a quoted default on another `sql` still says morm reads one "or with no `sql`", without question 7's condition on the inferred type. The code comment above it says the same |

- **Would anything make the library behave wrongly, lose data or mislead a user?**
  - **S4-25:** it misleads a user. It refuses a model R-0775 allows, and the error's advice leads to the same error. Nothing goes wrong at run time, and no data is lost. Under "Review cap" point 5, it can't be queued quietly.
  - **S4-26:** no. Each statement it makes is still true, and the next error a user would hit gives the reason.
- **Is PR #8 ready to merge?** Not yet. S4-25 needs a small fix and a focused check, or the owner's decision to queue it with a loud README notice. S4-26 can go to `plans/backlog.md`.

## Question 7 (a), S4-21, S4-22 and S4-23

| Item | As decided | Where |
|---|---|---|
| Question 7 (a), closing S4-21 | Fixed | See the notes after this table |
| S4-22 | Fixed, with S4-25's gap | `literal_check` now runs the `rounds_as_column` assertion on every field with a number on a `real` or `double precision` column, on the type inside `Option` and `OrDefault` (`held_ty`, through the new `Wrapper for Option<T>`). On a field that doesn't hold the literal, a literal past `real`'s range is refused on `real`, and past `f32`'s on `double precision` for an `f32`-rounding type. The five new fields in `ui/fail/model_f32_default_on_double_precision.rs` cover `Option`, `Option` with `not_null`, `db_set`, and past-range on both columns. The pass case's `Option<Float4>` with `0.5` compiles. On 18.6 and 17.11, `real default 1e40` and `real default 1e-50` fail every insert that uses the default, with `out of range for type real`, and an insert that gives the column a value succeeds. So refusing them on any field is right |
| S4-23 | Fixed | `changed_on_the_way_in`'s first message now says Postgres "turns the number into text by its own rules, or refuses it (as `json` does)". On 18.6 and 17.11, `json default 1` fails at `CREATE TABLE` with `default expression is of type integer`. `text`, `citext`, `varchar` and `bpchar` with `default 1.50` store `1.50`. The `.stderr` follows |

**How question 7 (a) is built:**

- A quoted literal reaches the field only through `<T as DefaultText>::text`. `DefaultText` is implemented for `String`, `&'static str`, `Box<str>` and `Cow<'static, str>`, and for `morm-tests`' `Text` as a stand-in.
- With no `sql`, on a field `Default` and `new` fill, a const assertion `keeps_text(<T as SqlType>::CAST)` takes exactly `text`, `citext`, `json`, `varchar` and `bpchar`. Its unit test refuses `jsonb`, `bytea`, `char`, `texts`, `tex`, `""` and `text[]`.
- The review's `'\x41'` on inferred `bytea` (`Blob`) is refused at the `default`. So are `'{}'` on inferred `jsonb` and on `sql = "json"` (`Json`), and `Vec<u8>` and `serde_json::Value` checked against `DefaultText` directly. A `DefaultText` type mapping to `jsonb` (`Code`) is refused by the assertion.
- `Option`, `not_null` and `db_set` fields with the same defaults compile. That's choice 47, and it matches the decision's "can't take one" for the fields where morm holds the value. On those fields the column fills the value, so `Default` and `new` hold nothing that could disagree.

The touched text reads true against what's around it:

- **R-0367:** the five-name list for "with no `sql`", `bytea` added to the "any other type in `sql`" examples, and the `DefaultText` sentence.
- **R-0775:** the quoted-literal sentence; "on any field" moved to the front of the scale, length, float and other-kind list, which is now true of the float check.
- **`contracts.md`:** the shortened `DefaultLiteral` comment and its `DefaultText` sentence. It's 564 bytes before and 461 after, 103 shorter, as the PR body says.
- **The docs in `model_support.rs`**, the new messages and the `.stderr` files.
- **`manifest.json`:** its diff against `7d7861a` changes exactly R-0367 and R-0775, with no new IDs, as the PR body and INDEX say.

S4-26 is the one place outside the diff that didn't follow.

## Choices 46 to 51

- **Sound:** 46, 47, 48, 49 and 51.
  - Choice 48 matches `CAST` exactly. A schema-qualified `CAST` such as a user's `public.citext` is refused, which is the safe side.
  - Choice 51's three trybuild mismatches on my machine are unrelated cases: `no_list_of_lists`, `option_fits_only_an_option_field` and `retry_needs_a_clone_closure`. They come from my toolchain having `rust-src`. Every case this round touched matches.
- **Choice 50** is sound for morm's own number types. It doesn't say that naming the inner type through `rounds_as_column::<T>` requires `T: DefaultLiteral` on fields that never hold the literal. That's S4-25.

## Probes on Postgres 18.6 and 17.11

| Probe | Result |
|---|---|
| End to end | A scratch crate downstream of `morm` and `morm-tests` at `8b28c80` built one model with 26 literal defaults. For each, it created the same table by hand with `tokio-postgres`, inserted a row with only the key, read each column back in its own type, and compared it with `Probe::new(..)`. 0 differ on 18.6 and 0 on 17.11 |
| Quoted text, no `sql` (inferred `text`) | `'\x41 '`, `'{}'`, `'a\\b'`, `'it''s'`, `''` and `'  é ü  '` |
| Quoted text, with `sql` | `text`, `citext` (`'AbC '`), `json` with a repeated key and two spaces, `varchar`, `character varying` and `bpchar` with trailing spaces, `varchar(5)` (`'ab   '`), `char(3)` (`'ab '`) and `character(2)` (`'éü'`) |
| Numbers | Compared bit for bit: `real 0.1` (`Float4`), `double precision 0.1` (`Float8`), `double precision 0.5` on `Float4`, `real 0.5` on `Float8`, `float8 -1e-300`, `float4 16777216`, `real 3.4028235e38`, `int8 -9223372036854775808`, `numeric(12,2) 3.00`, `numeric(5,-2) 1500` and `numeric 42` on `Int8` |
| The ways out | `Option<Float4>` on `real` and on `double precision` with `not_null`, and `db_set` `jsonb '{}'` on `Text`, compile, and hold `None` and `Text("")` |
| What the macro refuses | Checked in SQL: `bytea '\x41'` stores 1 byte and `'a\\b'` 3. `jsonb '{"b":1,  "a":2}'` stores `{"a": 2, "b": 1}`. `"char" 'xy'` stores `x`. `bpchar` keeps `'y  '` as 3 bytes, though `bpchar::text` drops the spaces. Reading it as `String`, as the probe did, keeps them |
| S4-25 | Below |

## Checks

| Check | Result |
|---|---|
| CI on `8b28c80` | Green: push run 48608109991 and pull-request run 48608133228, 18 of 18 jobs each. GitHub reports PR #8 mergeable |
| `check_coverage.py --step 04 --code crates tests benches fuzz .github` | 1301 requirements, 337 test obligations, 0 problems |
| `check_coverage.py` | 0 problems |
| `budget.py` | 60 steps, 0 over the cap. Step 14 is at 178,554 on this branch, as the PR body says |
| `check_step_refs.py` | 60 steps, 214 pairs, 0 gaps |
| Local runs on `8b28c80`, rustc 1.99.1 | `cargo test -p morm-macros`: 41 passed. `-p morm --lib`: 26 passed. trybuild: every case this round touched matches; three unrelated cases differ from my `rust-src` |

## Findings

### S4-25 (blocks): S4-22's check needs `DefaultLiteral` on fields that never hold the literal

- **IDs:** R-0775, R-0367; choice 50.
- **File:** `crates/morm-macros/src/model_core.rs`, `literal_check`. The `column` assertion is `rounds_as_column::<#ty>(..)`, and `rounds_as_column<T: DefaultLiteral>` is in `crates/morm/src/model_support.rs`. Since this round it's emitted whether or not `fills(col)`.
- **What's wrong:**
  - A user type may declare its own `SqlType` and be a field (R-1218, `contracts.md`: "A user type implements it to be a field"). `DefaultLiteral` is hidden, and only morm's number types implement it.
  - For such a type with a numeric default, morm's `DefaultLiteral` message tells the user to write the column's default "as `Option<T>` with `not_null` or as `morm::OrDefault<T>`, so the database fills it". R-0367 also names `db_set`.
  - On a `real` or `double precision` column, those fields now reach `rounds_as_column::<T>` too. So they fail with the same error, at the `default`, with the same note.
  - R-0775 refuses a number on these columns only "that the field's type rounds to the other float". A type that carries `float8` and holds an `f64` rounds to neither other float, so the text allows the model.
- **Evidence:**
  - The probe type was `Meters(f64)`, with `SqlType` `CAST = "float8"`, `CARRIES = ["float8"]` and no `DefaultLiteral`. These fields compile at `7d7861a` (exit 0) and fail at `8b28c80` with E0277 "`Meters` can't take a numeric literal `default`":
    - `#[col(sql = "double precision", not_null, default = "0")] opt: Option<Meters>`;
    - `#[col(sql = "real", not_null, default = "0")] on_real: Option<Meters>`;
    - `#[col(sql = "double precision", db_set, default = "0")] set: Meters`.
  - The same field with no `sql` compiles at both heads, since no float column is named.
  - `OrDefault<Meters>` takes the same path (`held_ty`), but it can't be shown until step 17 gives `OrDefault` its `SqlType` and readers.
- **Would it make the library behave wrongly, lose data or mislead a user?** It misleads a user. A model R-0775 allows is refused, and the error's advice gives the same error again. Nothing goes wrong at run time, and no data is lost.
- **Fix:** where the field doesn't hold the literal (`!fills(col)`), take the field type's rounding from its `SqlType::CAST`, which every field type has (R-1208), instead of from `DefaultLiteral::ROUNDS`:
  - `float4` rounds to `f32`;
  - `float8` rounds to `f64`;
  - anything else doesn't round.

  Use `T::CAST` for `T`, and `Option<T>`'s, which is `T`'s. A small `const fn` beside `keeps_text` does it.
  - Add `Option<T>` with `not_null` and `db_set` fields of a user float type to `ui/pass/literal_defaults_postgres_keeps.rs`, and correct choice 50 in place.
  - If that isn't wanted, the other fix is check-1's second option for S4-22: R-0775 says the float check applies where the literal fills `Default` and `new`, and the check goes back to that.

### S4-26 (nit): S4-16's message and comment on "with no `sql`"

- **IDs:** R-0367.
- **File:** `crates/morm-macros/src/model_core.rs`, `parse_col`.
  - The S4-16 comment says a quoted literal is read "on the type the field's Rust type maps to when there's no `sql`".
  - The refusal for a quoted default on another `sql` says morm reads one on the listed types "or with no `sql`".
- **What's wrong:** since question 7, with no `sql` a quoted default that `Default` and `new` hold is read only if the field's type is one of morm's text types and maps to `text`, `citext`, `json`, `varchar` or `bpchar`. R-0367 now says so, but these two lines, outside the diff, don't.
  - For example, a `serde_json::Value` field on `sql = "jsonb"` is told quoted defaults work "with no `sql`". Without `sql` it's refused again, by `DefaultText` and by the inferred-cast assertion, and each of those errors gives the right reason.
  - So nothing the message says is false. It's incomplete.
- **Fix:** "or with no `sql`, on a field of morm's text types whose own column is one of the first five", and the comment to match.

## Cleanup

- **My scratch:** in this worktree's `.claude/scratch/`, removed after this file was pushed:
  - detached worktrees of `8b28c80` and `7d7861a`;
  - the probe crates, scripts and logs;
  - the target directories.
- **The servers:** the throwaway Postgres 18.6 and 17.11 ran under `~/.claude/scratch/s04c2`, because the worktree path is too long for a Unix socket. I stopped them and removed their data.
