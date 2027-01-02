# PR #50, check 2: the README notice on composites changed by hand

Head `0ee83569`. Outside `plans/`, only `README.md` differs from `1abb0dc6`: no code changed. CI is green on both runs (53321602300 and 53321596456).

**Not ready to merge: 2 sentences of the notice block.** Both are wrong in a way that makes a reader feel safe when they aren't. They're text only. The block to copy, and everything else I tried, is right.

**P50-8 is my mistake.** `pr-50-check.md` said that Postgres 15 and 16 refuse and 17 and 18 return wrong values, and the notice and the PR body repeat it. The line runs between minor releases, not major ones. I had only tested 15.20, 16.16, 17.11 and 18.6.

## Blocks

### P50-8. "On Postgres 17 and 18" is wrong: it depends on the minor release

**It misleads a user:** someone on 15.19 or 16.15 reads that they'd get an error, and gets wrong values, which a write stores.

The refusal, `22P07`, came with the releases of 2026-11-12, as the fix for CVE-2026-6460. I built the releases on both sides and ran the same script on each:

| Cached `ROW(7)::pair` after `float8` becomes `int8` | |
|---|---|
| 15.19, 16.15, 17.11, 18.6 | **4619567317775286272, no error**, and a write stores it |
| 15.20, 16.16, 17.12, 18.7 | `22P07` |

**Fix:** say "or, **before 15.20, 16.16, 17.12 and 18.7, return a wrong value with no error**", and add to "What to do" that upgrading to one of those turns most of the wrong values into errors (not P50-9's). The PR body's table and the INDEX entry need the same correction.

### P50-9. "Adding or dropping an attribute gives no wrong value" isn't true of doing both

**It misleads a user:** this is the other way to change an attribute's type by hand, and the notice calls it harmless.

After `ALTER TYPE pair DROP ATTRIBUTE v, ADD ATTRIBUTE v int8`, the cached `(ROW(7)::pair)::text` returns `()`, a null where 7 belongs, with no error. A fresh run returns `(7)`. **All eight releases do this, the newest included.** With the reset it's right on all eight.

**Fix:** "Only adding, or only dropping, an attribute gives no wrong value .. Dropping one and adding another in its place does, a null, on every version: end that with the reset too." Simpler still: end every change to a composite with the reset.

## Nit

- **P50-10. A table's row type has the same problem.** After `ALTER TABLE t ALTER v TYPE int8`, a cached `(ROW(7)::t)::text` is wrong, or refused, on the same releases as in P50-8. "It concerns composites no column uses" leaves that out. Add: "and a table's own row type, `ROW(..)::some_table`, after an `ALTER TABLE` by hand". The reset cures it too.

## The other claims

I ran these on all eight releases unless it says otherwise.

| Claim | |
|---|---|
| "It concerns composites no column uses" | True for `ALTER TYPE`. A column of the type is refused, as is one of its array, of a domain over it, or of a composite holding it, and so are a materialized view and a typed table (on 15.19, 15.20, 17.12 and 18.7). |
| A `tx` step "already ends this way", and `no-tx`, `batch` and data hooks don't | True to the plan: R-1248 for the first three, and R-0044, which runs a hook as a `no-tx` step. It isn't built yet, so I could only read it. |
| "Statements are right from then on" | True. The reset run later, on its own, put every case right. A transaction that was already open gave the right value during and after the change. |
| "They leave nothing behind" | True: no `###` operator is left. |
| `public` needs the database's owner, so name another schema | True on 18.6: a plain role was refused in `public` and could use a schema of its own. |
| "A write stores that wrong value" | True on the older four. |
| "morm doesn't run the statement again" | True on 15.20, 16.16, 17.11 and 18.6, through morm: straight to Postgres, 30 of 30 runs in a row failed or were wrong. |
| A plpgsql function does the same with the caches off | True, through morm on those four, for one that writes `ROW(7)::pair`. One that fills a declared variable of the type is right without the reset. |

Apart from P50-8 to P50-10, the notice is clear to someone who hasn't read the plan.

**The block works as printed,** `public.###` and the comment included. I took it from the README by script, changing only the type's name, and ran it on 15.20, 16.16, 17.11 and 18.6: straight to Postgres, through PgBouncer 1.20.1, and through 1.26.1 with the caches on, off, and with `max_prepared_statements = 0`. All 30 runs afterwards were right for each of seven statements, the function and a write included, with morm's cache and without.

## Checks

- **PR body, P50-7:** the wider facts and the owner's answer are there. Its table has P50-8's mistake.
- **Plan checkers:** no problems on this head, and nothing over budget.
- **Merge with `main`:** clean at the time of writing.
