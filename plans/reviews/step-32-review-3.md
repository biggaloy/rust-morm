# Step 32, review 3 (fix round 2): PR #41

- **PR:** #41, branch `step-32-proof-files`, head `5c199f64`. Scope: `git diff 7e08324 origin/step-32-proof-files` (no merge of main in it). The last full review under "Review cap".
- **Read:** `reviews/step-32-review-2.md`, INDEX Decisions from "Step 32's review 1 choices" to "Step 32's fix round 2", `briefs/step-32-fix-2.md`, the PR body, the changed text in steps 31, 32, 33 and `manifest.json`, the README notices, the code and its tests. `plans/models/` not read.
- **Reviewer:** independent; I didn't write any of it.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 32 --code crates tests benches fuzz .github`, and plain | 1315 requirements, 348 obligations, 0 problems, both |
| `check_step_refs.py`, `budget.py`, `decisions_by_step.py` | 0 gaps; 0 over the cap; 483 Decisions, 0 gaps |
| CI on `5c199f64` | green, every job, both runs (53008735617, 53008744558) |
| Local, Postgres 15.20, 16.16, 17.11, 18.6 | the makemigrations suite (20 tests) passes on each; all of `morm-migrate` on 17.11; `morm-admin --features postgres-tests` on 18.6 |
| Merge with `origin/main` (`5d413eb4`) and PR #40 (`ffb7e93`) | no conflict; on the tree with both, the plan tools pass (499 Decisions), workspace clippy `-D warnings` is clean and `morm-migrate`'s unit tests pass |

On 15.20 and 16.16 I ran the whole `morm-migrate` suite too: everything passes but the TLS test, since my builds have no OpenSSL; CI ran it.

**Would the new tests catch each defect?** Yes. I broke the new code 14 ways, one at a time (rule state not restored, and neither restored nor compared; the snapshot finding nothing; statistics dropped twice; `can_lose` always false; the down's rows not compared; `ready` removed last; an old folder's name taken by a new one; no rename map in `by_size`; `)` read as any sign; any qualifier taken as Postgres's; each "way on" gone; "finished" not said). A test failed each time.

Probes: throwaway tests beside `tests/makemigrations.rs`, never committed, comparing `pg_dump --schema-only` before the up and after the down.

## Findings

### Blocking

**S32-33. blocks. R-0602, S32-26. `features.rs` `CallArgs`, `Call`. New in this round.** A foreign key to a model named `Timezone` is refused at the default `min_postgres`. Behaves wrongly, and misleads.

- *Evidence:* `#[morm::model] struct Timezone` and `#[col(fk = Timezone::id)]` on another model. The macro writes `FOREIGN KEY ("timezone") REFERENCES "timezone" ("id")`, and `feature_refusals(.., 15)` gives "Account.constraint __FK_account_timezone__ uses timezone() with one argument, which needs Postgres 17 ...: raise min_postgres, or don't use it". `makemigrations` then exits `2` for a key every version runs. Tables named `gamma`, or `random` with a two-column key, are hit the same way.
- *Why:* a quoted or bare name followed by `(` is a call, and a foreign key's target is one too. The message offers no way on; the only one is to give the target model a `schema`.
- *Fix:* a name after `REFERENCES`, qualified or not, isn't a call. Test it with the macro's own text for `timezone`.

**S32-34. blocks. R-0591, S32-21. `snapshot.rs`.** A schema's place in a publication is lost silently, and the migration is written as proven. Behaves wrongly, and misleads.

- *Evidence (all four servers):* `CREATE PUBLICATION p FOR TABLES IN SCHEMA s`, and models that no longer have a table in `s`. The up drops `s`, the down makes it again, and the dump lacks `ALTER PUBLICATION p ADD TABLES IN SCHEMA s`: `Written`, no refusal. After a rollback the schema's tables are no longer replicated, with no error. A hand-written `DROP SCHEMA` and `CREATE SCHEMA` is sealed as proven the same way.
- *Why:* the snapshot reads `pg_publication_rel` but not `pg_publication_namespace`. R-0591 says it reads every publication membership and schema.
- *Also:* a `REVOKE EXECUTE ... FROM PUBLIC` on an extension's function is lost when the up drops the extension and the down makes it again: `Written`, and `PUBLIC` may run it after a rollback. Neither the IR nor the snapshot reads an extension's members' grants.
- *Fix:* read `pg_publication_namespace`, and the grants on an extension's members that differ from `pg_init_privs`, and refuse by name (or restore). A test for each.

**S32-35. blocks. R-0600 (step 33) and `manifest.json`, S32-24.** Step 33 as now worded refuses every chain's first migration. Would behave wrongly when built.

- *What's wrong:* the read before an up is restricted to the parent's `objects`, "none for the first migration", and must match `schema_before`. But the first migration's `schema_before` is a fresh database's fingerprint, which holds the schema `public`, its grants and the extension `plpgsql`. Review 2's own recommendation had this mistake.
- *Evidence (all four servers):* a two-migration chain on a fresh database with two unmanaged tables. Restricted as R-0600 says, the first migration's `schema_before` doesn't match; its `schema_after`, and both of the second's (which drops a table), do.
- *Fix:* `makemigrations` writes the first migration's `schema_before` as the fingerprint of a schema with no objects, which is what the restricted read gives (checked). Say so in R-0595 and R-0600, and test the rule over a chain with a drop in it. The rest of the rule is right, and nothing in step 41 contradicts it.

**S32-36. blocks; needs the owner. R-0593, R-0587, `proof.rs`; README.** Ordinary model changes are refused because the proof's made-up rows break them, with no way on. Behaves wrongly, and misleads. **It predates this round** (`proof.rs` isn't in the diff, and `7e08324` refuses the dropped field the same way); reviews 1 and 2 missed it. Checking question 8's facts showed it.

- *Evidence (15.20 and 18.6, each exit `2`, nothing written, any loss and lint finding accepted):*
  - a model adds `CHECK (price >= 0)` to a table the chain has: "check constraint "c" of relation "item" is violated by some row". The row is the proof's own `-1.5`;
  - a model adds a `UNIQUE` on an existing `numeric(10,2)`: "could not create unique index "c" (Key (price)=(0.00) is duplicated.)";
  - a model drops a field that is `NOT NULL` with no default: "the down failed on scratch ...: column "name" ... contains null values".
- The hand-written route doesn't help: the same `CHECK` there fails the up, and as `NOT VALID` it meets question 8. So such a `CHECK` can't be added at all, short of a migration that also changes rows. Neither the messages nor the README say the rows are made up, or how to go on. For the dropped field, R-0576 (step 38) plans a `down_fill`; until then nothing says so.
- *Options for the owner, with question 8:* **(a, recommended)** a made-up row that a constraint the migration adds refuses is left out, in the proof's fill and its update, as one the old constraints refuse already is; and a table that loses a required column gets no rows, as `empty-table` does, until step 38's `down_fill`. The README says which rows are left out. **(b)** Keep the refusals, with messages and a loud README notice that say why and how to go on; there is no way on for the `CHECK` today.

### Nits

**S32-37. nit, but worth fixing with the above. R-0949, S32-22. `features.rs` `tokens`, `effect.rs`.** A losing statement can still be sealed `none`, on a table no synthetic row fits (with rows in it, the rows show the loss). Each way takes odd SQL, so I grade it a nit, though what it hides is a loss. On 15.20 and 18.6, a `DROP TABLE t; CREATE TABLE t (...)` in a down is hidden by:

- a `--` comment ended by a lone carriage return, which Postgres takes as its end and `tokens` doesn't (all four servers);
- a string continued on the next line after `E'...'`, which still takes backslash escapes;
- a dollar quote with a non-ASCII tag, `$é$ it's $é$`;
- an earlier step's `SET standard_conforming_strings = off`.

And an up with `ADD COLUMN b int DEFAULT calm()`, `calm()` being `STABLE` and calling a volatile function that deletes, is `none`: `effect.rs` says a function that isn't volatile can't write, and it can this way (it emptied the table on 18.6). *Fix:* the first three in `tokens`; take a `SET` of `standard_conforming_strings` as `lossy`; and count every function that isn't Postgres's own, or name the last case in "What isn't detected".

**S32-38. nit. R-0949.** A down that swaps two columns' names, or two tables', of the same type is sealed `none`: both hold the same made-up rows, so nothing shows it. No value is lost, but each ends under the other's name. `DROP IDENTITY` followed by `ADD GENERATED` in a down is `none` too, though the sequence starts again, while `DROP SEQUENCE` is `lossy`. The README's "What isn't detected" names neither.

**S32-39. nit. README, `snapshot.rs`, `attached.rs`.** The left-out column option isn't one "some server builds keep there for themselves" or an event trigger's. It's `pg_attver`, stock Postgres's own from 15.20 and 16.16 (`catalogs.sgml`: "Currently the only internal option is `pg_attver`", which "cannot be set via DDL"). Leaving it out is harmless.

**S32-40. nit. `features.rs`.** Two more false hits, on a column's name: `json_object(keys, value)` (runs on 15) and `json(format)`.

**S32-41. nit. Records.** The PR body's fix round 2 says "Open questions: None new", but question 8 is with the owner.

## Checked and right

- **S32-21:** review 2's cases come back or are refused by name. Also the same in a dump: two sequences on one column, a foreign key from a table that stays, another table access method, domain and enum columns, exclusion constraints, column lists and filters in a publication, and default privileges, or refused naming them. What the snapshot leaves out is otherwise harmless. No false refusal by the comparison on ordinary changes run as a plain `CREATEDB` role. Choice 40 hides nothing: when it doesn't run, the migration is refused anyway. Choice 44's refusals name the object and say how to go on.
- **S32-22:** review 2's cases are sealed `lossy`, and on a table with rows every loss I tried was too, S32-37's hidden drops among them. Swapped enum labels are refused.
- **S32-23:** the order is right, the test stops it before every change to the disk, the finishing run's own included, and a folder in the way is named.
- **S32-25, S32-27 to S32-32:** as the PR body says.
- **S32-26:** I compared the four servers' functions, casts, operators, operator classes and keywords. Every new function a model could use is in the table or the README's list, and `date_trunc` with a time zone is the only one whose volatility changed, so choice 47 is right. Choice 48's refusal says the way on.
- **Question 8's facts:** right for a `CHECK` (all four servers), and for 18's `NOT NULL ... NOT VALID`. A `NOT VALID` foreign key isn't refused. The proof updates all of a table's rows in one statement, so if constraint errors are only skipped there, one bad row means no row is updated and a broken trigger isn't seen: the rows should be left out, or updated one by one. S32-36 is the same problem with validated constraints.
- **Changed text:** `manifest.json` matches the step files.

## Ready to merge?

No. S32-33 to S32-36 block. S32-33, S32-34 and S32-36 make the library behave wrongly, and S32-35 would once step 33 is built; S32-33, S32-34 and S32-36 also mislead a user. None loses rows. This was the last full review, so they go to the owner: I recommend fixing all four now, with S32-37, and running a focused check. S32-36 needs the owner's choice, together with question 8. Question 7 is still open.
