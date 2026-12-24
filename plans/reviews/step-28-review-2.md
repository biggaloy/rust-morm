# Step 28, review 2 (check): PR #29 at `16529c4`

Review 2 under "Review cap": a check of the changes since review 1's head, `git diff 6c3a7c9 origin/step-28-manifest` (fix rounds 1 and 2), not a second deep review. Read on the PR branch: `rules.md`, `contracts.md` › "Between `morm-mgr` and `morm-admin`", `steps/28-manifest.md` and its Reads list, and the changed parts of steps 35, 42 and 45. Read on `origin/main`: `reviews/step-28-review-1.md`, INDEX's step 28 entries from "Step 28 built" to "Step 28's focused fix 2", `briefs/step-28-fix-1.md` and `-fix-2.md`, and the PR body. The owner's answers are taken as settled: objects (a), S28-2 (a), and queries in binary crates (a). `plans/models/` wasn't read or run. Step 28 makes no Postgres claim.

## Summary

- **Blocks:** 4 (S28-10 to S28-13). Each one can still lose a model from the manifest **with no error**. A later diff would then plan to drop or retire that model's table, so each would make the library behave wrongly and could lose data. S28-12 also misleads users through the README notice.
  - **S28-10:** a crate with models that isn't a workspace member, such as a path dependency outside the workspace, a crate in a nested workspace, or a git or registry crate, is missing unless `morm-mgr` names it by hand. Nothing checks for it.
  - **S28-11:** a model behind a cargo feature is missing when a crate that doesn't depend on morm turns that feature on.
  - **S28-12:** a model in a target that morm-admin never builds under the cfg is missing, and the compile error never fires. That covers examples, a bin with `required-features`, and a cdylib-only or staticlib-only library. The README notice and R-0046 say every binary is refused.
  - **S28-13:** a line written by hand between `morm-mgr`'s `# morm-admin: crates` markers is deleted on the next build, and the crate's models go with it.
- **Nits:** 2 (S28-14, S28-15), for `plans/backlog.md`.
- **Ready to merge?** No. S28-10 to S28-13 need a fix round. S28-10 and S28-12 each have a choice for the owner, with a recommendation.
- **Review 1's findings, as fixed:**
  - **S28-1: fixed.** The build directory is `<target>/morm-mgr/<FNV-1a of workspace_root>/<form>`. The manifest carries `mgr_dir`, and `run` refuses a mismatch, also after canonicalising. It's tested on two projects that share one target directory, built A, B, A, and B's binary run for A is refused.
  - **S28-2 (a): fixed for workspace members.** On every build, the crate list is rewritten from `cargo metadata`: each member with a library that depends on morm, plus what `morm-mgr` names by hand outside the markers. A crate added later shows up (tested). A `[lib] name` override shows up under its library name (probe below). A renamed dependency in `morm-mgr` is used by its extern name. The bin check is in `__morm_register!` for both arms. A second morm is refused, naming both versions (tested). S28-10 to S28-13 are the gaps that remain.
  - **S28-3: fixed.** See "Rustflags" below.
  - **S28-4: fixed.** A missing `morm-mgr` and missing marker lines both name `init`. Exit 3 is recognised. The final "flag dropped" message names the form used and a likely cause (a rustc wrapper). A crash quotes `morm-mgr`'s stderr, and output that isn't a manifest names the `main` that `init` writes. `NOT_MGR` no longer contradicts what happened.
  - **S28-5: fixed.** `Ord` is derived on every owned type, and each sort ends with `then_with(|| a.cmp(b))`. The test registers tying models and queries in both orders and gets the same bytes.
  - **S28-6: fixed.** `Obj::new` refuses a repeated key, naming its path. It's tested at three levels, and every object goes through `Obj`.
  - **S28-7: fixed.** `contracts.md` lists the macro and its arms, `QueryMeta` and `ParamMeta`, `mgr_main`, format 1's keys (including `mgr_dir` and step 35's `objects`), the markers and `crates.rs`, the build directory, and the identity check.
  - **Objects (a):** written into R-0530 and step 35's deliverables, with a test obligation. R-0046 is narrowed.
  - **Queries in binary crates (a):** built in the `query` arm and tested in the fixture's app. R-0431 has the test obligation.
- **Choices 12 to 20:**
  - 12, 13, 14, 17, 18, 19 and 20 are sound.
  - 16 (a stale line for a deleted crate is left for the developer to remove) is sound and loud: `cargo metadata` fails and the message says what to do.
  - 15 says a model in an example is refused under the cfg. That is true only of a build morm-admin never runs (S28-12).
- **Changed requirement text:**
  - R-0045, R-0058, R-0530, R-0431 and the `contracts.md` lines say what the code does.
  - R-0046 says more than the code does: "every crate `morm-mgr` names itself, so a crate added later is never missed", and "a model or `sql!` query in a binary crate … is a compile error" (S28-10, S28-12).
  - Step 41 is at 179,953 of 180,000, as reported, and stays there with step 07's PR #30 merged in.

## Checks run

- **Plan checks on `16529c4`:**
  - `check_coverage.py --step 28 --code crates tests benches fuzz .github`: 1306 requirements, 340 test obligations, 0 problems. Plain: the same.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap (41-rolling at 179,953).
  - `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- **CI on `16529c4`:** green on push (run 51505180660) and on pull request (run 51505191707), with 52 checks passing.
- **Merging:**
  - `gh pr view 29`: MERGEABLE, CLEAN. `git merge-tree` against `origin/main` is clean.
  - Against step 07's `origin/step-07-views` (`6e2f104`), it's also clean.
  - On that merged tree: `budget.py` 0 over the cap (41 at 179,953), `check_coverage.py` 1307 requirements, 342 obligations, 0 problems, and `check_step_refs.py` 0 gaps.
- **CI time:**
  - In the `unit` job, morm-admin's 9 `mgr` tests took 24.6 s of a 2 min 16 s job.
  - The `features` job (4 min 17 s) is the run's longest, so `unit` isn't on the critical path.
  - Locally, with a warm shared target, a further fixture build took about 1 s.
  - **Reasonable; no trim needed.** The shared `build.target-dir` means the fixture's dependencies build once per form, not once per test.
- **Probes on real cargo.** These were throwaway tests appended to `mgr_tests.rs` in this worktree only, run with `cargo test --offline --locked -p morm-admin review2_probe`, then reverted, with their projects under `target/mgr-tests/` deleted. Each called `manifest_with` on a copy of the fixture with one or more changes:

| Case | Result |
|---|---|
| A member with `[lib] name = "other_name"` | `use other_name as _;` written; model present |
| A non-member path dependency of `shop` (its own `[workspace]`) that `shop` re-exports a function from | model present (the linker keeps it only because it's referenced) |
| A non-member path dependency of `shop`, not referenced | **model missing, no error** (S28-10) |
| `shop`'s model under `#[cfg(feature = "extra")]`, turned on by a bin package that doesn't depend on morm | **missing, no error** (S28-11) |
| A model in `shop/examples/demo.rs` | **missing, no error** (S28-12) |
| A model in a bin with `required-features = ["tool"]` | **missing, no error** (S28-12) |
| A model in a member whose `crate-type = ["cdylib"]` | **missing, no error** (S28-12) |
| A non-member crate named by hand **between** the markers, with its `use` in `crates.rs` | the line is **deleted**, and the model is **missing** after that build (S28-13) |
| The same line written **above** the begin marker | kept; model present |

- **Rustflags (choice 13 and the `NO_CFG_EXIT` retry):**
  - **With either variable set:** when `CARGO_ENCODED_RUSTFLAGS` or `RUSTFLAGS` is set, even empty, cargo reads no config rustflags, and the flag is appended to the variable. This is what the developer's own build sees.
  - **Otherwise, `build.rustflags` first:** cargo joins it with the config's `build.rustflags` and `CARGO_BUILD_RUSTFLAGS`.
  - **Then the target form:** cargo drops `build.rustflags` only when target rustflags apply, and the developer's own build drops it then too. In that case `morm-mgr` exits 3 and the retry uses `target.'cfg(all())'.rustflags`, which cargo joins with every applicable target table and `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`.
  - **Nothing the developer set is dropped,** beyond what cargo drops in their own build, and a flag that still doesn't arrive fails loudly.
  - **A bin model with target rustflags:** the build form's bin build has no cfg and passes, and the target form then refuses the model. So the bin check holds under the retry.
  - **Tests:** the 9-case matrix and the fixture under `target.<triple>.rustflags` cover it on real cargo.
- **Two morm-admin runs racing:**
  - Both runs compute the same list from the same metadata, so they write the same bytes.
  - `cargo build`'s lock on the build directory serialises the builds.
  - `write_if_changed` writes in place, with truncate then write. A run, or `cargo metadata`, reading `morm-mgr`'s `Cargo.toml` in that window sees an empty or short file and fails loudly, with a misleading "no marker lines" message. This happens only on a build where the list changes. A short read that still holds both markers could, in principle, write back a cut tail (S28-15).
- **Corrupting `Cargo.toml`:** only the text between the first begin and end markers is replaced. Head and tail are kept byte for byte, and CRLF markers are matched. Paths are TOML basic strings with `"` and `\` escaped. Control characters aren't escaped (S28-15).

## Findings

### S28-10 (blocks; R-0046; an owner choice): a crate with models outside the workspace is missing unless named by hand

- **Files:** `crates/morm-admin/src/mgr.rs`, `plan()` (`for p in members...`); R-0046; the README notice ("nothing else is needed").
- **What's wrong:**
  - The crate list covers workspace members only. Models are missing from the manifest, with no error, when they're in any of these crates that nothing in `morm-mgr`'s graph references by symbol:
    - a path dependency outside the workspace,
    - a crate in a nested workspace,
    - a crate removed from `members` but still used by path,
    - a git or registry crate of shared models.
  - The only way to keep such a crate is to name it in `morm-mgr`'s `Cargo.toml` outside the markers and in `crates.rs`. But `crates.rs` is rewritten and says "Don't edit it", so a `use` must go in `main.rs`.
  - No step, requirement or README line says this, and the README tells the user "nothing else is needed".
  - R-0046 says "no central list to maintain" and "so a crate added later is never missed". For these crates, there still is a list to maintain.
- **Behaves wrongly, can lose data:** yes, silently, as in S28-2.
- **Evidence:** probe rows 2 and 3. The same non-member crate is present when `shop` re-exports a function from it, and missing when it doesn't.
- **Options:**
  - **(a) List every crate in the resolved graph.** Every package reachable from a workspace member's normal dependencies, with a library, that depends on `morm-mgr`'s morm. Write each with its source: `path` for a path source, `version = "=x.y.z"` for a registry, and `git` with `rev` for git, all pinned by the lock file.
  - **(b) Refuse such a crate before building,** unless `morm-mgr` names it outside the markers. The error names the crate and the two lines to add.
- **Recommendation: (a),** with (b) for any source morm-admin can't write. That keeps R-0046's "no central list". Test with a non-member path crate that nothing references.

### S28-11 (blocks; R-0046): a model behind a cargo feature is missing when a crate without morm turns the feature on

- **File:** `crates/morm-admin/src/mgr.rs`, `write_crates` (`{name} = {{ path = ... }}`, default features only) and `plan()`'s `bins`, which only covers packages that depend on morm directly.
- **What's wrong:**
  - `morm-mgr` depends on each crate with default features.
  - The only extra features that reach its build come through feature unification with the crates in the same `cargo build`: `morm-mgr`'s dependencies and the bins that depend on morm directly.
  - Suppose the app binary depends only on `shop` with `features = ["extra"]`, and has no direct morm dependency. That is common, since its models and queries come from `shop`. Then `shop`'s models under `#[cfg(feature = "extra")]` are in the app but not in the manifest.
- **Behaves wrongly, can lose data:** yes, silently.
- **Evidence:** probe row 4.
- **Recommended fix:**
  - Write each crate's line with the features `cargo metadata`'s `resolve.nodes[].features` gives it: the workspace-wide unification that `cargo build --workspace` uses. For example, `shop = { path = "../shop", default-features = false, features = ["default", "extra"] }`, or just the resolved list.
  - Add a test with a bin that has no morm dependency turning on a feature.
  - Add a "use this when" line, or a README notice, for features that are turned on only by `--features` on the command line, which morm-admin can't know about.

### S28-12 (blocks; R-0046, README, choice 15; an owner choice): targets morm-admin never builds under the cfg skip the compile error, and their models are missing

- **Files:** `crates/morm-admin/src/mgr.rs`: `build()` runs `cargo build --bins -p ...`, and `plan()`'s `lib` covers only kinds `lib`, `rlib` and `dylib`. Also R-0046, the README notice, and the PR body's choice 15.
- **What's wrong:** the compile error only fires in a build morm-admin runs. Three kinds of target are never built under the cfg:
  - **Examples.** `--bins` doesn't build them.
  - **A bin with `required-features`.** Cargo skips it when those features are off, and says nothing.
  - **A library whose `crate-type` is only `cdylib` or `staticlib`.** It isn't listed, since `morm-mgr` can't link it, and it isn't built. A library doesn't set `CARGO_BIN_NAME` in any case.
  - Models in all three are left out of the manifest with no error, and so are `sql!` queries from step 45.
  - The README notice says morm-admin builds `morm-mgr` "beside every binary crate that depends on morm", and that each model there is a compile error. R-0046 says the same of "a binary crate". Choice 15 says an example is refused.
- **Behaves wrongly, can lose data, misleads a user:** yes to all three, through the README notice.
- **Evidence:** probe rows 5 to 7. Each `manifest_with` succeeded without the model.
- **Options:**
  - **(a) Build them too.** Add `--examples` for member packages that depend on morm (as a normal or dev dependency). Build each `required-features` bin with its features (`--features pkg/feat`). Refuse a morm-dependent member with no `lib` or `rlib` crate type before building, saying to add `"rlib"` to its `crate-type`.
  - **(b) Refuse them up front from `cargo metadata`,** without building: any example, any `required-features` bin, or any cdylib-only crate in a package that depends on morm. That is broader: it stops projects whose examples have no models.
  - **(c) Narrow the README notice and R-0046** to the bins morm-admin builds, and add a loud notice for the rest. Not recommended: the loss is silent.
- **Recommendation: (a).** Test each of the three cases on the fixture, and correct choice 15 in the PR body.

### S28-13 (blocks; R-0046, choice 12's rewrite): a hand-written line between the markers is deleted, and its models with it

- **File:** `crates/morm-admin/src/mgr.rs`, `plan()` (the `written` set) and `write_crates`.
- **What's wrong:**
  - Every key between the markers counts as morm-admin's own and is replaced with the members' list.
  - A developer who adds a crate there, the obvious place since that's where the crate list is, has the line deleted on the next manifest build. `write_crates` also rewrites `crates.rs`, so the `use` goes too, and the crate's models are missing from that build on.
  - The `Cargo.toml` comment ("morm-admin writes the lines between these two") is the only guard, and nothing is reported.
  - Comments and other lines between the markers are lost the same way. That's harmless in itself, but it's a hand-written line lost.
- **Behaves wrongly, can lose data:** yes, silently.
- **Evidence:** probe row 8. "toml still has line: false", and the model was missing. The same line above the begin marker is kept (row 9).
- **Recommended fix:**
  - Before rewriting, compare what's between the markers with what morm-admin wrote last time. Any key there that isn't a crate morm-admin would write, and any line that isn't a `name = { path = ... }` line, makes morm-admin stop and name the line, saying to move it above the begin marker.
  - With S28-10 (a), a non-member crate there is one morm-admin lists itself, so only foreign lines stop.
  - Add a test.

### S28-14 (nit; PR body)

- Choice 15 says "a model in an example is refused under the cfg too". morm-admin never builds examples (S28-12). Correct it with S28-12's fix.

### S28-15 (nit; hardening, for the backlog)

- **The rewrite:** `write_if_changed` truncates and rewrites `morm-mgr`'s `Cargo.toml` and `crates.rs` in place. A second morm-admin run, a `cargo metadata` call, or an editor's rust-analyzer reading the file at that moment sees an empty or short file. The read fails loudly, with a misleading "no marker lines" message. Writing a temporary file beside it and renaming it over the original closes the window.
- **Path escaping:** `toml_str` doesn't escape control characters, so a path holding one, such as a newline, which is legal on Unix, writes an invalid `Cargo.toml`. `cargo metadata` then fails loudly. Escape `\u00XX` for U+0000 to U+001F and U+007F, except tab.
