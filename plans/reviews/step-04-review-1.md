# Step 04, review 1 (deep)

Draft in progress: findings so far; the full review replaces this.

PR #8, branch `step-04-model-core`, head `d398a2b`.

## Findings so far

- S4-1 (blocks): numeric literal defaults only reach Rust primitives; `default = "0"` on a `Decimal`-like type doesn't compile.
- S4-2 (blocks): `db_set`, `identity`, `generated`, `expr` and `deprecated` fields need `Default` even under `no_default`; `morm::Timestamp` has none.
- S4-3 (blocks): result column names aren't checked unique across `expr` columns.
- S4-4 (blocks, plan): choice 12's test-only `SqlType` block collides at step 05, not 13.
- S4-5 (blocks): wrappers (`OrDefault<Option<T>>`) are read as non-`Option`.
- S4-6 (blocks): `db_set` needs a loud README notice.
- S4-7: missing "use this when" lines.
- S4-8: R-0223's "only in `morm-mgr`" is untested.
