# Step 28, review 3 (the last review): PR #29 at `b926dfd`

Review 3 under "Review cap", on fix round 3: `git diff 16529c4 origin/step-28-manifest`. Read: `reviews/step-28-review-2.md`, INDEX Decisions from "Step 28's review 2" to "Step 28's fix 3 question", `briefs/step-28-fix-3.md`, R-0046 on the branch, and the PR body's "Fix round 3" section (choices 21 to 28). The owner's answers are settled, including (a) on features only a dev-dependency turns on. Queued nits S28-8 and S28-9 aren't raised again. `plans/models/` wasn't read or run. Step 28 makes no Postgres claim.

## Summary

- **Blocks:** 4 (S28-16 to S28-19).
  - **S28-16 (an owner choice):** a crate with models reached only through another platform's dependency is left out, with no error (choice 22's `--filter-platform`).
  - **S28-17 (an owner choice):** a crate with models turned on only by a binary's `required-features` is left out, with no error. morm-admin builds that binary with those features, but doesn't list the crate.
  - **S28-18:** the README sentence on dev-dependency features doesn't say what the owner's answer (a) asked for. It also leaves out build-dependencies and proc-macros, whose features count the same way.
  - **S28-19:** a crate reached only through a proc-macro's dependencies is listed. Its models end up in the manifest although the app never links them.
- **Nits:** 3 (S28-20 to S28-22), for `plans/backlog.md`.
- **Ready to merge?** No. S28-16 and S28-17 can each lose a model silently, so a later diff would drop its table. Each needs the owner's choice, with a recommendation below. S28-18 and S28-19 are small fixes. Under the review cap, all four go to the owner: fix now with a focused check, or queue with a loud README notice.
- **Fixed as decided:** S28-10 (a), S28-11, S28-12 (a), S28-13, S28-14 and S28-15. Each case the brief names was tried on real cargo, and the results are below. Only S28-16 and S28-17 still lose a model silently.

## Checks run

- **Plan checks on `b926dfd`:**
  - `check_coverage.py --step 28 --code crates tests benches fuzz .github`: 1306 requirements, 340 test obligations, 0 problems. Plain: the same.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap (41-rolling at 179,953).
  - `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- **CI on `b926dfd`:** green on push (run 51510329529) and on pull request (run 51510337821). The round's earlier runs were cancelled, apart from one failed push run on `70e21fa`, which later commits superseded.
- **Merging:**
  - `gh pr view 29`: MERGEABLE, CLEAN.
  - `git merge-tree` against step 07's `origin/step-07-views` (`6afd174`) is clean (tree `da4d9fd`).
  - On that merged tree: `budget.py` 0 over the cap (41 at 179,953), `check_coverage.py` 1307 requirements, 342 obligations, 0 problems, `check_step_refs.py` 0 gaps, and `decisions_by_step.py` 0 gaps.
- **Probes on real cargo:** throwaway tests appended to `mgr_tests.rs` in this worktree only, run with `cargo test --offline --locked -p morm-admin review3_probe`, then reverted. Each called `manifest_with` on a copy of the fixture, or of the small workspace, with the changes below. The git cases used a cargo home in the scratch directory and `file://` repositories. "ext" is a path crate outside the workspace with a `[workspace]` of its own.

| Case | Result |
|---|---|
| `shop` has `[target.'cfg(windows)'.dependencies]` on an ext crate with a model, and `cfg(unix)` on another | the unix model is present; **the windows model is missing, with no error** (S28-16) |
| `billing` has a renamed dependency (`rn = { package = "morm-mgr-ren", path = ... }`) | `morm-mgr-ren = { path = "../ext/ren", ... }` and `use morm_mgr_ren as _;` are written; model present |
| `billing` depends on two versions of `dupmodels` (0.1.0 and 0.2.0), each renamed | `dupmodels-1` and `dupmodels-2` are written with `package =`; both models present; a second run is unchanged and passes the hash check |
| `shop` has optional dependencies: one behind `withopt = ["dep:opt"]`, one with an implicit feature, both turned on by a bin with no morm dependency; and a third that nothing turns on | the two that are turned on are listed and their models are present; `shop`'s line carries `features = ["morm-mgr-opt2", "withopt"]`; the third isn't listed |
| `shop` has a build-dependency with a model | not listed (right: build scripts aren't the app) |
| The app depends on a proc-macro that depends on morm and on an ext crate with a model | the proc-macro isn't listed (right, choice 27); **the proc-macro's dependency is listed and its model is in the manifest**, though the app never links it (S28-19) |
| `billing` depends on a `crate-type = ["dylib"]` crate | `morm-mgr` builds, then fails to run: `libmorm_mgr_dy.so: cannot open shared object file`. Loud (S28-21) |
| Small workspace, morm from git: crates from git with `branch = "feat/x"`, `tag = "v1"` and a 10-digit `rev`; one git crate under `[patch."file://..."]` with a path crate | written as `branch = "feat/x"`, `tag = "v1"`, `rev = "4e827cfff1"`, and `path = "../ext/gp"` for the patched one; `cargo metadata` afterwards shows one copy of each, with the app's own source; a second run is unchanged |
| The same, with `[replace] "file://...#gx@0.1.0" = { path = "ext/gx" }` | written as `gx = { path = "../ext/gx" }`; one `gx` in `cargo metadata`, the replacement; builds |
| The app has `adm = { optional = true }` with a model, `admin = ["dep:adm"]`, and a bin `tool` with `required-features = ["admin"]` that uses it | **adm's model is missing, with no error** (S28-17); `cargo metadata --features morm-mgr-app/admin` does list `adm` |
| A morm-admin line between the markers edited by hand (its `default-features = false` removed) | stops the build, naming the line; file left as it was |
| Git crates whose morm path dependency points outside their repository, so cargo takes that morm from the git source | refused as a second morm, but the message reads "built against morm 0.1.0-alpha, but morm-mgr against morm 0.1.0-alpha" (S28-20) |
| A build-dependency turns on feature `bx` of a crate that `billing` uses as a normal dependency without it | `cargo metadata` gives that crate `["bx"]`; `cargo tree -e normal,build` shows the normal instance with no features (S28-18) |

- **By reading the code:**
  - **Choice 26 holds.** The examples and `required-features` builds can't change `morm-mgr`'s build or the manifest. `check_targets` runs only after `run` has read the manifest, as separate `cargo build` calls in the same build directory and rustflags form. Their features and dev-dependencies resolve in those calls only, and an artifact with other features gets its own hash. A failing target build stops the command loudly, quoting cargo.
  - **S28-13's hash (choice 25) holds.** It is FNV-1a of the exact text between the markers, written to `crates.rs` together with the lines.
    - On a match, every line there is morm-admin's own, so a stale line goes.
    - On a mismatch, every line it wouldn't write now is named and the build stops. That covers a hand-added line, an edited own line (probe), a deleted or older `crates.rs`, a merge that mixes the two files, and CRLF conversion.
    - A hand-written line therefore can't be lost unless the hash collides. A stale line is dropped only when the text matches what morm-admin last wrote.
  - **S28-15 holds.** Each file is written to `.<name>.morm-admin-<pid>` and renamed over the original. `toml_str` escapes U+0000 to U+001F and U+007F, but not tab, as TOML requires.
  - **Sources (choice 23) hold.** crates.io's source id is canonical even over the sparse protocol, so `version = "=x.y.z"` names the locked crate. A git reference of another kind, or a query with `&`, is refused like an unknown registry, naming the crate.

## Findings

### S28-16 (blocks; R-0046, choice 22, README; an owner choice): a crate with models reached only through another platform's dependency is silently left out

- **File:** `crates/morm-admin/src/mgr.rs`, `metadata()` (`--filter-platform <host>`) and `plan()`'s graph walk.
- **What's wrong:**
  - The list comes from the graph cargo resolves for the host. Suppose a crate is reached only through `[target.'cfg(windows)'.dependencies]`, or another platform's, and the developer runs morm-admin on Linux. Its models are then left out of the manifest with nothing said.
  - But the schema is the database's, not the platform's. The app built for that platform declares the model, and a migration made on the developer's machine plans as if its table weren't declared. A later diff drops it. The same happens when the app is cross-compiled (`--target`, or `build.target`) and a model crate is a dependency only for that target.
  - Before this round, this case failed loudly or included the crate, depending on whether it built on the host. Choice 22 made it silent.
  - R-0046 and the README notice say morm-admin lists "each crate your workspace builds" through its members' dependencies, with no word about the platform.
- **Behaves wrongly, can lose data:** yes, silently. It's a narrow case, but it's exactly the loss S28-10 closed.
- **Evidence:** probe row 1. The `cfg(unix)` model is present and the `cfg(windows)` model is missing; `manifest_with` returned Ok.
- **Options:**
  - **(a) List from the unfiltered graph.** Drop `--filter-platform` and write every crate that depends on morm, on any platform, as an unconditional dependency of `morm-mgr`. A crate that doesn't build on the host then fails loudly in cargo's own words.
  - **(b) Keep the host graph, and refuse** any crate that depends on morm and is in the unfiltered graph but not the host's. Name it and the `cfg` that brings it in, and say to make the dependency unconditional or move the models into a crate built on every platform.
  - **(c) Keep it as is, with a loud README notice** that models in a crate only another platform depends on are left out. Not recommended: the loss is silent.
- **Recommendation: (b).** It never builds code meant for another platform, and it's never silent. Add a test with `cfg(windows)` on Linux CI, and a README "how to proceed" line.

### S28-17 (blocks; R-0046, README; an owner choice): a crate turned on only by a binary's `required-features` is silently left out

- **Files:** `crates/morm-admin/src/mgr.rs`, `metadata()` (no features) and `check_targets`; the README's binary notice.
- **What's wrong:**
  - Take a bin with `required-features = ["admin"]`, where `admin = ["dep:adm"]` and `adm` holds models. Cargo builds that bin only with the feature on, so the app's `tool` uses `adm`'s models.
  - `cargo metadata` resolves without the feature, so `adm` isn't in the graph and isn't listed. `check_targets` builds `tool` with `--features admin`, and that build passes since `tool` has no model of its own. Nothing is reported.
  - morm-admin knows about this feature. It reads it from `cargo metadata` and builds the bin with it.
  - The README's binary notice says each such binary is built "with those features", which reads as handled. The command-line-features notice covers it only if the reader sees `required-features` as a command-line feature.
  - The same holds when the bin's package doesn't depend on morm at all. Its required features can still turn on a crate with models.
- **Behaves wrongly, can lose data:** yes, silently.
- **Evidence:** probe row "required-features". `manifest_with` returned Ok without `adm_t`. `cargo metadata --features morm-mgr-app/admin` in the same project lists `adm`, and the app's features are `["admin"]`.
- **Options:**
  - **(a) Resolve with every member binary's required features on.** Run `cargo metadata --features <pkg>/<feat>,...` for each binary target of a member with `required-features`, so the list and each line's features include what those binaries turn on. Examples aren't the app, and their dev-dependencies aren't followed, so they're left out.
  - **(b) Refuse such a binary** when its required features would add a crate that depends on morm, or change such a crate's features. Find this with a second `cargo metadata` with those features, and name the binary and the crate.
  - **(c) Say so in the README** command-line notice, by name. Not recommended: the loss is silent.
- **Recommendation: (a).** It's one extra argument and matches how the binary is really built. Add a test with this case.

### S28-18 (blocks; README, the owner's answer (a)): the dev-dependency sentence doesn't say what it costs, and leaves out build-dependencies and proc-macros

- **File:** `README.md`, the notice "A feature turned on only with `--features` on cargo's command line is unknown to `morm-admin`", last sentence.
- **What's wrong:**
  - The owner's answer (a) keeps `cargo metadata`'s features "with the README saying such features can add models the app's own build lacks (nothing is lost; migrations may create an unused table)".
  - The README says only "Features that only a dev-dependency turns on count, since cargo resolves them for the workspace as a whole". A reader can't tell from "count" that the manifest may then hold a model the app doesn't have, and that migrations would create its table.
  - It is also incomplete. `cargo metadata` unifies features from build-dependencies too, and from a proc-macro's dependencies, which the app's build (resolver 2) keeps apart.
- **Misleads a user:** yes, mildly. Nothing is lost.
- **Evidence:** the last probe row. A build-dependency's `bx` is on the crate in `cargo metadata`, and off on the app's normal instance in `cargo tree -e normal,build`.
- **Recommended fix:** replace the sentence with something like this:

  > Features that only a dev-dependency, a build-dependency or a proc-macro turns on are on too, since cargo resolves features for the workspace as a whole. A model behind one of them is in the manifest though the app's own build lacks it, so migrations create its table, unused. Nothing is lost.

  Add a matching "what you give up" line.

### S28-19 (blocks; R-0046, choice 27): a crate reached only through a proc-macro's dependencies is listed, and its models planned

- **File:** `crates/morm-admin/src/mgr.rs`, `plan()`'s walk (`queue.extend(deps_of(id)...)` for every reached crate, proc-macros included).
- **What's wrong:**
  - Choice 27 leaves a proc-macro alone because "its code runs in the compiler, not the app", and the walk already skips build-dependencies for that reason.
  - But it does follow a proc-macro's normal dependencies, which are compiled for the compiler too. A crate with models that only a proc-macro uses is listed, and its models are in the manifest. The app never links it, so migrations create tables no crate of the app declares. If the proc-macro later drops the dependency, the next diff plans to drop them.
- **Behaves wrongly:** yes, the plan has tables the app doesn't declare. It loses no app data and is rare.
- **Evidence:** probe row "proc-macro". `morm-mgr-pmdep = { path = "../ext/pmdep", ... }` is written and `pmdep_t` is in the manifest. The app has no other path to it.
- **Recommended fix:**
  - Don't follow the dependencies of a package whose library is a `proc-macro`, just as build-dependencies aren't followed.
  - Say in R-0046's "through their normal dependencies" that proc-macros' dependencies aren't followed, and put the same in choice 27.
  - Add the probe as a test.

### S28-20 (nit; message, pre-existing)

- The second-morm refusal prints only versions. When the two morms differ only in source, as with a path morm and a git crate whose own morm cargo takes from its repository, it reads "built against morm 0.1.0-alpha, but morm-mgr against morm 0.1.0-alpha", and suggests `cargo tree -i morm@0.1.0-alpha`, which cargo finds ambiguous.
- It's loud, but confusing. Name both package ids, or both sources, when the versions are equal.

### S28-21 (nit; message)

- A dependency whose only crate type is `dylib` is counted as linkable. `morm-mgr` builds, then fails to run with the loader's `cannot open shared object file`, which doesn't point at the cause.
- It's loud, not silent. Either refuse a `dylib`-only morm library with the `cdylib`/`staticlib` message, saying to add `"rlib"`, or run `morm-mgr` with the build's `deps` directory on the library path.

### S28-22 (nit; PR body)

- The PR body's "Open question (fix round 3)" still recommends (b), with no record that the owner chose (a). Record the answer, and the README sentence S28-18 settles, in the next round's summary.
