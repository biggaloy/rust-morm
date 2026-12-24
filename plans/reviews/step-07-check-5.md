# Step 07, focused check 5 (fix 4)

PR #30, branch `step-07-views`, head `6fe5b27`. Scope: `git diff 6afd174 origin/step-07-views` (`plans/plan-approved/steps/17-inserts.md` and `plans/plan-approved/tools/manifest.json`, R-1301 and T-0337 only), against check 4's S7-12 and INDEX Decisions "Step 07's check 4 choice". Checked 2026-12-24.

S7-12 is fixed as decided. Nothing blocks. One nit (S7-13).

## Checks

- `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain: 1307 requirements, 342 test obligations, 0 problems. `check_step_refs.py`: 0 gaps. `budget.py`: 60 steps, 0 over the cap. `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- CI on `6fe5b27`: both runs (push and pull_request) green.
- Merging: GitHub reports PR #30 `MERGEABLE`, `CLEAN`. `git merge-tree` of `origin/main` (`4a5498c`) with `step-07-views` merges cleanly. It also merges cleanly on top of `origin/main` merged with PR #29's head `98cd85d`, so either PR can go first.
- No code changed: `git diff 6afd174 origin/step-07-views` touches only the two plan files. Nothing under `crates`, `tests`, `benches`, `fuzz`, `.github` or the README.

## R-1301

The new "Strict parsing" sentences say what choice 26 needs:

- `OrDefault<T>` is an `ExactShape` over every `ExactShape` `T`, so `Body::<OrDefault<T>>` takes PR #30's inherent `SEED` (an `ExactSeed`), never `PlainBody`'s. It parses through `T`'s strict path and wraps the result as `Set(v)`. That maps directly onto PR #30's trait: `Via = T::Via`, `from_via` giving `OrDefault::Set(T::from_via(v))`. `ExactShape` and `OrDefault` are both in `morm::values`, so step 17 can add the impl with no orphan problem. Because the impl is generic, `OrDefault<Option<Decimal>>`, `Option<OrDefault<..>>` and every `Vec` or `Range` nesting are strict too.
- It names all three places: an `input` view, a model's `Deserialize` and a `#[morm::columns]` set's `Deserialize`, "flattened into a model or view or not". A `patch` view's own `OrDefault<T>` field is `Patch<T>`, which already parses through `Body::<T>`. A flattened set in a `patch` view parses through the set's `Deserialize`, which this text covers.
- It fits the guard. An `OrDefault` around a `Decimal` shape never reaches `PlainSeed`, so the guard's "this is a morm bug" refusal can't fire for it. An `OrDefault` around a type with no `Decimal` (`OrDefault<i64>`, `OrDefault<Option<String>>`) isn't an `ExactShape`. It keeps `PlainBody`'s seed, and the guard returns `false` for it.
- It fits the missing-key rules already in R-1301. The seed runs only when the key is present. A missing key is still `OrDefault::Default`, done by the model's, set's or view's own visitor.
- It's consistent with the rest of R-1301. `null` into `OrDefault<Option<Decimal>>` is `Set(None)` through `Option<ExactDecimal>`. A float is refused, a string is read exactly and an integer is taken, as for `Decimal`. The round-trip promise ("a model or set with one reads back what it wrote") holds, because `Serialize` writes a `Decimal` as a string.
- It's clear enough to build. A step 17 session reads its own step file, which names the trait, the seed and the wrapping. PR #30's code documents both.

## T-0337

- **Every place has a `Decimal` field:** with the `decimal` feature, a model with `deserialize` has an `OrDefault<Decimal>` field and flattens a set with an `OrDefault<Option<Decimal>>` field. An `input` view lists both: the model's field, and the flattened set, which under R-1307 is listed whole.
- **Every place is tested for each behaviour:** each of them refuses the float `12345678901234567.89`, reads it exactly when it's sent as a string and takes an integer.
- **The round trip:** the model is written and read back with `Set(v)`, `Set(None)` on the set's field and `OrDefault::Default`, and comes back unchanged.
- **Placement of the two shapes:** the model's own field is only `OrDefault<Decimal>`, and the set's field is only `OrDefault<Option<Decimal>>`. The `input` view has both. This is the layout S7-12 recommended ("one of them in a flattened set") and the INDEX entry records. Both shapes go through the one generic impl, so I don't raise it.
- **`manifest.json`:** R-1301's `block` is the step file's line byte for byte. Its `text` is that line with the ID removed. T-0337's `text` is the table row's last cell byte for byte. I checked these with a script against the PR head.

## Findings

### S7-13 (nit): contracts.md's `OrDefault` comment doesn't mention strict parsing

- **IDs:** R-1301.
- **File:** `plans/plan-approved/contracts.md`, the comment above `pub enum OrDefault<T>`.
- **What's wrong:** the comment lists what step 17 gives `OrDefault` ("FromSql …, Serialize and Deserialize; … a missing key as Default … (R-1301)"). It doesn't say that step 17 also implements step 07's hidden `ExactShape` for it. `Body`, `ExactShape` and `ExactSeed` aren't recorded in contracts.md at all. That gap is older than fix 4, but fix 4 is the first change that makes another step build on them.
- **Would it:** make the library behave wrongly, lose data or mislead a user? No. Step 17 builds from R-1301, which says it plainly. The comment points to R-1301 and nothing in it contradicts strict parsing. This only affects the records.
- **Fix:** add "strict whenever T is: an ExactShape over every ExactShape T (step 07's Body)" to the comment. Optionally, add one line recording `Body`/`ExactShape` as step 07's hidden parse path. Queue it in `plans/backlog.md`.

## Is PR #30 ready to merge?

Yes. S7-12 is fixed as decided and nothing blocks. CI is green on `6fe5b27` (both runs). Every checker is clean. No code changed. The PR merges cleanly with `origin/main`, whether PR #29 merges before it or after.
