# Step 56, review 1 (deep): PR #33 at `5abb9d8`

This is the independent review of step 56 (enums, domains and composite types in Rust): PR #33, branch `step-56-enum-types`, head `5abb9d8`. It covers the whole PR (`git diff origin/main...origin/step-56-enum-types`).

**Read on the PR branch:**
- `rules.md`
- `contracts.md`
- `steps/56-enum-types.md`
- its "Reads" list: `proofs.md` › 9 and › 13

**Read on `origin/main` (`30a6dce`, then `7640b25`):**
- INDEX's "Step 56 built (2026-12-24)"
- INDEX's "Step 56's questions (2026-12-24)"
- the PR body

`plans/models/` wasn't read or run. The owner's answers to the PR's two questions (1 (a) and 2) aren't re-decided here.

## Summary

**Blocks: 5 (S56-1 to S56-5).**

- **S56-1 behaves wrongly and misleads (R-0979, R-1056):** writing an `unknown` variant through morm's own statement path returns `Error::Postgres`, not `Error::Validation`. The tests show `Validation` only by calling the hidden `__private::pg_error` on a raw driver error.
- **S56-2 loses data (R-0961, R-1241):** a `Vec<u8>` field in a `PgComposite` compiles and is written as the integer array `{1,2,3}`. On a `bytea` attribute, which is what `Vec<u8>` maps to everywhere else in morm, Postgres stores the seven bytes of that text, with no error.
- **S56-3 behaves wrongly (R-1241):** a list of a `PgDomain` over another `PgDomain` is read as `"inner_domain"[]`. That is a non-built-in array OID, which the driver looks up, the failure EA exists to prevent.
- **S56-4 misleads users (docs):** the new derive docs were put in the middle of `#[model]`'s doc comment. All of `#[model]`'s documentation now belongs to `TextEnum`, and `#[model]` has none.
- **S56-5 misleads users (README notice, R-0979/R-1056):** the `unknown` notice doesn't say that serializing the fallback variant fails (choice 1). So a row read through the fallback can't be returned as JSON.

**Nits: 4 (S56-6 to S56-9),** for `plans/backlog.md`.

**Is PR #33 ready apart from the owner's answers?** No.
- S56-1 to S56-5 need the fix round.
- The branch no longer merges cleanly with `origin/main`. Step 08's merge (`2a29fac`) conflicts in `crates/morm-macros/src/lib.rs`, at the same doc block as S56-4. The fix round merges main first.

### Built as written and tested on real servers

- The four derives and their `SqlType` constants: cast, carrier, `CARRIES`, `READ_AS` and `READ_AS_LIST`. Checked line by line against R-1233, R-1241 and `contracts.md`.
- Labels:
  - matched as byte strings in one `match`, with no heap use on success;
  - the `was` arms come after every current label, so a current label wins (R-0980).
- T-0150's ten compile errors and T-0182's two, each naming the variant.
- The R-1233 compile errors naming the field (enum on another enum or `ltree`, domain on another domain, composite on another composite, `TextEnum` on `ltree`).
- The composite and array text forms against what Postgres 18.6 prints:
  - `("a,b",)`, `("",1)` and `("a\\b""c",2)`;
  - `(" x",3)`, a vertical tab, which `record_out` quotes and `record_in` reads back as written whether quoted or not;
  - `[2:3]={1,2}`, which the reader refuses loudly;
  - a nested composite with an array inside.
- The decoder's truncation and bad-input tests.
- T-0148's `{integer,text,text[]}` in `pg_prepared_statements`.
- The step's own integration tests, run locally: `cargo test -p morm-tests --test enum_types` gave `7 passed` on Postgres 17.11 and on 18.6. CI was green on 15 to 18 at `5abb9d8`.
- T-0142's result (a plain `String` binds to a text domain, and the domain's CHECK applies) is right as stated.

### Changes to earlier steps' code

These keep those steps' requirements:
- `pg_error` maps only `UnknownEnumValue` and `Validation`, so step 13's `OutOfRange` and `Decimal` paths in `read_error` are unchanged.
- The `READ_AS` change in `result_column` touches only the read cast. `CARRIES` and step 13's type-check rules are untouched, and no earlier test expectation changed.
- The domain-as-base comparison applies only to a field with no `sql`, and it's used only by the foreign-key check, not by the column's type in `ModelMeta`.
- The `TextEnum` CHECK is added beside the range and shape CHECKs.

### The agent's own choices

| Choice | Verdict |
|---|---|
| 1 | Sound, but the README notice must say what it costs (S56-5). |
| 2 | Sound, except `Vec<u8>` (S56-2). |
| 3 | Right in SQL. The `array_remove` form also covers NULLs safely with step 05's shape CHECK beside it. Its `Option` rule is applied to `Option<Vec<T>>` too (S56-6, nit). |
| 4 | Sound. Quoted part by part. A name with a capital matches only when quoted, which is right, since Postgres would fold an unquoted one. |
| 5 to 8 | Sound. |
| 9 | Sound (below). |

On choice 9: a text-form field sits on a built-in only when its `CARRIES` lists that built-in (S13-4). Those are all types tokio-postgres knows by OID, so no built-in reachable this way is looked up.

### Checks on the PR head

| Check | Result |
|---|---|
| `check_coverage.py --step 56 --code crates tests benches fuzz .github` | 1307 requirements, 342 test obligations, 0 problems |
| `check_coverage.py` (plain) | 0 problems |
| `check_step_refs.py` | 0 gaps |
| `budget.py` | 0 over the cap (step 41 at 179,953) |
| `decisions_by_step.py` | 0 gaps |
| CI (`ci`, push and pull_request) on `5abb9d8` | green |

The PR touches no plan files, so merging main changes nothing here.

## Findings

### S56-1 (blocks): writing an `unknown` variant through morm returns `Error::Postgres`

- **IDs:** R-0979, R-1056, T-0149, T-0181
- **Files:** `crates/morm/src/hold.rs` (`Pooled`'s `run` and `failed`); `tests/tests/enum_types.rs:701-708` and `:841-845`
- **Would it make the library behave wrongly, lose data or mislead?** It behaves wrongly, and it misleads: the README notice and the derive docs promise `Error::Validation`.

**What's wrong.** R-0979 and R-1056 say writing the `unknown` variant "returns `Error::Validation`". The encoder does return a boxed `Error::Validation`. But only the row readers and `__private::pg_error` unwrap it. Morm's own statement path doesn't:
1. `hold.rs` `run` sends the parameters through `query_typed_raw`.
2. The encode error comes back as `Failure::Postgres`.
3. `failed` turns any error that doesn't end the session into `Error::Postgres(Box::new(e))`.

`Conn::run` on a held connection is the only `Conn::run` built so far, and every public call builds on it.

The tests only show `Validation` after handing a raw tokio-postgres error to the hidden helper:
- `assert!(matches!(morm::__private::pg_error(e), Error::Validation(_)))`
- the same at line 845

So T-0149's and T-0181's "refuses to write" / "writing that variant returns `Error::Validation`" isn't proven through morm.

**Evidence.** I added a test locally, not committed, to `tests/tests/hold.rs`:
1. It derives a `PgEnum` with `#[pg_enum(unknown)] Other`.
2. It runs `held.run(Query { text: "SELECT ($1::text)", params: &(Free(&RvKind::Other),), .. }, Rows(..))` on `db.hold()`.
3. On Postgres 18.6 it printed `REVIEW56 RESULT: Postgres`, meaning `Err(Error::Postgres(_))`.

**Recommended fix.**
- Map a statement's non-session-ending error through `__private::pg_error`, or through `pg_types::own_error`, wherever a driver error becomes `Error::Postgres` on the statement path, starting with `hold.rs` `failed`.
- Say in `contracts.md`, beside `Conn::run`, that every implementation (steps 14, 17, 21 and 26) does the same. Those steps' files then pick it up as a Reads/contract change, as `rules.md` "Changing the plan" says.
- Change T-0149's and T-0181's write checks to go through `Conn::run` on a held connection, asserting `Error::Validation`.

### S56-2 (blocks): a `Vec<u8>` composite field is written as an integer array, and `bytea` stores that text

- **IDs:** R-0961, R-1241 (choice 2)
- **Files:** `crates/morm/src/pg_types.rs` (`text_display!` includes `u8`; `impl<T: TextValue> TextValue for Vec<T>`); README "Enums, domains and composites"; `PgComposite`'s docs in `crates/morm-macros/src/lib.rs`
- **Would it make the library behave wrongly, lose data or mislead?** It loses data: the write stores different bytes with no error. The read then fails, but only after the value is gone.

**What's wrong.** `u8` has a `TextValue`, so `Vec<u8>` gets the generic array one, and a composite field `data: Vec<u8>` compiles. Everywhere else in morm `Vec<u8>` is `bytea` (S13-8), so that's the attribute a user gives it. A composite field has no type check against its attribute (no OID is read), so nothing catches the mismatch.

**Evidence.**
- With the derive on the PR head, locally: `Blob { data: vec![1, 2, 3], n: 1 }` encodes as `("{1,2,3}",1)`.
- On Postgres 18.6, with `CREATE TYPE blob AS (data bytea, n int)`:
  - `SELECT ('("{1,2,3}",1)'::text::blob).data` gives `\x7b312c322c337d`, the bytes of the text `{1,2,3}`, with no error.
  - Reading it back, `Vec<u8>::read_text("\\x7b…")` fails with "an array that doesn't start with {".
- The README and the derive docs list "an integer … or a `Vec` of one" as supported.

**Recommended fix.**
- Make a `Vec<u8>` composite field a compile error naming `bytea`. The simplest way is to drop `u8` from `TextValue`: a `u8` attribute is rare, and `smallint` holds it as `i16`.
- Alternatively, give the composite a real `bytea` text form, the `\x..` hex Postgres prints. That can't sit beside the generic `Vec<T>` impl on stable Rust, so it needs a wrapper type, which is a design choice for the owner.
- Either way, the README and docs line lists what a composite field can't be.
- Add a trybuild case.

### S56-3 (blocks): a list of a domain over a domain is read as the inner domain's array

- **IDs:** R-1241, T-0301
- **File:** `crates/morm-macros/src/pg_types.rs:738-743` (`READ_AS_LIST` in `domain`)
- **Would it make the library behave wrongly, lose data or mislead?** It behaves wrongly.
  - Behind PgBouncer with no prepared statements, it is the `26000` failure of EE2.
  - Even directly, the driver sees an array of a domain, not of `int4`, so the base type's decoder doesn't accept the elements.

**What's wrong.** The code is `READ_AS_LIST = if inner.READ_AS.is_empty() { inner.CAST_LIST } else { inner.READ_AS_LIST }`. For `struct SmallPos(pub PosInt)` over `CREATE DOMAIN smallpos AS posint`, that gives `PosInt::CAST_LIST`, which is `"posint"[]`, not the base type's array that R-1241 requires ("for a list of a `PgDomain` over a built-in type its base type's array"). The derive compiles over any inner `SqlType`, a `PgDomain` included.

**Evidence.**
- Locally on the PR head: `<SmallPos as SqlType>::READ_AS_LIST` and `<Vec<SmallPos> as SqlType>::READ_AS` are both `"posint"[]`.
- On 18.6:
  - `pg_typeof(a::"posint"[])` is `posint[]`, OID 16390 (`_posint`), where `a::int4[]` is `integer[]`.
  - A scalar `smallpos` comes back as `int4`, as proof 13 says for any domain.

**Recommended fix.**
- Take the inner type's list read cast when it has one, else its list cast: `if inner.READ_AS_LIST.is_empty() { inner.CAST_LIST } else { inner.READ_AS_LIST }`. That gives:
  - `int4[]` for a domain over `PosInt` or over `i32`;
  - `text[]` for a domain over an enum, a composite, `String` or a `TextEnum`.
- Add a domain over a domain to T-0301's column-list test.
- Add a round trip of its list to T-0141.

### S56-4 (blocks): `#[model]`'s documentation now belongs to `TextEnum`

- **IDs:** R-0187 (docs), and every `#[model]` doc line from earlier steps
- **File:** `crates/morm-macros/src/lib.rs:159-252`
- **Would it make the library behave wrongly, lose data or mislead?** It misleads users.
  - `morm::model`'s docs point at `morm-macros`, where `model` has none.
  - The **Deserialize** warning ("for trusted data only … never for a request body") is now under `TextEnum`.

**What's wrong.** The four derives were inserted between `#[model]`'s doc comment (it starts at line 29, "Makes a plain struct a model") and `pub fn model`. A `///` block attaches to the next item, so:
- `derive_text_enum`'s rustdoc is the whole `#[model]` text: options, bases, Deserialize, views. Then come the `TextEnum` paragraphs.
- `#[proc_macro_attribute] pub fn model` at line 254 now has no doc comment.

**Evidence.**
- `sed -n 150,185p crates/morm-macros/src/lib.rs` shows the view paragraph running straight into "Maps a Rust enum to `text` with a CHECK constraint", followed by `#[proc_macro_derive(TextEnum…)]`.
- Line 254 is `#[proc_macro_attribute]` directly under the composite derive.

**Recommended fix.**
- Move the four derives (docs and functions) below `pub fn model`, or above line 29, so `#[model]`'s doc block sits directly on `pub fn model` again.
- When merging main, keep step 08's **Groups** paragraph inside `#[model]`'s block. It lands at this same spot and is where the merge conflicts.

### S56-5 (blocks): the `unknown` notice leaves out that the fallback can't be serialized

- **IDs:** R-0979, R-1056 (README notice; choice 1)
- **Files:** `README.md` (the `#[pg_enum(unknown)]` / `#[text_enum(unknown)]` notice); `crates/morm-macros/src/pg_types.rs:654-666`
- **Would it make the library behave wrongly, lose data or mislead?** It misleads users. The notice is the one place a user learns what the fallback costs, and the main use it names (a rolling deploy) is exactly when an API serves such rows.

**What's wrong.** Choice 1 makes a derived enum's `Serialize` an error for the `unknown` variant ("`X`'s `unknown` variant has no label"). Every model derives `Serialize` (a view too). So a row read through the fallback can't be returned as JSON: the response's serialization fails. The notice's "What you give up" names only that the value is lost and that writing the variant is `Error::Validation`.

**Recommended fix.**
- Add the serialization failure to "What you give up", and "How to proceed" (map the variant before serializing, or return a view without the field).
- Say step 23, which owns JSON formats, may change it.
- If the owner would rather the fallback serialize as something (such as `null` or a fixed string), that's a question for them. Recommendation: keep the error and state it, since anything else invents a value.

### S56-6 (nit): `Option<Vec<T>>` of a `TextEnum` gets the `array_remove` CHECK

- **IDs:** R-1055 (choice 3)
- **File:** `crates/morm/src/pg_types.rs:116-126`

`impl TextEnumCheck for Option<T>` sets `OPTION = true` whatever `T` is. So `Option<Vec<Status>>`, whose elements can't be `NULL`, gets `array_remove("c"::text[], NULL) <@ …`, where choice 3 says that form is for "a list of `Option`s".
- **Harmless:** step 05's shape CHECK still refuses a `NULL` element.
- **But** the CHECK text morm will build and compare differs from the rule the PR body states.

**Fix:** `OPTION = T::OPTION || !T::LIST` on `Option<T>`, plus a case in `a_text_enum_field_gets_its_check_in_the_metadata`. Or correct the PR body's choice 3.

### S56-7 (nit): bad composite text and the fallback's write error name no field

- **IDs:** R-1241, R-0979
- **Files:** `crates/morm/src/pg_types.rs` (`BadText`, `unwritable`); `crates/morm/src/decode.rs` `read_error`

Both are loud, and neither requirement asks for a field:
- A malformed composite or array read through a model is `Error::Postgres`, "error deserializing column N: a composite with fewer fields than its type". It names neither the field nor the type.
- Writing the `unknown` variant gives a `FieldError` with `field: None`.

**Fix:** `read_error` has the column's name. Mapping `BadText` to an error naming it needs a variant or a wider meaning for an existing one, which is a contract change to raise with the owner if wanted. The PR body and README needn't change.

### S56-8 (nit): a domain's refused-carrier message says "sent only as text"

- **File:** `crates/morm/src/pg_types.rs:77-79`, used by `common` for `PgDomain`

`refused_carrier` always says "a {what} is sent only as text". `PgDomain`'s `to_sql_checked` uses it too, so `PosInt` on `varchar` says "a PosInt is sent only as text", though it's sent as `int4`.

**Fix:** pass the expected carrier, or use a domain-specific message.

### S56-9 (nit): a composite with no fields derives but can't be read; a raw-identifier field serializes as `r#name`

- **File:** `crates/morm-macros/src/pg_types.rs` (`composite`)

`#[derive(PgComposite)] struct E {}` compiles and writes `()`, which Postgres 18.6 accepts and prints for `CREATE TYPE empty0 AS ()`. But `read_record` with no field calls ends with `finish` refusing "a composite with more fields than its type", so every read fails.

Separately, `keys` uses `Ident::to_string`, so a field `r#type` serializes under the key `r#type`.

**Fix:**
- Refuse a field-less struct at compile time, or read `()` as zero fields.
- Strip `r#` from the serialized key.

## Merging

`git merge-tree --write-tree origin/main origin/step-56-enum-types` (main at `7640b25`, after step 08's merge `2a29fac`) conflicts in `crates/morm-macros/src/lib.rs`. Step 08's **Groups** paragraph and step 56's derives are inserted at the same place in `#[model]`'s doc block. `README.md`, `model_core.rs` and `crates/morm/src/lib.rs` merge automatically. The fix round merges main first and resolves it as S56-4 says.

## What couldn't be run

- PgBouncer wasn't run. S56-3's pooler failure follows from proof 13's EE2 table and the OID shown above, not from a new pooler run.
- Postgres 15 and 16 weren't run locally. CI ran them green at `5abb9d8`.
