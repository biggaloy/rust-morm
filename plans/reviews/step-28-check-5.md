# Step 28, focused check 5 (fix 4): PR #29 at `98cd85d`

A focused check under "Review cap", on fix 4 only: `git diff b926dfd origin/step-28-manifest`. Read: `reviews/step-28-review-3.md`, INDEX Decisions "Step 28's review 3 choices", `briefs/step-28-fix-4.md`, R-0046 on the branch, and the PR body's "Focused fix 4" section (choices 29 to 35). Settled owner decisions and the queued nits (S28-8, S28-9, S28-20, S28-21) aren't raised again. `plans/models/` wasn't read or run. Step 28 makes no Postgres claim.

## Summary

- **Blocks:** 2 (S28-23, S28-24).
  - **S28-23:** choice 30 passes a binary's or example's required `dep/feature` to `cargo metadata` for the whole workspace, so cargo applies it to every member with a dependency of that key. When another member's dependency of that key is a different crate without the feature, a valid workspace is stopped by cargo's resolver error, with a hint that doesn't apply. When it's an optional dependency, cargo turns it on, which the new notice doesn't name. Choice 31's refusal covers only a key that is a member's name.
  - **S28-24:** choice 35 works on a probe but has no test, and it is what keeps a model in such a binary from being lost silently.
- **Nits:** 1 (S28-25), for `plans/backlog.md`.
- **Fixed as decided:** S28-16 (b), S28-17 (a), S28-18 and S28-19, each on real cargo (below). Nothing found loses a model silently.
- **Ready to merge?** No, on S28-23 and S28-24. Both are small: S28-23 is one more refusal like choice 31's plus a README line (an owner choice, recommendation below), S28-24 one test. Neither loses data.

## Checks run

- **Plan checks on `98cd85d`:**
  - `check_coverage.py --step 28 --code crates tests benches fuzz .github`: 1306 requirements, 340 test obligations, 0 problems. Plain: the same.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap (41-rolling at 179,953).
  - `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- **CI on `98cd85d`:** green on push (run 51521055640) and on pull request (run 51521067959).
- **Tests:** `cargo test --offline --locked -p morm-admin mgr` on the branch: 17 passed, the two new ones included.
- **Merging with origin/main (`38a267c`, step 07's PR #30 merged):**
  - `gh pr view 29`: MERGEABLE, CLEAN.
  - `git merge-tree --write-tree origin/main origin/step-28-manifest` is clean (tree `e1fe58d`).
  - On that merged tree: `budget.py` 0 over the cap (41 at 179,953), `check_coverage.py` with `--step 28 --code ...` and plain 1307 requirements, 342 obligations, 0 problems, `check_step_refs.py` 0 gaps, `decisions_by_step.py` 366 Decisions, 978 bindings, 0 gaps.
  - `cargo test --offline --locked -p morm-admin mgr` on that merged tree: 17 passed. Step 07's macro changes don't affect the fixture.
- **Probes on real cargo:** throwaway tests appended to `mgr_tests.rs` in this worktree only, run with `cargo test --offline --locked -p morm-admin c5_probe -- --nocapture`, then reverted. Each called `manifest_with` on a fresh copy of the fixture with the changes below; "ext" crates are path crates outside the workspace with a `[workspace]` of their own. Host `x86_64-unknown-linux-gnu`, cargo 1.99.1.

| Case | Result |
|---|---|
| `.cargo/config.toml` has `build.target = "x86_64-pc-windows-msvc"`; `shop` has `[target.'cfg(windows)'.dependencies]` on an ext crate with a model | refused before building: "morm-mgr-plat 0.1.0 (…) depends on morm, but this workspace reaches it only through morm-mgr-shop's dependency on morm-mgr-plat under `[target.'cfg(windows)'.dependencies]`, which cargo doesn't build for this host (x86_64-unknown-linux-gnu) … Make that dependency unconditional, …" |
| `shop` has `[target.x86_64-unknown-linux-gnu.dependencies]` on one model crate and `[target.'cfg(all(unix, target_os = "linux"))'.dependencies]` on another | both listed, both models in; nothing refused |
| `shop` depends on `hm` plainly, and under `cfg(windows)` on `wf`, which turns on `hm`'s features `extra` (a model behind `cfg(feature)`) and `withopt` (`dep:hopt`, a model crate) | not refused; `hm` is listed with `features = ["extra", "withopt"]`, `hopt` is listed, both models in. Choice 34 holds: `--filter-platform` already has those features on, and the S28-18 notice covers it |
| The app depends on a proc-macro `pm` and on `pmdep` (a model crate), and `pm` depends on `pmdep` too | `pmdep` listed, its model in; `pm` not listed (S28-19's second half) |
| The app depends on a proc-macro whose only dependency is a model crate under `cfg(windows)` | not refused, not listed (a proc-macro's dependencies aren't followed in either graph) |
| A new member `tools` with no morm dependency has a bin with `required-features = ["admin"]`, `admin = ["dep:adm"]`, `adm` a model crate; the app has an optional model crate `rx` behind `rxf` and a bin requiring `["rxf", "morm-mgr-rx/extra"]` | `adm` listed, `rx` listed with `features = ["extra"]`, both models in |
| The same, with `morm-mgr-rx?/extra` | cargo itself rejects the manifest: "optional dependency with `?` is not allowed in required-features" (S28-25) |
| A new member whose `morm` is optional behind `orm`, with a bin requiring `orm` that declares a model (choice 35) | the bin is built under the cfg with `orm` and stops with the model's compile error, naming the bin and its features. Not tested in the PR (S28-24) |
| The app has `rx = { package = "morm-mgr-rx", … }` and an example requiring `rx/extra`; `shop` has `rx = { package = "morm-mgr-other", … }`, a crate with no `extra` feature | **refused**: `cargo metadata --features rx/extra` fails, "package `morm-mgr-shop` depends on `morm-mgr-other` with feature `extra` but `morm-mgr-other` does not have that feature", followed by morm-admin's hint to delete the lines between `morm-mgr`'s markers. `cargo build -p morm-mgr-app --example demo --features rx/extra` in the same project builds (S28-23) |
| The same, with `shop`'s `rx` an optional dependency on another crate that has `extra` | `cargo metadata --features rx/extra` turns on `shop`'s feature `rx` and puts that crate in the graph with `extra` on (S28-23) |

- **By reading the code:**
  - **The platform refusal (S28-16).** `plan()` walks the every-platform graph from the same roots, by normal dependencies and not into a proc-macro's. A crate that depends on morm there is refused unless the host's walk reaches it and its host dependencies include morm. So a crate is refused only if it depends on morm in the every-platform graph and the host graph either doesn't reach it or doesn't give it morm; dev-, build- and proc-macro-only paths aren't walked, so they can't refuse anything. The fixture, the eight earlier tests and the host-triple and `cfg(unix)` probes pass unrefused.
  - **The walk (S28-19).** Breadth-first, and a package with a `proc-macro` target is recorded but its dependencies aren't queued. Another path to the same crate still reaches it, as the probe shows.
  - **Required features (S28-17).** The first host run reads the targets; a second host run and the every-platform run carry the union. A package's own feature goes as `<package>/<feature>`, a dependency's as written. The member-name refusal (choice 31) is exact: it fires only when the key is a member's name and the key's package isn't that member.
  - **The second-morm check** now also runs on the every-platform graph. It can only refuse more, and loudly.

## The other checks

- **S28-18, the README notice:** loud (bold lead sentence, "When it's right", "What you give up", "How to proceed"), and accurate for dev-dependencies, build-dependencies, proc-macros and other platforms (the probe confirms the last). It misses the required-features case of S28-23.
- **The other README changes:** the binary notice's added clauses (for this host, not a proc-macro's dependencies, required features on), the command-line notice's two sentences on required features and the member-name refusal, and the new platform notice all say what the code does. The platform notice names the cross-compile case, which the probe confirms.
- **R-0046** says what the code does and nothing more: the host graph, not a proc-macro's dependencies, required features on, and the platform refusal "before building, naming them and that platform". It doesn't list choice 31's refusal; S28-23's fix covers that.
- **Choice 35:** needs a test (S28-24).

## Findings

### S28-23 (blocks; R-0046, README, choice 30; an owner choice): a required `dep/feature` reaches every member with a dependency of that key

- **File:** `crates/morm-admin/src/mgr.rs`, `required_features()` and `metadata()`.
- **What's wrong:**
  - Choice 30 passes a dependency's required feature to `cargo metadata --features` as written. Cargo applies `dep/feature` to every member with a dependency whose key is `dep`, not only to the binary's package. Cargo can't name the package either: `--features morm-mgr-app/rx/extra` is refused ("multiple slashes in feature").
  - **A valid workspace is stopped.** Say another member has a dependency with the same key on a different crate that lacks the feature. Then `cargo metadata` fails with a resolver error naming that member and crate. morm-admin adds its hint about deleting `morm-mgr`'s lines between the markers, which doesn't apply. The project is valid: cargo builds the example with `--features rx/extra`. The README says nothing about this stop.
  - **A crate the app doesn't build is added.** When that dependency is optional in the other member, `dep/feature` turns it on there. Its crate joins the graph and is listed, and its models get tables the app never declares. That's the "unused table" cost, but the S28-18 notice, which choice 30 points to, names only dev-dependencies, build-dependencies, proc-macros and other platforms.
  - Choice 31's refusal covers the one same-key case where the key is a member's name, not these.
- **Behaves wrongly, misleads a user:** yes. It stops a valid workspace with a misleading hint, and in the optional case the README doesn't say why a table appears. No model is lost and no data is lost.
- **Evidence:** the last two probe rows.
- **Options:**
  - **(a) Refuse before cargo runs, with a README line.** When a required `dep/feature` names a key that another member also uses for a different package, refuse it as choice 31 does. Name both members and the key, and say to give the dependency another key in the binary's package. The S28-18 notice also names "a binary's or example's required `dep/feature`, which cargo turns on for every member with a dependency of that key", including an optional one. R-0046 lists both required-feature refusals.
  - **(b) Keep the workspace-level list, and only explain:** when `cargo metadata --features` fails, say that the required features were applied to every member and which feature did it, and add both cases to the README. It still stops a valid workspace.
  - **(c) Refuse every required `dep/feature` whose key another member also uses,** whether or not it's the same package. Simpler, but it refuses common cases that are harmless, such as two members both depending on `serde`.
- **Recommendation: (a).** It's the same rule as choice 31, applied before cargo, so the developer gets a clear message. Add both probe cases as tests.

### S28-24 (blocks; tests, choice 35): a member whose morm dependency only a required feature turns on has no test

- **File:** `crates/morm-admin/src/mgr_tests.rs`.
- **What's wrong:** choice 35 says such a member's binaries and examples are built under the cfg, "not tested on its own". It's the only guard for a model declared in such a binary. Without it the model would be silently left out of the manifest, since `morm-mgr` can't link a binary. A later change to how the host graph is read could undo it unseen.
- **Behaves wrongly:** no, today. The probe row shows the bin stops with the model's compile error, naming the bin and its features. The finding is the missing test.
- **Recommended fix:** add the probe as a test. That's a member with `morm = { optional = true }`, `orm = ["dep:morm"]`, and a bin requiring `orm` that declares a model. Assert the error names the bin and `(orm)`.

### S28-25 (nit; PR body, code comment)

- Choice 30, and `required_features()`'s `trim_end_matches('?')`, handle `dep?/feature`. But cargo rejects `?` in `required-features` ("optional dependency with `?` is not allowed in required-features"), so that branch never runs. Correct choice 30's record and drop the `?` handling, or say why it stays.
