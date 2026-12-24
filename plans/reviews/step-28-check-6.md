# Step 28, focused check 6 (fix 5): PR #29 at `3cbfb97`

A focused check under "Review cap", on fix 5 only: `git diff 98cd85d origin/step-28-manifest`. Read: `reviews/step-28-check-5.md`, INDEX Decisions "Step 28's check 5 choices", `briefs/step-28-fix-5.md`, R-0046 on the branch, and the PR body's "Focused fix 5" section (choices 36, 37). Settled owner decisions and the queued nits (S28-8, S28-9, S28-20, S28-21, S28-25) aren't raised again. `plans/models/` wasn't read or run. Step 28 makes no Postgres claim.

## Summary

- **Blocks:** 2 (S28-26, S28-27).
  - **S28-26:** choice 36's untested claim doesn't hold. `serde = "1"` beside `serde = "1.0.200"` passes only when neither is optional. When either side is optional, which is the usual way a required feature turns a dependency on, the same crate is refused as "a different crate", though cargo builds it.
  - **S28-27:** the README's new sentence says another member's dependency on the same crate "only gets the feature the binary already turns on". When that dependency is optional, cargo also turns it on, with the member's implicit feature of that name, so a model behind `cfg(feature = "<key>")` there joins the manifest though the app's build never declares it.
- **Nits:** none.
- **Fixed as decided:** S28-23 (a) for a different crate, plain and optional, naming both members, the key and both crates; the markers' hint is gone from a run with the required features on; S28-24's test proves choice 35. Nothing found loses a model or data.
- **Ready to merge?** No, on S28-26 and S28-27. Both are small: one comparison in `required_features()` with a test, and one README clause.

## Checks run

- **Plan checks on `3cbfb97`:**
  - `check_coverage.py --step 28 --code crates tests benches fuzz .github`: 1306 requirements, 340 test obligations, 0 problems. Plain: the same.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap (41-rolling at 179,953).
  - `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- **CI on `3cbfb97`:** green on push (run 51525587880) and on pull request (run 51525598554).
- **Tests:** `cargo test --offline --locked -p morm-admin mgr` on the branch: 19 passed, the two new ones included.
- **Merging with origin/main (`75f1802`):**
  - `gh pr view 29`: MERGEABLE, CLEAN.
  - `git merge-tree --write-tree origin/main origin/step-28-manifest` is clean (tree `4de4fac`).
  - On that merged tree: `budget.py` 0 over the cap (41 at 179,953); `check_coverage.py` with `--step 28 --code ...` and plain 1307 requirements, 342 obligations, 0 problems; `check_step_refs.py` 0 gaps; `decisions_by_step.py` 371 Decisions, 989 bindings, 0 gaps.
  - `cargo test --offline --locked -p morm-admin mgr` on that merged tree: 19 passed. Main has changed no code since check 5's merged run (`git diff 38a267c origin/main -- crates tests Cargo.lock Cargo.toml` is empty).
- **Probes on real cargo:** throwaway tests appended to `mgr_tests.rs` in this worktree only, run with `cargo test --offline -p morm-admin c6_probe -- --nocapture`, then reverted. Each called `manifest_with` on a fresh copy of the fixture. The app adds the dependency named and an example `demo` with `required-features = ["serde/rc"]` (or `["rx/extra"]`); `shop` adds the dependency named. `serde` resolves to 1.0.230 from the repository's `Cargo.lock`. Host `x86_64-unknown-linux-gnu`, cargo 1.99.1.

| Case | App | Shop | Result |
|---|---|---|---|
| a | `serde = "1"` | `serde = "1.0.200"` | passes (the featureless resolve maps both keys to one package) |
| b | `serde = { version = "1", optional = true }` | `serde = "1.0.200"` | **refused**: "morm-mgr-app's example demo requires `serde/rc`, a feature of its dependency `serde` (serde ^1 from registry+…crates.io-index), but morm-mgr-shop also has a dependency `serde`, on serde ^1.0.200 from registry+…crates.io-index, … the manifest build would stop on cargo's resolver error, or build a crate the app doesn't. Give the dependency another key in …/app/Cargo.toml". In the same project `cargo metadata --features serde/rc` succeeds and `cargo build -p morm-mgr-app --example demo --features serde/rc` builds (S28-26) |
| c | `serde = "1"` | `serde = { version = "1.0.200", optional = true }` | **refused**, the same message; `cargo metadata --features serde/rc` succeeds (S28-26) |
| d | both optional, `"1"` and `"1.0.200"` | | **refused**, the same message (S28-26) |
| e | `serde = { version = "1", default-features = false }` | `serde = "1"` | passes |
| f | `rx = { package = "morm-mgr-rx", path = "../rx" }`, example requires `rx/extra` | `rx = { …same path…, optional = true }`, and `#[cfg(feature = "rx")]` model `shop_when_rx` in `shop`'s lib | passes, tables include `shop_when_rx`. `cargo metadata --features rx/extra` resolves `morm-mgr-shop` with features `["rx"]`; `cargo tree -p morm-mgr-app -e features --features rx/extra -i morm-mgr-shop` shows the app's build has only `default` (S28-27) |

- **By reading the code:**
  - **The refusal (`required_features()`).** For each required `dep/feature`, every other member's dependency of key `dep`, of any kind and platform, is refused unless `same_decl` (same package and path, or same package, source and version requirement) or `resolved()` maps both members' `dep` to one package id. `resolved()` reads the first, featureless `cargo metadata` run, where an optional dependency that's off has no edge, so for an optional dependency on either side only `same_decl` is left, and it compares the version requirement as text. That is S28-26.
  - **The hint (choice 37).** `metadata_run()` adds the markers' hint only when `features` is empty, the first run, where a stale line between the markers would stop cargo; the runs with the required features get a hint about keys instead. The test's `rx2/missing` case confirms it, and choice 31's and the new refusal both run before any run with features.
  - **The `?` branch** of S28-25 is unchanged (queued).

## The other checks

- **S28-23 (a):** fixed as decided for a different crate. The test covers the same path passing, another crate under the key refused plain and optional, before cargo runs, naming `morm-mgr-app`'s example, `rx`, `morm-mgr-rx at …` and `morm-mgr-shop`'s `morm-mgr-other at …`, without the markers' hint; the renamed key builds with both crates' models; a feature cargo rejects gets no markers' hint. The compatible-version case isn't tested (S28-26).
- **S28-24:** the new test proves choice 35. A member `opt` with `morm = { workspace = true, optional = true }`, `orm = ["dep:morm"]` and a bin requiring `orm` builds the manifest; with a model in the bin, the manifest build stops with "building morm-mgr-opt's binary ormtool with its required features (orm) and --cfg morm_mgr", and cargo's stderr for that bin has "model `M` is in a binary crate".
- **R-0046:** says what the code does: both required-feature refusals, before `cargo metadata` runs with the feature, naming the members, the key and the crates. It says "a different crate", which is the intent; S28-26 is the code refusing the same crate, not R-0046's wording. `manifest.json`'s `text` and `block` match the step file.
- **The command-line notice:** its new sentence says what the code does, but its parenthesis "(another package, path, source or version)" counts another version requirement as a different crate, which is S28-26's behaviour, not the owner's choice (a), which refuses only a different crate. It changes with S28-26's fix.
- **The S28-18 notice:** its new sentence is wrong in one clause (S28-27).

## Findings

### S28-26 (blocks; R-0046, choice 36, README): the same crate under the same key is refused when either side is optional

- **File:** `crates/morm-admin/src/mgr.rs`, `required_features()`, `same_decl()`, `resolved()`; the command-line notice in `README.md`.
- **What's wrong:**
  - The owner's choice (a) refuses a key "another member uses for a different crate", and choice 36 says `serde = "1"` beside `serde = "1.0.200"` passes. It does only while both are plain dependencies. `resolved()` reads the featureless run, where an optional dependency that's off has no edge, so `same_decl()` decides alone, and it compares the version requirement as text: `^1` isn't `^1.0.200`.
  - A required `dep/feature` is the usual way a binary turns an optional dependency on (case b). Another member with a plain dependency of that key on the same crate at another requirement, `serde` being the common one, stops the manifest build.
  - The message then says something false: that cargo "would stop on cargo's resolver error, or build a crate the app doesn't". Cargo resolves both to serde 1.0.230 and builds the example.
  - The README's "(another package, path, source or version)" documents the refusal of another version, not the owner's choice.
- **Behaves wrongly, misleads a user:** yes. It refuses a valid workspace, and the message misstates why. No model or data is lost, and the stop is loud, with a way out (another key).
- **Evidence:** probe cases b, c and d.
- **Recommended fix:** count two registry or git dependencies of the same package from the same source as the same crate, whatever their version requirements, and leave a requirement cargo can't unify to cargo's resolver error, which choice 37's hint already explains. Or resolve the key from the run that has the features on, which needs a second pass. Drop "or version" from the notice's parenthesis. Add case b (and c) as tests.

### S28-27 (blocks; README, the S28-18 notice): an optional dependency on the same crate is turned on, with its member's feature

- **File:** `README.md`, the S28-18 notice's new sentence.
- **What's wrong:** the sentence ends "another member's dependency of that key on the same crate only gets the feature the binary already turns on". When that member's dependency is optional, cargo also turns it on, and with it the member's implicit feature of that key. Code behind `cfg(feature = "<key>")` in that member, a model included, is then in the manifest, though the app's own build leaves the feature off. The crate itself is already in the graph, so "such a crate is never added" holds; the feature clause doesn't.
- **Misleads a user:** yes. The notice tells the developer which unused tables can appear, and this one isn't among them. No model or data is lost; the cost is an unused table, as the notice's "When it's right" says.
- **Evidence:** probe case f.
- **Recommended fix:** replace the clause: another member's dependency of that key on the same crate gets that feature too, and if it's optional, cargo turns it on there, with that member's feature of that name, so a model behind it is in the manifest and its table is created unused. Optionally add case f to the S28-23 test. (Refusing an optional same-crate dependency instead would be a new choice for the owner; the notice's cost is the same kind the S28-18 notice already accepts, so the wording fix is the recommendation.)
