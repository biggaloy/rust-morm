# Step 05, focused check 6 (fix 5)

PR #14, branch `step-05-model-types`, head `f1eb18d`; check 4's head `fc05530`; `origin/main` at `9a98a10` when this was written. This is a focused check under "Review cap" in `coordinator-briefs.md`, not a review. Scope: `git diff fc05530 origin/step-05-model-types` (three fix commits: `03850ab`, `f49f0ec`, `f1eb18d`). I read `reviews/step-05-check-4.md`, INDEX Decisions "Step 05's check 4 choice", `briefs/step-05-fix-5.md`, R-0201 on the branch and the PR body's "Fix round 5" section. I didn't read or run `plans/models/`.

## Verdict

S5-20 and S5-21 are closed as the owner chose (option a). A `Vec<u8>` or `Option<Vec<u8>>`, written directly or through a type alias, now compiles only on `bytea` in a spelling `is_bytea` reads, or on an integer array the integer rules read. Every other `sql` is a compile error naming the field. On Postgres 18.6 and 17.11, every form I could find that compiles reads `{1,2}` or `\x0102`, and `{}` or `''`, back. Each integer array gets its range and shape CHECKs, which refuse exactly what morm refuses to read. The only form that read correctly before fix 3 and is now refused is a domain over `bytea`, and its error says why.

Nothing blocks. One nit inside the scope (S5-22). One pre-existing problem outside fix 5 (S5-23) that would mislead a user, so it shouldn't be queued quietly.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S5-22 | nit | R-0201 (code) | A `Vec<u8>` on `uuid[]` is refused, but the message says to use `u128`, not `int2[]` or `bytea` as R-0201 now says |
| S5-23 | nit for PR #14 (outside fix 5; misleads a user, so goes to the owner) | R-0186 (code, step 04's nullability) | An `Option` behind a type alias, such as `type OptBytes = Option<Vec<u8>>`, gets a `NOT NULL` column |

PR #14 is ready to merge.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 05 --code crates tests benches fuzz .github` | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py --code crates tests benches fuzz .github`, and plain | 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap |
| `decisions_by_step.py` | PR head: 233 Decisions, 742 bindings, 0 gaps, committed file unchanged. Trial merge with `origin/main` `9a98a10` (tree `a1fe37e`, nothing pushed): 239, 749, 0 gaps, file unchanged; coverage, step refs and budget also clean there |
| CI on `f1eb18d` | 36/36 green (push run 50023825733, pull_request run 50023840321) |
| Merge with `origin/main` | Clean (`git merge-tree --write-tree`) |
| Local, rustc stable | `cargo test -p morm -p morm-macros -p morm-core`: 53, 31, 47, 3 passed |
| Local Postgres | `cargo test -p morm-tests --test model_types` on throwaway 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17/bin`): 6 passed on each |
| Probe | A throwaway test file in `tests/tests/`, built with `--cfg morm_mgr`, never committed and deleted afterwards. 19 one-field models; for each, it built the table from the model's own `__MORM_META` (type, `NOT NULL`, constraints) plus a copy with no CHECKs, inserted values into both and read the copy with `from_row`. The output was the same on 18.6 and 17.11. A second throwaway file collected compile errors for 12 more forms |

## S5-20 and S5-21: closed as chosen

**What compiles and reads.** The probe's `Vec<u8>`, `Option<Vec<u8>>` and alias fields on `bytea /* c */`, `pg_catalog . "bytea"`, `"pg_catalog"."bytea"`, `bytea` and no `sql` each got no CHECK, and read `\x0102` as `[1, 2]` and `''` as `[]`. The fields on `int2[][]`, `integer ARRAY[3]`, `decimal[]`, `"int2"[]`, `pg_catalog.int8[]`, `numeric(1000)[]`, `int2[3]`, `int4 array`, `smallint[] /* c */`, `dec(5,0)[]`, `numeric(3, 0) ARRAY`, `BIGINT[]`, `"numeric"[]` and `pg_catalog."numeric"(3)[]` each got `CHECK (0 <= ALL ("v") AND 255 >= ALL ("v"))` (plus `"v" = "v"::numeric(1000,0)[]` on unbounded numeric) and the shape CHECK. On each one:

- `{1,2}`, `{}` and `[0:1]={1,2}` went in and read back.
- `{300}` and `{-1}` were refused by `_range__`. On the copy with no CHECKs, morm refused them with `OutOfRange` naming `v`.
- `{1,NULL}` and `{{1},{2}}` were refused by `_shape__`, and morm refused them on read.

The PR's `a_byte_list_reads_back_on_each_form_it_compiles_on` covers ten of these forms, and the `NULL` case on its two `Option` columns.

**What is refused.** `fit` returns `BytesNotBytea` for any `Kind::Bytes` whose column the integer rules read as `IntColumn::Other` and whose `bytea` flag is false. The flag comes from `is_bytea` when there is an `sql`, and from `own_column` (true for `Kind::Bytes`) when there isn't. The trybuild case checks `_int2`, `_int4` (as `Option<Vec<u8>>`), `text`, `jsonb` (through `type Bytes = Vec<u8>`), a domain and `"BYTEA"`, each with the new message naming the field and saying to write `int2[]` or `bytea`. The probe also got that message for `bytea[]`, `text[]` (through an `Option` alias), `_numeric`, `int2vector`, `oid[]` and `public.bytea_dom`. `int2` gets `BytesOnScalar` ("Write `bytea`, or an array such as `int2[]`"). `numeric(2)[]` and `numeric(10,2)[]` get the integer rules' narrower-column and fraction errors, as R-0201's widen and scale sentences say. `uuid[]` gets the wrong advice (S5-22).

**Forms that read before fix 3.** Before fix 3, a `Vec<u8>` on an `sql` the integer rules read as `Other` got the `bytea` decoder, so it read only from a column the server describes as `bytea`. That is `bytea` in Postgres's spellings, still accepted, and a domain over `bytea`, now refused. The domain's message says why: "an `sql` naming a domain doesn't say what the domain is over". The fix brief allowed exactly this when step 05 can't tell a domain from its `sql` text, and it can't. Integer arrays read before and still do. `_int2`, `_int4`, `_numeric` and other names read no row before (check 4), so refusing them loses nothing.

## Choices 27 to 29

- **27 (a flag in `SqlColumn`, not an error from the macro):** sound. `fit` sees the field's type through `Probe`, so the alias in the trybuild case (`on_jsonb: Bytes`) and the probe's `Option` alias on `text[]` are caught. The macro alone couldn't do that. `own_column` sets the flag only for `Kind::Bytes`, and nothing else reads it.
- **28 (`numeric[]` counts):** sound. The integer rules already read `numeric` for `u8` lists (range CHECK, and the whole-number CHECK on unbounded numeric). On `numeric(p)[]`, Postgres rounds `{1.5}` to `{2}` on insert, which is how R-0202 already treats a scalar integer type on `numeric(p)`, not something fix 5 adds.
- **29 (hand-made table in the read test):** sound. The CHECK texts are pinned in `model_types_tests.rs` (`small` on `int2[]`, and none on `raw`, `maybe_raw`, `pg_catalog."bytea"`). The probe built every form's table from its own metadata on both servers without error.

**R-0201 against the code:** it says what the code does: `bytea` in any spelling with no shape CHECK, an integer array with range and shape CHECKs, `_int2` and a domain refused, and a single integer column refused. The one gap is the message for `uuid[]` (S5-22). `manifest.json`'s `text` and `block` match the step file. `coverage.md` needs no change, since R-0201's opening words are unchanged.

## S5-22 (nit): `Vec<u8>` on `uuid[]` is told to use `u128`

`int_column("uuid[]")` gives `(IntColumn::Uuid, true)`. For `Kind::Bytes`, `fit` then checks `u8`'s `on_uuid` and returns `NotOnUuid`. The message is: "`a_uuid` sits on `uuid`, which only `u128` and `NonZeroU128` may ... Use `u128`, or an integer column, or `numeric`". The field is a `Vec<u8>` on `uuid[]`. `u128` there would fail again with the scalar-on-list error. R-0201 now says every other `sql` gets a message "saying to write `int2[]` or `bytea`".

This predates fix 5 (the `Uuid` arm wasn't touched). Nothing compiles that shouldn't, and the user gets a second, clear error after following the advice, so it's a nit. **Fix:** in `fit`'s `Kind::Bytes` arm, send `IntColumn::Uuid` to `BytesNotBytea` (or `BytesOnScalar` when it's not a list), and add `uuid[]` to the trybuild case.

## S5-23: an `Option` behind a type alias gets `NOT NULL` (outside fix 5)

The brief asked about `Option` through an alias, so I looked at what the metadata says for one. The fit check handles it (above), but nullability doesn't. Probe model `N1`, on this head:

| Field | Type | `sql_type` | `nullable` |
|---|---|---|---|
| `direct` | `Option<Vec<u8>>` | `bytea` | true |
| `via` | `OptBytes` (`= Option<Vec<u8>>`) | `bytea` | **false** |
| `direct_i` | `Option<i32>` | `int4` | true |
| `via_i` | `OptI` (`= Option<i32>`) | `int4` | **false** |

So `#[model]` decides nullability from how the field's type is written, while R-0186 says "`Option<T>` → nullable". A table built from this metadata refuses `None` from the field with 23502. Reading a `NULL` (on a column made outside morm) still gives `None`, since decoding uses the real type. In the probe, the alias fields' tables were all built `NOT NULL`.

It isn't fix 5's change (nullability is step 04's `model_core`) and it isn't on the backlog. Nothing is read wrong and nothing is lost, but an `Option` field that can't store `None` misleads a user. Under "Review cap" item 5 it shouldn't be queued quietly. For PR #14 I grade it a nit, because it's outside this focused check and doesn't come from fix 5. It goes to the owner with options:

- **(a)** Make nullability follow the type, not its spelling: emit `nullable` from a const probe of the field's type (as `Probe::KIND` already does for `fit`), so an alias of `Option` is nullable. Recommended: it matches R-0186 as written, and the probe machinery is there.
- **(b)** Refuse an alias the macro can't see through where nullability matters, with a compile error saying to write `Option<...>` directly.
- **(c)** Document it with a loud README notice and queue it.

## Cleanup

The throwaway Postgres 18.6 and 17.11 servers under the worktree's `.claude/scratch/` (sockets under `~/.claude/scratch/s5c6`) were stopped after the probe. The probe test files were deleted and never committed. The trial merge was tree-only (`git merge-tree`), and nothing was pushed to the PR branch.
