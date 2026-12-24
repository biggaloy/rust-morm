# Step 08, review 2 (check)

PR #31, branch `step-08-groups`, head `7bca89d`, against origin/main `8d7a58a`. Scope: the changes since review 1's head, `git diff 0aa01ff 7847a80` (the fix round's own commits; `7bca89d` only merges origin/main `f30f70a`, step 28, cleanly), read against `rules.md`, `contracts.md`, `steps/08-groups.md`, proof 3, `plans/reviews/step-08-review-1.md`, INDEX Decisions "Step 08 built" to "Step 08's review 1 choices", `plans/briefs/step-08-fix-1.md` and the PR body. Step 26's R-0276, R-0281 and R-0289 and step 41's and step 14's "Reads" lists were read where the fix touches them. `plans/models/` was not read. Settled owner decisions and the queued nits S8-8 to S8-10 are not raised again.

## Summary

Every blocking finding of review 1 is fixed as decided. No mask can grant a field its groups don't cover, and nothing in the fix lets one app's groups or masks act on another app's models: every new path (`with`, `From`, `|`, the hidden `__with_global`) needs `M::Global: TakesGlobal<K>`, which `groups!` implements only for its own `Mask` and for `()` (probes below). Choice 13 can't grant access: a `()` `Global` has no bits, and a model with one has no field guarded by a global group, since naming one makes `Global` the app's mask.

Two things block, both small. The text added for S8-2 says a global group taken on a model whose `Global` is `()` matches `from_names`, which is false for a model with no groups at all, and the README says it two lines above a notice saying the opposite (S8-11, wording). The new `|` forms have no test that another app's group or mask is refused on them (S8-12, tests).

## Review 1's findings

| Finding | Decided | Fixed? | Evidence |
|---|---|---|---|
| S8-1 | (a) | Yes | `global_bit` on a model with no groups matches `sudo` only; `UnknownGroup` carries `ungrouped` and its message names the model and points at the app's `Mask::from_names`; loud README notice with when it's right, what you give up, how to proceed. Test `sudo_converts_on_every_model`. |
| S8-2 | (b) | Yes | `__private::TakesGlobal<K>`; `impl<M: Model, K: MaskBits> From<GlobalGroup<K>> for Mask<M> where M::Global: TakesGlobal<K>`; `Mask<Order>` stays 8 bytes. Test `a_scoped_only_model_takes_global_groups_as_from_names_does`; the other-app `with` case in `group_mask_on_another_model.rs` still fails, now with `TakesGlobal`'s message. |
| S8-3 | as recommended | Yes | `G::from_names` emitted, delegating to `Mask::from_names`; `from_names` refused in `bad_name` (unit test, `group_names_are_checked.rs`); run-time assertions in `names_convert_to_masks_at_run_time`. |
| S8-4 | as recommended, step 41 by section | Yes | `contracts.md` "Groups (step 08)"; step 41 reads `contracts.md` by section; `budget.py` passes (below). |
| S8-5 | (a) | Yes | T-0336 in `steps/04-model-core.md` and `manifest.json` (`text`) reads "other than `name`, `was`, `groups` and `sudo`"; the ui file's comment is fixed; test `flatten_takes_groups_and_sudo_beside_it`. The PR body now calls it step 04's (S8-10 too). |
| S8-6 | as recommended | Yes | Loud notice at the top of README "Groups": not enforced yet, plain `db` never checks, what to do until then. |
| S8-7 | as recommended | Yes | "Use this when" lines for `mask.contains(G.admin)` and `mask.intersects(&other)`, plus `G::from_names` and `|`. |

Questions 1 (a) and 2 (a) are built and written in: proof 3's sentence is narrowed (recorded by `check_proofs_split.py` as a rewording), and `from_names` returns `morm::UnknownGroup`.

## Choice 13 and keeping apps apart

Probes (a scratch test file in `tests/tests/`, deleted after), with `morm_tests::groups` as the app and its `exact64` module as a second `groups!`:

| Form | Model's `Global` | Result |
|---|---|---|
| `Mask::<Order>::new().with(exact64::G.e01)` | `()` (scoped only) | compiles, equals `Mask::<Order>::new()` |
| `exact64::G.e01 \| Order::G.billing` | `()` | compiles, equals `Order::G.billing` |
| `(exact64::G.e01 \| exact64::G.e02) \| Order::G.billing` | `()` | compiles, equals `Order::G.billing` |
| `Mask::<Plain>::new().with(G.admin)`, `.with(exact64::G.e01)` | `()` (no groups) | compile, equal `Mask::<Plain>::new()` |
| `Mask::<Plain>::from_names(["admin"])` | `()` (no groups) | `Err(UnknownGroup { name: "admin", .. })` |
| `exact64::G.e01 \| User::G.billing` | the app's mask | E0277 "`exact64::Mask` is another `morm::groups!`'s mask, not this model's global groups" |
| `(exact64::G.e01 \| exact64::G.e02) \| User::G.billing` | the app's mask | E0277, the same message |
| `User::G.billing \| exact64::G.e01` | the app's mask | E0277, the same message |
| `User::G.billing \| Order::G.billing` | | E0277 `Mask<User>: From<Mask<Order>>` not satisfied |
| `Order::G.billing \| (G.admin \| G.staff)` | `()` | E0277 `Mask<Order>: From<app::Mask>` not satisfied (the app's mask goes on the left of `\|` only; no text claims otherwise, so not a finding) |

- **Can choice 13 grant access?** No. A model's `Global` is `()` only when neither it nor any field names a global group (`sudo` included, which resolves through `G`), so no field of it is guarded by a global bit, and `field_open` checks only the scoped part there. Taking any app's group sets nothing because there is nothing to set.
- **Can it hide a mistake a user would want caught?** Only one with no effect at the time: another app's group, or a group of the right app, used on a model with no global-grouped field. The day the model names a global group, its `Global` becomes the app's mask and the other app's group stops compiling (the rows above with the app's mask). Not a finding; the owner settled it with S8-2 (b), which review 1 described this way.
- **R-0281's forms and `|`:** `G.admin | G.staff`, `G.staff | User::G.billing` and `G::from_names(&claims.roles)?` compile as written; every `|` impl carries the same `TakesGlobal` bound as `From`, and `__with_global` is reached only through `groups!`'s `Mask | Mask<M>`, with that bound. Apps stay apart; S8-12 is that no test pins it for `|`.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 08 --code crates tests benches fuzz .github` | 1307 requirements, 342 test obligations, 0 problems |
| `check_coverage.py` (plain) | 0 problems |
| `check_step_refs.py` | 217 pairs, 0 gaps |
| `budget.py` | 60 steps, 0 over the cap; step 41 at 179,964 of 180,000, step 14 at 173,054, step 08 at 24,471 |
| `decisions_by_step.py` | 378 Decisions, 1002 bindings, 0 gaps on the head; 379 and 1008, 0 gaps, merged with origin/main |
| `check_proofs_split.py` | 0 lost, 0 doubled; proof 3's narrowing recorded as a rewording |
| Merged with origin/main `8d7a58a` | Clean (`git merge-tree`, tree `b37481d`); every checker above passes on the merged tree too, and `write_reads.py` rerun there rewrites no step file |
| Steps 29 and 56 | No PR yet; `step-56-enum-types` is at `f30f70a` (main), no `step-29` branch, so nothing to merge against |
| CI on `7bca89d` | Both green: push run 51535389340, pull_request run 51535401282 |
| Local | `cargo test -p morm-tests --test groups`: the 12 tests that need no server pass; the Postgres one wasn't run here (no throwaway server started; it passed in CI and in the fix round on 18.6 and 17.11) |

**Step 41's reads.** It reads Contracts, Crates, Conventions, Shared types, Defined in step 03, Between `morm-mgr` and `morm-admin`, Approved key decisions, Goals and Key decisions, and skips three. Each skip is right: step 41 uses no group or mask; it adds flags (`--phase`, `--hooks`) to `migrate` and `rollback` and no `morm-admin` command, so the dispatcher's two lines aren't needed; and the untitled heading's R-0001 to R-0005 (repo, crates, Postgres 15+, prefix) are in Crates and Conventions, the same skip step 14 already had. `budget.py` checks every heading is read or skipped. **Step 14's new skip** is right too: its text has no group, mask or `sudo`; R-0715's "column bitmask" is its own statement-cache key.

## Findings

### S8-11 (blocks; misleads a user). "Sets nothing, as `from_names` takes its name" is false on a model with no groups

- **Files:** `README.md` "Groups", the bullet starting "`G.admin | G.staff` is the app's mask"; `contracts.md` "Groups (step 08)", "A model's mask types" ("On a `()` `Global`, a global group in `with` or `|` is taken and sets nothing, as its name is in `from_names`"); `proofs.md` proof 3, the narrowed bullet's last sentence ("Such a model's `Mask` takes a global group in `with` and `|` and sets nothing, as `from_names` takes its name"); `crates/morm/src/groups.rs`, `Mask::with`'s doc ("On a model that names no global group, a global group is taken and sets nothing, as `from_names` takes its name").
- **What's wrong:** each says it of every model whose `Global` is `()`. On one with no groups at all, `with(G.admin)` and `|` take the group (and any other app's), but `from_names(["admin"])` is refused (probe above; the PR's own test `sudo_converts_on_every_model` asserts the refusal). The README bullet contradicts the loud notice right below it ("On a model with no groups, `Mask::<Model>::from_names` knows only `sudo`"); proof 3's "such a model" reads as either a model with no global group or one with scoped groups. Nothing behaves wrongly (the refusal is the safe side), but a reader is told the two calls agree where they don't, which is what the S8-1 notice warns generic code about.
- **Fix:** in all four places, keep "as `from_names` takes its name" for a model with scoped groups only, and say that a model with no groups takes a global group of any `groups!` in `with` and `|`, setting nothing, while its `from_names` refuses every name but `sudo` (S8-1 (a)). Wording only, so a focused check.

### S8-12 (blocks; tests). No test that `|` refuses another app's group or mask

- **Files:** `tests/ui/fail/group_mask_on_another_model.rs` (and its `.stderr`); `crates/morm/src/groups.rs` (`impl BitOr<Mask<M>> for GlobalGroup<K>`, `impl BitOr<T> for Mask<M>`); `crates/morm-macros/src/groups.rs` (`impl BitOr<morm::Mask<M>> for Mask`).
- **What's wrong:** choice 11 adds three `|` forms that reach `Mask<M>`, each through its own impl with its own `TakesGlobal` bound. The ui file pins the other-app refusal for `with` only; nothing fails if a later change drops the bound on one of the `|` impls, which would let one app's groups set bits on another app's models (R-0267, R-0289). The code is right today (probes above), so the library doesn't misbehave now; the separation the review was asked to check is unpinned on the new forms.
- **Fix:** add to `group_mask_on_another_model.rs`, on `User` (whose `Global` is the app's mask): `groups::other::G.admin | User::G.billing`, `User::G.billing | groups::other::G.admin`, and `groups::other::Mask::new().with(groups::other::G.admin) | User::G.billing`, and regenerate the `.stderr` (each is E0277 with `TakesGlobal`'s message).

No other finding. The `contracts.md` section otherwise matches the code (the app `Mask`'s derives and calls, `Mask<M>`'s calls and bounds, the table, `HAS_GROUPS`, `global_bit`'s cases, the 65,536 bound as `1 << 16`, a view's own mask type); T-0336's new text matches `FLATTEN_KEYS` and its tests; the README notices are loud, accurate apart from S8-11, and every new public call has a "use this when" line; the PR body's fix-round section, choices 11 to 14 and CI line are accurate.

## Is PR #31 ready to merge?

Not yet: S8-11 (wording) and S8-12 (three ui lines) first. Neither would make the library behave wrongly or lose data; S8-11 misleads a reader of the README, `contracts.md` and the rustdoc.
