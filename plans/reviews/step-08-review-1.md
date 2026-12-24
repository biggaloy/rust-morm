# Step 08, review 1 (deep)

PR #31, branch `step-08-groups`, head `0aa01ff`, against origin/main `75f1802`. Scope: the whole PR (`git diff origin/main...origin/step-08-groups`), read against `rules.md`, `contracts.md`, `steps/08-groups.md`, proof 3, INDEX Decisions "Step 08 built (2026-12-24)" and "Step 08's questions (2026-12-24)", and the PR body. Where an earlier step's text is touched (step 04's T-0336, step 07's R-0227) or a later one relies on this step (step 26's R-0281 and R-0289, through `contracts.md`), those lines were read too. `plans/models/` was not read.

The owner's answers to the PR's two questions (1 (a), 2 (a)) are taken as settled; nothing below re-decides them.

## Summary

The core is sound. Bit numbering, `sudo` at bit 0, the word count (64 entries in one word, 65 in two, 201 in four, 65 scoped in two), the word-by-word AND, the newtype mask per `groups!`, the type separation of `Mask<A>` and `Mask<B>` and of global and scoped bits, the compile-time refusal of unknown names (field, model, view) and of a scoped name hiding a global one, and the group views' field sets all hold, and the tests prove them on Postgres. I found no way for a mask to grant a field a group doesn't cover, and no way for a group view to show a field outside its groups.

What blocks: `from_names` refuses real group names on a model with no groups (S8-1); a model with only scoped groups refuses `with(G.<global>)` at compile time while `from_names` accepts the same name (S8-2); R-0281's `G::from_names` doesn't exist (S8-3); `contracts.md` doesn't record what step 26 must build on, and step 41 has no budget left for it once PR #29 lands (S8-4); choice 6 changes step 04's T-0336 without a plan change (S8-5); the README states an access rule that nothing enforces yet (S8-6); two new public calls lack "use this when" lines (S8-7). S8-1, S8-2, S8-3 and S8-5 need an owner choice; each has options and a recommendation.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 08 --code crates tests benches fuzz .github` | 1307 requirements, 342 test obligations, 0 problems |
| `check_coverage.py` (plain) | 0 problems |
| `check_step_refs.py` | 217 pairs, 0 gaps |
| `decisions_by_step.py` | 365 Decisions, 977 step bindings, 0 gaps |
| `budget.py` | 60 steps, 0 over the cap. Step 41: 179,673 of 180,000 on the PR head; 179,953 (47 tokens to spare) with PR #29 merged in as well (see S8-4) |
| CI on `0aa01ff` | Both runs green: push run 51524732583 and pull_request run 51525175128, every job passing |
| `git diff origin/main -- plans/plan-approved/tools/manifest.json` | Empty: no ID changed, so no INDEX entry is needed for one |
| Merge with origin/main | Clean (`git merge-tree`); main has only `plans/` changes since the PR's base |
| Merge with PR #29 (`step-28-manifest`, `3cbfb97`) | Clean. On a local tree of origin/main + PR #31 + PR #29: `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean; `cargo test -p morm-macros` 76 passed; `cargo test -p morm --lib` 124 passed; `cargo test -p morm-tests --test groups` 10 passed on Postgres 18.6; the ui suite's seven `group_*` cases, `view_options_are_checked.rs` and `model_flatten_names_are_checked.rs` all match. (Models were not built under `cfg(morm_mgr)` with groups; PR #29's mgr test crates use none.) |
| End-to-end, local | `cargo test -p morm-tests --test groups` on a throwaway Postgres 18.6: 10 passed, on the PR head merged with origin/main |

Locally, four ui cases unrelated to this step (`model_long_and_colliding_names`, `no_list_of_lists`, `option_fits_only_an_option_field`, `retry_needs_a_clone_closure`) mismatch on the PR head alone as well as merged: the local toolchain has `rust-src`, so rustc adds `::: $RUST/core/...` source notes CI's doesn't. CI's trybuild job passes on the head; not a finding.

Probes run by this review (a scratch test file in `tests/tests/`, deleted after):

- `Mask::<Plain>::from_names(["sudo"])` → `Err(UnknownGroup { name: "sudo" })`; `["admin"]` → `Err(UnknownGroup { name: "admin" })` (S8-1).
- `Mask::<Order>::from_names(["staff"])` → `Ok` (no bit set), while `Mask::<Order>::new().with(G.staff)` fails with E0271 "type mismatch resolving `<Order as Model>::Global == Mask`" (S8-2).
- `G::from_names(["admin"])` → E0599 "no associated function or constant named `from_names` found for struct `G`" (S8-3).
- `app::Mask::from_names(["sudo"])` → `Ok`.

## Findings

### S8-1 (blocks; behaves wrongly). R-0290, R-0270: a model with no groups refuses every name, `sudo` included

- **File:** `crates/morm-macros/src/groups.rs` (`owner_items`, `global_bit` is `None` when the model has neither global nor scoped groups); `crates/morm/src/groups.rs` (`Mask::<M>::from_names`); test `tests/tests/groups.rs` `names_convert_to_masks_at_run_time` asserts it (`Mask::<Plain>::from_names(["admin"]).is_err()`).
- **What's wrong:** R-0290 says "An unknown name is an error"; `admin` and `sudo` are known groups of the app, and R-0270 says `sudo` "is always present, so it works with no declaration". On a model or view with no groups, `Mask::<M>::from_names` returns `UnknownGroup` for both (probe above). An app that converts a user's stored names per model, as generic handler code over `M: Model` would, fails on every ungrouped model for a user who has any group at all. Choice 3 records the behaviour but not the consequence.
- **Why it isn't a simple fix:** such a model needs no `G` in scope (proof 3), so it can't tell a global name from a typo; accepting every name would silently ignore typos, which R-0290 forbids.
- **Options for the owner:**
  - (a) `sudo` is accepted on every model (it needs no `G`: it's always bit 0). Any other name on a model with no groups is refused with an error that says the model has no groups and that stored names are checked with the app's `Mask::from_names`; the README says so in a loud line. Generic code still fails for `admin` on such a model.
  - (b) A model with no groups accepts every name and sets nothing, since its mask is 0 bytes and grants nothing; names are validated by the app's `Mask::from_names`, which the README says to call first. A typo is then ignored at this one call, against R-0290's wording.
  - (c) `Mask::<M>::from(app_mask)`: a model's mask is built from the app's mask (already validated) plus its scoped groups; `Mask::<M>::from_names` stays for models with groups only. Adds a call.
  - **Recommendation:** (c) if the owner accepts one more call, since it is also what R-0289's "a mask of only global groups works everywhere" needs on a per-model handle; else (a).

### S8-2 (blocks; misleads a user). R-0272, R-0289: a model with only scoped groups can't take a global group in `with`, though `from_names` takes its name

- **File:** `crates/morm/src/groups.rs` (`impl<M: Model> From<GlobalGroup<M::Global>> for Mask<M>`), `crates/morm-macros/src/groups.rs` (`mask_types`: `Global` is `()` unless a global group is named).
- **What's wrong:** for `Order` (only `scoped_groups = "billing"`), `Mask::<Order>::from_names(["staff", "billing"])` compiles and works, but `Mask::<Order>::new().with(G.staff).with(Order::G.billing)` fails to compile with E0271 "expected this to be `Mask`". So the same user's groups can be built one way and not the other, and handler code that builds a model's mask from the caller's groups stops compiling when a model loses its last global-group field (or never compiles on a scoped-only model). Step 26's R-0281 writes `db.groups(G.staff | User::G.billing)` ("works on User only"); on a scoped-only `User` that can't be typed under the current `From`. With the owner's answer 1 (a), such a model already needs `G` in scope, so nothing stops it knowing the app's mask type.
- **Options for the owner:**
  - (a) A model with scoped groups takes `Global = <G as GlobalGroups>::Mask` too (only a model with no groups at all keeps `()`); `with(G.staff)` then compiles and sets the bit. Costs the app's words in `Mask<M>` for such models (`Order`'s mask grows from 8 to 24 bytes in the tests). Proof 3's "a model that names no global group gets `type Global = ()`" is narrowed the same way as answer 1 (a) narrowed its other sentence.
  - (b) Keep `Global = ()` and make `with` take any group of the app on such a model, setting nothing: a hidden trait, say `__private::TakesGlobal<K>`, that `groups!` implements for its `Mask` and for `()` (`impl TakesGlobal<Mask> for ()` is allowed by the orphan rule, since `Mask` is local), and `impl<M, K> From<GlobalGroup<K>> for Mask<M> where M::Global: TakesGlobal<K>`. Keeps 0 bytes.
  - (c) Keep it and document it loudly.
  - **Recommendation:** (b). It keeps proof 3's sizes and matches `from_names`. A model whose `Global` is an app's mask still refuses another `groups!`'s group, since that mask implements `TakesGlobal` only for itself; on a model whose `Global` is `()`, a group of any `groups!` in the crate graph is accepted and sets nothing, which grants nothing. The fix round keeps `group_mask_on_another_model.rs`'s other-app cases failing and adds the scoped-only case to the run-time tests.

### S8-3 (blocks; later step builds on a call that isn't there). R-0290, R-0281: `G::from_names` doesn't exist

- **File:** `crates/morm-macros/src/groups.rs` (`global_groups_inner`: `from_names` is emitted on `Mask` only).
- **What's wrong:** step 26's R-0281, copied word for word from the plan, writes `let mask = G::from_names(&claims.roles)?;`. Step 08's deliverable `from_names` is built as `Mask::from_names`, and `G::from_names` is E0599 (probe above). Step 26 reads only `contracts.md`, its own file and proof 3, none of which says where `from_names` lives, so its session finds the plan's form missing. `G::from_names` also can't simply be added as is: `groups!` emits an inherent constant `G::<name>` per group (the hiding check), so a group named `from_names` would collide with it.
- **Recommended fix:** emit `G::from_names(names) -> Result<Mask, UnknownGroup>` beside `Mask::from_names` (same body), refuse `from_names` as a group name in `bad_name` with a clear message, test both (a trybuild line in `group_names_are_checked.rs`, a run-time assertion beside the `Mask::from_names` ones), add it to the README's `from_names` "use this when" line, and record it in `contracts.md` (S8-4). The alternative, changing R-0281 to `Mask::from_names`, is a plan change the owner would have to approve.

### S8-4 (blocks; contracts). Choice 9: what `contracts.md` must record for step 26, and the budget it needs

- **File:** `plans/plan-approved/contracts.md` (not changed by the PR); PR body choice 9.
- **What's wrong:** choice 9 keeps step 08's additions out of `contracts.md` because "no parallel step uses them". Step 26 does: it reads `contracts.md` (whole) and proof 3 and nothing of step 08, and it must check queries against the group table, call the rule in `field_open`, convert names, and type `db.groups(..)`'s masks. `rules.md` ("Changing the plan") says a change to a shared signature also updates `contracts.md`; the frozen `Mask<M>` line lists only `EMPTY, global(), scoped()`.
- **What `contracts.md` must record** (compactly; see the budget point):
  - `Mask<M>`: `new()`, `with(impl Into<Mask<M>>)`, `intersects`, `from_names -> Result<Self, UnknownGroup>`, `Default`, `Copy`, `PartialEq`/`Eq`/`Debug` when the parts have them, `From<GlobalGroup<M::Global>>` (as S8-2 settles it); hidden `__from_parts`.
  - What `groups!` emits beyond the frozen lines: `pub struct Mask(pub Bits<N>)` with `new`, `with`, `contains`, `from_names`, `Default`, `From<GlobalGroup<Mask>>`, `MaskBits`, `GroupMask` and the hidden `MaskOps`; on `G`, the hidden `__morm_mask`, `__morm_bit` and one `IsGlobal` constant per group; `G::from_names` (S8-3); reserved names (`sudo`, the `__morm` prefix, keywords, `from_names`).
  - `UnknownGroup` (`name()`, `Display`, `Error`), the owner's answer 2 (a).
  - The hidden `__private::ModelGroups` table, implemented by every model and view: `GROUPED_FIELDS` by field name, a grouped `#[col(flatten)]` field being one entry for all its set's columns (choice 6), `GROUPED_MASKS` one `Mask<Self>` per entry, `scoped_bit`, `global_bit`'s three cases; `field_open` (R-0273's rule); `MaskOps`; `Bits::__from_bits`; `Model::groups()`, `Model::group_fields()`, `Model::G` (`__<Owner>Groups`).
  - A view is its own `Mask<View>` type, with its model's `Global` and `Scoped` types written out: step 26 has to know a `Mask<UserAdmin>` isn't a `Mask<Moderator>` (R-0289 says a scoped mask works on its own model only; whether it also works on that model's views is step 26's to settle, and it can only do so if this is recorded).
  - Answer 1 (a): a model with scoped groups needs `G` in scope; and choice 8's bound, at most 65,536 groups of each kind, which the frozen `u16` in `MaskBits` implies and R-0285's "none fixed" doesn't say.
- **Budget:** step 41 reads `contracts.md` whole and is at 179,673 of 180,000 tokens on the PR head; with PR #29 (which adds 9 lines to `contracts.md`) merged too it is at 179,953, 47 tokens (about 150 bytes) to spare. Any of the above pushes it over. The fix round should move step 41 to reading `contracts.md` in sections with `tools/write_reads.py`, marking the shared-types section read or skipped as its text needs, and rerun `budget.py`, `check_step_refs.py` and `decisions_by_step.py`; if step 41 needs the shared types, the coordinator decides where else to trim.

### S8-5 (blocks; earlier step's test obligation changed without a plan change). Choice 6 versus T-0336 (step 04)

- **File:** `crates/morm-macros/src/model_core.rs` (`FLATTEN_KEYS`), `tests/ui/fail/model_flatten_names_are_checked.stderr`, `crates/morm-macros/src/tests.rs`.
- **What's wrong:** T-0336 (step 04, R-0169) says "`flatten` beside an option other than `name` and `was`" fails. Choice 6 lets `groups` and `sudo` sit beside `flatten`, so T-0336's text no longer matches the code; `rules.md` says an earlier step's requirement or obligation changes only through an owner-approved edit to its step file, `coverage.md` and `manifest.json`, with an INDEX note. The PR body and INDEX call it "step 06's" `flatten`; it is step 04's. The file's own comment (`model_flatten_names_are_checked.rs` lines 4 to 6, "`flatten` takes only `name` ... and `was` beside it") is stale too.
- **Options for the owner:**
  - (a) Keep choice 6 (R-0174 gives fields `groups` and `sudo`, and a flattened field is a field) and edit T-0336 to "an option other than `name`, `was`, `groups` and `sudo`", updating `coverage.md` and `manifest.json`, with an INDEX note; fix the comment.
  - (b) Refuse `groups` and `sudo` beside `flatten`, so a set's columns are grouped only by `#[model(groups)]`; T-0336 stands.
  - **Recommendation:** (a). Without it, a flattened set holding, say, a card's billing address can't be grouped apart from the rest of its model.

### S8-6 (blocks; misleads a user). README: "a caller needs one of them" is not enforced by anything yet

- **File:** `README.md`, section "Groups", second bullet.
- **What's wrong:** the bullet says a grouped field means "a caller needs one of them". Step 08 builds declarations, masks and the table; nothing checks a query until step 26 (out of scope here), and even then plain `db` checks nothing (R-0276). A reader of the README today believes `#[col(groups = "admin")]` restricts access.
- **Recommended fix:** say what holds now, loudly, for example: "**Not enforced yet.** `#[col(groups = ..)]` records which groups may reach a field; queries don't check it until `db.groups(mask)` handles arrive, and plain `db` is trusted server code that never checks." Step 26 rewords it as it builds the checks.

### S8-7 (blocks; rules.md "When a step is done" 5). Two new public calls lack "use this when" lines

- **File:** `README.md` "Groups" and the PR body's "Use this when".
- **What's wrong:** `Mask::contains(group)` (on the app's mask) and `Mask::<M>::intersects(&other)` are new public calls with no line. (`global()`, `scoped()` and `GlobalGroup::bit()` were frozen in step 03.)
- **Recommended fix:** add a line for each, e.g. `mask.contains(G.admin)`: code branches on whether a caller is in one group; or make `intersects` hidden if it is only for step 26's checks.

### S8-8 (nit). `groups()` lists a model-level group that guards no field

- **File:** `crates/morm-macros/src/groups.rs` (`all`); `tests/tests/groups.rs` asserts `Shop::groups()` includes `staff` while `Shop::group_fields("staff")` is empty.
- **What's wrong:** `#[model(groups = "staff")]` on a model whose every field has its own groups lists `staff` among the model's groups with no field, while a view (choice 4) lists only groups guarding one of its fields. Harmless but inconsistent; an admin screen shows a group that reaches nothing.
- **Recommended fix:** list a model's groups the way a view's are listed, or document the difference in `groups()`'s doc.

### S8-9 (nit). README doesn't say `#[col(sudo)]` still needs `morm::groups!()` and `G`

- **File:** `README.md` "Groups", first bullet.
- **What's wrong:** "`sudo` is always there, at bit 0, without being listed" is true, but an app with no other group still has to call `morm::groups!();` and `use crate::groups::G;` for `#[col(sudo)]` or `#[model(sudo)]` to compile; with no `groups!` at all, rustc says only "cannot find value `G`", with no import to suggest.
- **Recommended fix:** add "An app with no groups of its own writes `morm::groups!();` to use `sudo`."

### S8-10 (nit). PR body

- Choice 6 says "Step 06's message and its two tests"; the flatten check and T-0336 are step 04's (R-0169). The fix round's PR body should say step 04.

## Requirement by requirement

| ID | Built as written | Tests that prove it |
|---|---|---|
| R-0154 | Yes: `#[model(groups)]`, `#[model(sudo)]` | `global_names_resolve_..`, `a_whole_model_group_..` |
| R-0155 | Yes | `global_names_resolve_..`, `there_is_no_fixed_limit` |
| R-0174 | Yes, also on bases' fields and (choice 6, S8-5) on `flatten` | `global_names_resolve_..`, `base_fields_and_flattened_..` |
| R-0220 | Yes: `Model::G.<scoped>`, a `Mask<Model>` each, absent with no scoped groups | `group_mask_on_another_model.rs`, run-time tests |
| R-0267 | Yes: one `G`, same bit on every model | `global_names_resolve_..` (`on_users.global() == on_audit.global()`) |
| R-0268 | Yes | as R-0220 |
| R-0269 | Yes, the plan's example compiles under `deny(warnings, missing_docs)` and runs | `groups_compile_without_warnings.rs`, `group_views_..` |
| R-0270 | Built; `from_names` on a model with no groups refuses `sudo` (S8-1) | `groups_counts_..`, `group_scoped_hides_global.rs`, `group_names_are_checked.rs` |
| R-0271 | Yes; `G` in another crate through a plain `use` | `groups_counts_..`, `group_needs_g_in_scope.rs` |
| R-0272 | Yes: typo at the string; scoped hiding global through the inherent-before-trait constant, E0277 with its own message; model-level scoped refused | `group_unknown_names.rs`, `group_scoped_hides_global.rs`, `group_scoped_on_model.rs` |
| R-0273 | Yes (`field_open`) | `a_grouped_field_needs_one_of_its_groups` |
| R-0274 | Yes, own groups take priority; scoped refused | `a_whole_model_group_..`, `group_scoped_on_model.rs` |
| R-0275 | Yes: ungrouped plus listed groups, either kind; checked against Postgres | `group_views_..` (exhaustive patterns), `base_fields_and_flattened_..`, `group_unknown_names.rs` |
| R-0280 | Yes (S8-8 nit) | `a_model_lists_its_groups_..` |
| R-0282 | Yes: `[u64; N]`, bit `n % 64` of word `n / 64`, word-by-word AND | unit `a_check_ands_the_arrays_word_by_word`, `masks_are_words_..` |
| R-0283 | Yes: 64 → 1 word, 65 → 2, scoped apart, `()` with none | `groups_counts_..`, `global_names_resolve_..`, `there_is_no_fixed_limit` |
| R-0285 | Yes, bar the `u16` bound (S8-4) | `there_is_no_fixed_limit` (201 global, 65 scoped) |
| R-0286 | Yes: by value, entry per grouped field the mask's size, rows unchanged | `masks_are_words_..` |
| R-0287 | Yes: ungrouped fields have no entry | `a_grouped_field_..` |
| R-0290 | Built on the app's `Mask` and on `Mask<M>`; S8-1, S8-3 | `names_convert_to_masks_at_run_time` |
| T-0025 | Yes | `group_unknown_names.rs` |
| T-0026 | Yes | `group_scoped_on_model.rs` |

Changes to earlier steps: step 04's `Model` impls now take `Global`/`Scoped` from the groups (`()` unchanged for models without groups: `Plain` sizes 0); step 07's views take `groups` and write their model's mask types; step 07's `view_options_are_checked.rs` swaps `groups` for `colour`, keeping the "option views don't take" case and naming `groups` among the taken ones; step 04's flatten check (S8-5). Every earlier test still passes in CI and on the merged tree above.

## Is PR #31 ready?

Not yet. Apart from the owner's two answers, it needs the fix round for S8-1 to S8-7, four of which (S8-1, S8-2, S8-3's alternative, S8-5) want an owner choice first. Nits S8-8 to S8-10 go to the backlog.
