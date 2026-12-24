# Step 28, focused check 7 (fix 6): PR #29 at `da69007`

A focused check under "Review cap", on fix 6 only: `git diff 3cbfb97 origin/step-28-manifest` (`README.md`, `mgr.rs`, `mgr_tests.rs`, the step file and `manifest.json`). Read: `reviews/step-28-check-6.md`, INDEX Decisions "Step 28's check 6 choices" and "Step 28's fix 6 questions", `briefs/step-28-fix-6.md`, R-0046 on the branch, and the PR body's "Focused fix 6" section (choices 38, 39). Settled owner decisions and the queued nits (S28-8, S28-9, S28-20, S28-21, S28-25) aren't raised again. `plans/models/` wasn't read or run. Step 28 makes no Postgres claim.

## Summary

- **Blocks:** none.
- **Nits:** 2 (S28-28, S28-29), both in records: the PR body and a code comment.
- **Fixed as decided:**
  - **S28-26:** `same_decl()` now counts the same package from the same registry or git source as the same crate whatever the requirement, so the featureless run's missing edge for an optional dependency no longer matters. `serde = "1"` beside `serde = "1.0.200"`, plain, either side optional and both optional, builds the manifest with the shop's models; another crate under the key is still refused, naming both. Incompatible exact requirements stop on cargo's own error, which the app's own `cargo build` hits too.
  - **S28-27 and the owner's fix 6 answers (both (a)):** the S28-18 notice now says another member's dependency on the same crate gets the feature too, and an optional one is turned on with that member's same-named feature, so a model behind it can add an unused table. It also says a semver-incompatible requirement adds the other version with its models. The patched-registry-beside-its-path case is still refused loudly when either side is optional, as the owner chose. The command-line notice no longer says "or version". R-0046 says the same package from the same source counts as the same crate, and `manifest.json`'s `text` and `block` match the step file.
- **Lost models or data:** none found. Every case tried either builds a manifest with all the models the app builds, or stops loudly.
- **Ready to merge?** Yes. Nothing blocks; the two nits go to the backlog.

## Checks run

- **Plan checks on `da69007`:**
  - `check_coverage.py --step 28 --code crates tests benches fuzz .github`: 1306 requirements, 340 test obligations, 0 problems. Plain: the same.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap.
  - `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- **CI on `da69007`:** green on push (run 51530213344) and on pull request (run 51530225075).
- **Tests:** `cargo test --offline --locked -p morm-admin mgr` on the branch: 20 passed, the new `a_required_feature_of_a_key_another_member_uses_for_the_same_crate_is_accepted` included.
- **Merging with origin/main (`168bd18`):**
  - `gh pr view 29`: MERGEABLE, CLEAN.
  - `git merge-tree --write-tree origin/main origin/step-28-manifest` is clean (tree `86a4777`).
  - On that merged tree (a local merge in this worktree, not pushed):
    - `budget.py`: 0 over the cap (41-rolling at 179,953).
    - `check_coverage.py` with `--step 28 --code ...` and plain: 1307 requirements, 342 obligations, 0 problems.
    - `check_step_refs.py`: 0 gaps.
    - `decisions_by_step.py`: 377 Decisions, 999 bindings, 0 gaps.
  - `cargo test --offline --locked -p morm-admin mgr` on the merged tree: 20 passed. Main has changed no code since fix 6's merged run (`git diff b28b6e8 origin/main -- crates tests Cargo.lock Cargo.toml` is empty).
- **Probes on real cargo:** throwaway tests appended to `mgr_tests.rs` in this worktree only, run with `cargo test --offline -p morm-admin c7_probe -- --nocapture`, then reverted.
  - **Setup:** each case used a fresh fixture. Reusing one fixture across cases left the previous case's crate lines in `morm-mgr`, and the markers' hint rightly caught them. The app adds the dependency named and an example `demo` with the required feature shown. `shop` adds the dependency named and a model `shop_when_serde` behind `cfg(feature = "serde")`.
  - **Environment:** host `x86_64-unknown-linux-gnu`, cargo 1.99.1, the repository's `Cargo.lock`.

| Case | App | Shop | Required | Result |
|---|---|---|---|---|
| a | `syn = { version = "=3.0.10", optional = true }` | `syn = "=3.0.9"` | `syn/full` | stops on cargo's own "failed to select a version for `syn`", required by `morm-mgr-shop`, in the first, featureless `cargo metadata` run, with the markers' hint |
| b | `syn = "=3.0.10"` | `syn = { version = "=3.0.9", optional = true }` | `syn/full` | the same as a |
| c | both optional, `=3.0.10` and `=3.0.9` | | `syn/full` | the same as a: cargo resolves every member's optional dependencies for the lock file, so the workspace's own `cargo build` fails the same way |
| d | `syn = { version = "2", optional = true }` | `syn = { version = "3", optional = true }` | `syn/full` | passes (owner's answer (a); no morm crate behind syn, so no extra table) |
| e | `syn = "2"` | `syn = "3"` | `syn/full` | passes |
| f | `serde = { version = "1", optional = true }` | `[dev-dependencies] serde = { package = "serde_json", version = "1" }` | `serde/rc` | refused before cargo runs with the feature, naming both members, the key and both crates, with "Give the dependency another key in …/app/Cargo.toml" |
| g | `serde = { version = "1", optional = true }` | `[target.'cfg(windows)'.dependencies] serde = { version = "1.0.200", optional = true }` | `serde/rc` | passes; `shop_when_serde` is in the tables (the shop's `serde` feature is on, though the dependency isn't built for this host): the unused table the S28-18 notice describes |
| h | `serde = { version = "1", optional = true }` | `serde = { version = "1.0.200", default-features = false, features = ["derive"], optional = true }` | `serde/rc` | passes; `shop_when_serde` is in the tables, as the notice says |

- **Note on the probes:** with `=1.0.229`, the first try of case a, cargo updated the crates.io index in the default `CARGO_HOME`, since serde 1.0.229 is yanked; nothing was downloaded. The `syn` runs used `CARGO_NET_OFFLINE=true`.

## By reading the diff

- **`same_decl()`:** `(None, None) => a.source == b.source` drops the requirement comparison. A path dependency still needs the same path. A registry dependency beside a path one is still a different crate unless the featureless resolve joins them (choice 38, the owner's answer (a) on the patched case). A git dependency at another `rev`, `branch` or `tag` has another source string, so it's still refused as another crate, which it is to cargo.
- **The new test:**
  - It covers the brief's cases on real cargo: the refusal of `serde_json` under the key `serde` (message prefix, the other crate, the "another key" advice), then the four plain and optional pairings.
  - Each pairing asserts the shop's always-on models (`customer`, `order`). It also asserts that `shop_when_serde` is present exactly when the shop's side is optional, which pins S28-27's notice to the code.
  - The pairings reuse one fixture. That works because each later case's crate list is a superset of the one before.
- **README, the command-line notice:** "(another package, path or source)" matches the code.
- **README, the S28-18 notice:** "so another package is never added" holds, since only another package is refused and probes d, e, g and h add none. The rest of the new sentences match probes g and h and cargo's behaviour in d. "Nothing is lost" matches every probe.
- **R-0046:** the new parenthesis is accurate and complete for what the code accepts. It doesn't mention choice 38's resolve-joined case, which only ever accepts and is an implementation detail of "same crate".

## Findings

### S28-28 (nit; PR body, "Focused fix 6", S28-26 bullet): incompatible exact requirements stop in the featureless run, not with choice 37's hint

- **What's wrong:** the PR body says requirements cargo can't meet with one version (`=3.0.9` beside `=3.0.10`) "stop on cargo's own resolver error, with choice 37's hint". On real cargo they stop in the first, featureless `cargo metadata` run, whichever side is optional (probes a to c), because cargo resolves every member's optional dependencies for the lock file. That run adds the markers' hint, not choice 37's.
  - The markers' hint is conditional ("If cargo names a dependency of morm-mgr between …"). Cargo's message names the member, not `morm-mgr`, so it doesn't mislead.
  - The workspace's own `cargo build` fails the same way, so no valid workspace is stopped.
- **Behaves wrongly, loses data or misleads a user:** no; it's only in the record.
- **Recommended fix:** in the nit batch, reword the bullet to "stop on cargo's own resolver error in the first `cargo metadata` run, as the workspace's own build does".

### S28-29 (nit; `crates/morm-admin/src/mgr.rs`, doc comments of `same_decl()` and `required_features()`): "cargo unifies those to one version or stops"

- **What's wrong:** `same_decl()`'s comment says that for the same package from the same source, "cargo unifies those to one version or stops with its own resolver error". `required_features()`'s comment says the same in other words. A semver-incompatible pair (`"2"` beside `"3"`) does neither: cargo builds both versions (probes d, e). The README describes that case correctly, and it is the owner's answer (a).
- **Behaves wrongly, loses data or misleads a user:** no; it's a code comment, and the user-facing text is right.
- **Recommended fix:** in the nit batch, add "or, for semver-incompatible requirements, builds both (see the README's notice)".
