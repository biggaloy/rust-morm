# Step 08, focused check 3 (fix 2)

PR #31, branch `step-08-groups`, head `6e6eea0`, against origin/main `65492b3`. Scope: `git diff 7bca89d origin/step-08-groups` (commits `4b1da34`, S8-11, and `6e6eea0`, S8-12; six files), read against `plans/reviews/step-08-review-2.md`, INDEX Decisions "Step 08's review 2 choice" and `plans/briefs/step-08-fix-2.md`. `plans/models/` was not read. Settled owner decisions and queued nits are not raised again.

## Summary

Both blocking findings of review 2 are fixed as recommended. Nothing blocks. One nit (S8-13). PR #31 is ready to merge.

## S8-11: fixed

| Place | Now says | True? |
|---|---|---|
| README "Groups", the `G.admin \| G.staff` bullet | Scoped groups but no global one: a global group in `with` or `\|` sets nothing, as its name does in `from_names`. No groups at all: takes a global group of any `groups!` in `with` and `\|`, sets nothing, but `from_names` refuses every name but `sudo` ("the notice below"). | Yes. Agrees with the loud notice right below it ("On a model with no groups, `Mask::<Model>::from_names` knows only `sudo`"), which the bullet now points to. |
| `contracts.md` "A model's mask types" | On a `()` `Global`, `with`/`\|` take a global group and set nothing; with scoped groups, as its name is in `from_names`; with no groups, `from_names` takes only `sudo`. | Yes; matches `global_bit`'s cases in the same section (`Some(None)` for `sudo` on a model with no groups). The sentence is in "Groups (step 08)", which step 41 skips; `budget.py` keeps step 41 at 179,964 of 180,000. |
| `proofs.md` proof 3 | No global group: `with` and `\|` take a global group and set nothing (S8-2 (b)); with scoped groups, as `from_names` takes its name; with no groups, `from_names` takes only `sudo` (S8-1 (a); corrected by review 2, S8-11). | Yes. The ambiguous "such a model" is gone; the correction is made in place and names the round, as "Review process" 2 asks. `check_proofs_split.py`: 0 lost, 0 doubled. |
| `Mask::with`'s rustdoc (`crates/morm/src/groups.rs`) | No global group: a global group is taken and sets nothing. Scoped groups: `from_names` takes its name too. No groups: `from_names` takes only `sudo`. | Yes. |

The four places now agree with each other and with the code (review 2's probes: `Mask::<Plain>::new().with(G.admin)` compiles and sets nothing, `Mask::<Plain>::from_names(["admin"])` is `Err(UnknownGroup)`; test `sudo_converts_on_every_model`).

## S8-12: fixed

The three lines review 2 listed are in `tests/ui/fail/group_mask_on_another_model.rs`, on `User` (whose `Global` is the app's mask), and each fails at its own `|` impl with `TakesGlobal`'s message (E0277 "`other::Mask` is another `morm::groups!`'s mask, not this model's global groups"):

| Line | Form | Impl the `.stderr` names |
|---|---|---|
| 31 | `groups::other::G.admin \| User::G.billing` | `GlobalGroup<other::Mask>: BitOr<morm::Mask<User>>` (morm's `impl BitOr<Mask<M>> for GlobalGroup<K>`) |
| 32 | `User::G.billing \| groups::other::G.admin` | `Mask<User>: BitOr<GlobalGroup<other::Mask>>` through `From`/`Into` (morm's `impl BitOr<T> for Mask<M>`) |
| 33 | `groups::other::Mask::new().with(..) \| User::G.billing` | `other::Mask: BitOr<morm::Mask<User>>` (the macro's `impl BitOr<morm::Mask<M>> for Mask`) |

So each of the three new `|` impls is pinned: dropping the bound on any one makes its line compile and the ui test fail. The regenerated `.stderr` holds only paths relative to `tests/` (`ui/fail/...`) and no home, cargo, rustup or temp path; the earlier errors in the file are unchanged. CI's trybuild job ran it: `test ui/fail/group_mask_on_another_model.rs [should fail to compile] ... ok` (push run 51549155113).

## Checks

| Check | On `6e6eea0` | Merged with origin/main `65492b3` |
|---|---|---|
| `check_coverage.py --step 08 --code crates tests benches fuzz .github` | 1307 requirements, 342 test obligations, 0 problems | the same |
| `check_coverage.py` (plain) | 0 problems | 0 problems |
| `check_step_refs.py` | 217 pairs, 0 gaps | 0 gaps |
| `budget.py` | 60 steps, 0 over the cap; step 41 at 179,964, step 14 at 173,054, step 08 at 24,529 | 0 over the cap |
| `decisions_by_step.py` | 378 Decisions, 1002 bindings, 0 gaps | 382 Decisions, 1014 bindings, 0 gaps |
| `check_proofs_split.py` | 0 lost, 0 doubled | 0 lost, 0 doubled |
| Merge with origin/main | | Clean (`git merge-tree`, tree `da33477`); main's commits since `7bca89d` touch only `plans/` records |
| CI on `6e6eea0` | Both green: push run 51549155113, pull_request run 51549166176 | |

Nothing was built locally; CI covers the ui test.

## Findings

### S8-13 (nit). The README bullet says "of any `groups!`" only of a model with no groups

- **File:** `README.md` "Groups", the `G.admin | G.staff` bullet.
- **What:** the new sentence says a model with no groups "takes a global group of any `groups!`", and the sentence before it, for a model with scoped groups but no global one, doesn't say which `groups!`. By contrast a reader may take it that the scoped-only model refuses another app's group; it takes it too (review 2's probe: `Mask::<Order>::new().with(exact64::G.e01)` compiles and sets nothing), and there "as its name does in `from_names`" holds only for the app's own names. Nothing is granted either way (settled by S8-2 (b) and choice 13), so it misleads no one into a wrong result.
- **Fix (backlog):** say "a global group of any `groups!`" in the scoped-only sentence too, keeping "as its name does in `from_names`" for the app's own groups.

No blocking finding.

## Is PR #31 ready to merge?

Yes. S8-11 and S8-12 are fixed as recommended, the checkers pass on the head and on the merge with origin/main, CI is green on `6e6eea0` (both runs), and the PR merges cleanly. S8-13 is a nit for `plans/backlog.md`.
