# Step 28, review 1 (deep): PR #29 at `6c3a7c9`

Independent review of step 28 (registration and `morm-mgr`), PR #29, branch `step-28-manifest`, head `6c3a7c9`, the whole PR (`git diff origin/main...origin/step-28-manifest`). Read on the PR branch: `rules.md`, `contracts.md`, `steps/28-manifest.md` and its "Reads" list (`proofs.md` › 10. Registration). On `origin/main` (`5f70761`): INDEX's "Step 28 built (2026-12-24)" and "Step 28's question (2026-12-24)", and the PR body. The owner's answer (a) on managed objects is taken as settled and not re-raised. `plans/models/` wasn't read or run. Step 28 makes no Postgres claim, so no server was needed.

## Summary

- **Blocks:** 7 (S28-1 to S28-7). The serious ones:
  - **S28-1 can lose data:** `<target>/morm-mgr` is shared by every project that shares a target directory (`CARGO_TARGET_DIR` or `build.target-dir`). Every project's package is called `morm-mgr`, so morm-admin in one project can build and run another project's `morm-mgr` and read the wrong models, with no error. Reproduced.
  - **S28-2 can lose data, and is a design question for the owner:** nothing in step 28 or any later step keeps `morm-mgr`'s `use <crate> as _;` list complete. A crate with models that the list doesn't name, and any model in a binary crate, is left out of the manifest with no error.
  - **S28-3:** a cargo config with `target.<triple>.rustflags` or `target.'cfg(..)'.rustflags`, which is common for a linker or `target-cpu`, makes every manifest build fail. The advice printed then drops those flags. Only the `Command` is tested, never cargo.
  - **S28-4 misleads a user:** the failure messages don't say what to do. Under morm-admin, `morm-mgr`'s message says morm-admin builds it with the flag, which is the thing that just failed.
- **Nits:** 2 (S28-8, S28-9), for `plans/backlog.md`.
- **Ready apart from the owner's answer (a)?** No. S28-1 and S28-3 to S28-7 need the fix round, and S28-2 needs the owner's choice first.
- **Built and tested as written:**
  - Registration through `morm::__morm_register!`, defined twice under `cfg(morm_mgr)` and `cfg(not(morm_mgr))`, as proof 10 refines it.
  - `inventory` only under `[target.'cfg(morm_mgr)'.dependencies]`.
  - The app built without the flag carries no marker, `inventory` or `__MORM_META`, and the control built with the flag does.
  - All five models of the three fixture crates reach the manifest, including the crate nothing references, with every metadata field.
  - The manifest round-trips, is refused on another format naming both formats, and gives a path for a missing, unknown or mistyped key.
  - `morm-mgr` built without the flag exits 1.
- **The agent's own choices:**
  - Choices 1, 5, 8, 9, 10 and 11 are sound.
  - Choice 2 is sound. The JSON reader and writer handle every escape, surrogate pairs (a lone high or low surrogate is refused), control characters, numbers by the JSON grammar, and a depth limit of 128. Every field type the manifest holds is a string, `null`, a bool, an array, an object or a `u32`.
  - Choice 3's claim that the output doesn't depend on link order is wrong when two items tie (S28-5).
  - Choice 4 is strict, except that a duplicate key is accepted (S28-6).
  - Choice 6 is right about cargo, as tested below, but leaves the target-rustflags case failing (S28-3).
  - Choice 7 is S28-1.
- **Dependency:** `inventory` 0.3.25 is justified in `crates/morm/Cargo.toml` and `ALLOWED_DEPS`. It is MIT OR Apache-2.0, its only dependency (`rustversion`) is for wasm and already in the lock file, and it is a dependency only under the cfg. `cargo deny` passes for the default and chrono builds (below).
- **README:** no notice or "use this when" line is due for what's built now. Nothing public was added (`__private`, `__morm_register!` and `morm_core::json` are hidden). S28-3 needs a loud notice if its stop stays.

## Checks run

- **`check_coverage.py`** on `6c3a7c9`, in three forms (`--step 28 --code crates tests benches fuzz .github`, plain, and `--code ...` across all steps): 1306 requirements, 340 test obligations, 0 problems in each.
- **The other plan checks:**
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap.
  - `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
  - The PR changes nothing under `plans/`, so `manifest.json` is unchanged and no ID needs an INDEX entry.
- **CI on `6c3a7c9`:** green on push (run 51401396664) and on pull request (run 51401405989).
  - In the `unit` job, `cargo test --workspace` built the fixture and ran all four of `morm-admin`'s `mgr` tests.
  - The `--cfg morm_mgr` step expects `2 passed`.
  - The five earlier pushes failed; see S28-8.
- **`cargo deny`** 0.20.2, installed into this worktree's scratch, run offline with `--locked`:
  - `check licenses bans sources` passes for the default build and for `--features morm/chrono --config deny-chrono.toml`.
  - Only the existing duplicate-version warnings (`wasi`, and `syn` with chrono) appeared.
  - `cargo deny list` shows `inventory@0.3.25` in the graph under MIT and Apache-2.0.
  - `advisories` wasn't run, because it fetches the advisory database. Nightly's `deny` job runs it.
- **Local:**
  - `cargo test --offline --locked -p morm-admin`: 4 passed in `mgr`, plus `binary` and `config`.
  - With `#![forbid(unsafe_code)]` added to a fixture crate (then reverted), the manifest test still passes. `inventory::submit!` trips no user lint.
- **Merging:**
  - `git merge-tree` against `origin/main` is clean.
  - Against step 07's branch (`origin/step-07-views`, `5b028a1`) it is also clean. Step 07 constructs no `ColumnMeta`, so the new `labels` field breaks nothing there.
- **Cargo's rustflags, tested on a throwaway crate** with a `[target.'cfg(morm_mgr)'.dependencies]` entry. Each case built with `--config 'build.rustflags=["--cfg","morm_mgr"]'`, as morm-admin builds it:
  - **Flag and the user's flag both kept:** no config, `build.rustflags` in config, `CARGO_BUILD_RUSTFLAGS`, `build.target` set, and `--target` given. The cfg dependency resolved in each.
  - **Flag lost:** `target.<triple>.rustflags`, `target.'cfg(all())'.rustflags`, and `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`.
  - **`CARGO_ENCODED_RUSTFLAGS`** wins over `RUSTFLAGS`, so `add_cfg`'s order is right.
  - **The fixture itself, under a config with `[target.x86_64-unknown-linux-gnu] rustflags = ["-Cdebuginfo=1"]`:** `morm_admin_builds_morm_mgr_and_reads_every_crates_models` fails with `morm-mgr: exit status: 1`.

## Findings

### S28-1 (blocks; R-0046, choice 7): two projects that share a target directory read each other's `morm-mgr`

- **File:** `crates/morm-admin/src/mgr.rs`, `manifest()` (`target_directory(project)?.join(PACKAGE)`).
- **What's wrong:** the manifest build goes to `<target>/morm-mgr`, taken from `cargo metadata`. A developer who shares one target directory across projects, through `CARGO_TARGET_DIR` or `build.target-dir` in `~/.cargo/config.toml`, gets one `<shared>/morm-mgr` for all of them. Every project's manifest package is named `morm-mgr`, with the same version from `init`. So cargo can treat project B's `morm-mgr` as fresh against project A's build, or overwrite the one binary path both use. morm-admin then runs the wrong project's `morm-mgr`. A later diff would compare the database with another project's models and plan to drop or retire every table it doesn't see.
- **Behaves wrongly and can lose data:** yes, silently.
- **Evidence:** a throwaway probe (deleted afterwards): two workspaces, each with a `morm-mgr` package with no dependencies, built as `mgr::build` builds them into one shared `--target-dir`:
  - A is built, and the binary prints "project A".
  - Then B is built, and cargo reports the same `executable` path, which still prints "project A". B's files were older than A's build, so B's unit was "fresh".
  - After B's source is touched, B's build prints "project B". Then A's build, with A untouched, also prints "project B".
  - `build()` returns that `executable` path, and `run()` trusts it.
- **Recommended fix:**
  - Give each workspace its own directory, such as `<target>/morm-mgr/<stable hash of cargo metadata's workspace_root>`.
  - Have the manifest carry the workspace root it was built for, or another identity, and have morm-admin refuse a manifest that isn't its project's.
  - Add a test: two fixture workspaces sharing one `CARGO_TARGET_DIR`, built in turn, each reading only its own models.

### S28-2 (blocks; R-0046; a design question for the owner): nothing keeps `morm-mgr`'s crate list complete

- **Files:** `tests/mgr/morm-mgr/src/main.rs` (the hand-written list), `crates/morm-admin/src/mgr.rs`, and the plan: `contracts.md` › "Between `morm-mgr` and `morm-admin`", and step 42's R-0058.
- **What's wrong:**
  - Proof 10 found that a crate `morm-mgr` doesn't name with `use <crate> as _;` is dropped with its models, and `contracts.md` says "the generated `morm-mgr` names each crate with models". But no step says who writes that list after `init` (step 42's R-0058 only "creates the `morm-mgr` package"), or what happens when it falls behind.
  - morm-admin builds whatever list is there. A crate with models added after `init`, or a crate whose models move, gives a manifest without those models, and morm-admin reports nothing.
  - The same silent gap holds for models declared in a **binary** crate, the app's own `src/main.rs` or its modules: `morm-mgr` can't depend on a bin crate.
  - It also holds for a crate built against a second, semver-incompatible `morm`, whose models register in that `morm`'s own list.
  - R-0046 says registration needs "no central list to maintain", and `morm-mgr`'s list is such a list.
- **Behaves wrongly and can lose data:** yes. As in S28-1, a later diff sees the missing models' tables as undeclared.
- **Evidence:** a search of every step file and `contracts.md` for how the list is kept or checked finds nothing. The fixture works only because its list is written by hand to match.
- **Options:**
  - **(a) morm-admin writes the list on every manifest build.** For example, it writes `morm-mgr/src/crates.rs`, which `main.rs` includes, from `cargo metadata`: every package in the workspace with a lib target and a direct `morm` dependency. A crate with no models costs nothing when linked. A model in a bin target is refused when that bin is built under the cfg: `__morm_register!(model ..)` under `cfg(morm_mgr)` asserts `option_env!("CARGO_BIN_NAME").is_none()`, with a message telling the developer to move models into a library, and morm-admin builds the workspace's bins that depend on `morm` in the same separate directory. Step 28's fix round builds it, since it owns the build code, and step 42's `init` writes the `include!`.
  - **(b)** `init` writes the list once (step 42), and morm-admin checks it on every build. It compares `morm-mgr`'s dependencies with the workspace packages that depend on `morm` and stops naming any that are missing. Models in a bin crate are refused as in (a).
  - **(c)** A documented rule ("name every crate with models in `morm-mgr`; keep models in a library"), with a loud README notice and no check. Not recommended: the failure is silent.
- **Recommendation: (a).** It removes the list the user would maintain, as R-0046 asks. The step-number split (28 for the generator and check, 42 for `init`) is the owner's to confirm.

### S28-3 (blocks; R-0046, choice 6): target-specific rustflags make every manifest build fail, and only the `Command` is tested

- **File:** `crates/morm-admin/src/mgr.rs`, `add_cfg`; the test `the_flag_is_added_to_the_developers_own_rustflags`.
- **What's wrong:**
  - With neither `RUSTFLAGS` nor `CARGO_ENCODED_RUSTFLAGS` set, the flag goes in through `--config build.rustflags`. Cargo ignores that when any `target.<triple>.rustflags`, `target.'cfg(..)'.rustflags` or `CARGO_TARGET_<TRIPLE>_RUSTFLAGS` applies. That is the usual place for `-C link-arg=-fuse-ld=mold` or `-C target-cpu=native`.
  - In such a project every command that needs the models fails.
  - The advice printed ("set `RUSTFLAGS="--cfg morm_mgr"`") makes cargo drop the config's target rustflags too, so following it silently changes the build, for example the linker.
  - The requirement says morm-admin builds `morm-mgr` "with that `cfg` set". Here it can't, and no README notice says so.
  - The only test of choice 6 checks the environment and arguments put on a `Command`, never that cargo passes the flag to every crate. Cargo's behaviour in each case is the part that can go wrong.
- **Behaves wrongly:** loudly, not silently. The advice misleads (see also S28-4).
- **Evidence:**
  - The throwaway probes (deleted afterwards) give the results listed under "Checks run".
  - The fixture under a `[target.x86_64-unknown-linux-gnu] rustflags` config fails `morm_admin_builds_morm_mgr_and_reads_every_crates_models` with `morm-mgr: exit status: 1`.
  - `--config "target.'cfg(all())'.rustflags=[\"--cfg\",\"morm_mgr\"]"` **is joined** with a config's `target.<triple>.rustflags` and with `target.'cfg(unix)'.rustflags`, so both flags apply. It replaces `build.rustflags`, though.
- **Recommended fix:**
  - When target rustflags apply, add the flag as `target.'cfg(all())'.rustflags`, and otherwise as `build.rustflags`. One deterministic way: give `morm-mgr`'s "built without the flag" its own exit code, and on that code rebuild once with the target form, so the second build happens only in such projects. Reading cargo's config files to find target rustflags is the other way.
  - Test against cargo, on the fixture: `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `build.rustflags` in a config, `CARGO_BUILD_RUSTFLAGS`, `target.<triple>.rustflags`, `target.'cfg(..)'.rustflags` and `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`. Each must give the full manifest, and the user's own flag must still reach the build, for example a `--cfg` that a fixture crate turns into a marker in the manifest.
  - If any case is left failing, add a loud README notice: what stops, why, and how to proceed without losing the config's flags.

### S28-4 (blocks; R-0045, R-0046): failures don't say what to do, and one message contradicts what happened

- **Files:** `crates/morm/src/mgr.rs` (`NOT_MGR`); `crates/morm-admin/src/mgr.rs` (`stdout_of`, `build`, `run`).
- **What's wrong:**
  - **A `morm-mgr` built without the flag under morm-admin** (S28-3's case): morm-admin reports `morm-mgr: exit status: 1`, after `morm-mgr`'s stderr says "morm-admin builds morm-mgr in its own target directory with that flag". morm-admin just did. Nothing names the likely cause (target-specific rustflags) or a fix that keeps the developer's flags.
  - **A project with no `morm-mgr` package:** the error is `building morm-mgr with --cfg morm_mgr: exit status: 101`. Only cargo's own line above it says the package doesn't exist, and nothing says that `morm-admin init` creates it (step 42).
  - **A `morm-mgr` that prints something other than a manifest, or crashes:** the error names only the exit status or the JSON offset.
  - The brief's bar, and the common rule that anything stopping a developer says how to proceed, aren't met.
- **Misleads a user:** yes. The first message contradicts what happened.
- **Recommended fix:**
  - morm-admin recognises `morm-mgr`'s "built without the flag" exit code (S28-3) and says what it means: the flag didn't reach the build, the likely cause, and what to do.
  - When `cargo metadata` lists no `morm-mgr` package in the workspace, morm-admin says so and names `morm-admin init` before building.
  - Each of these is tested by its message.

### S28-5 (blocks; choice 3): the manifest's order still depends on link order when two items tie

- **File:** `crates/morm-core/src/manifest.rs`, `Manifest::new`.
- **What's wrong:**
  - Models are sorted by `(schema, table, rust_name)` and queries by `(file, line, column)`, with a stable sort, so ties keep `inventory`'s order, which is link order.
  - Queries tie when one macro invocation expands to several `sql!`, since each gets the invocation's file, line and column.
  - Models tie when two crates declare a model of the same name on the same table.
  - The PR body and the doc comment say the output "doesn't depend on link order", which isn't true in these cases.
- **Behaves wrongly:** the manifest's bytes can change between builds of the same code. Nothing is lost. Step 32's files sort for themselves (R-0596).
- **Recommended fix:**
  - Sort on every field: derive `Ord` on the owned types, or add the text, params and crate as tiebreakers.
  - Or refuse two models on one table with an error naming both, if the owner wants that at step 28 rather than in the diff.
  - Add a test with two tying queries registered in both orders.

### S28-6 (blocks; choice 4): the strict reader accepts a duplicate key

- **Files:** `crates/morm-core/src/json.rs` (`parse` keeps every pair), `crates/morm-core/src/manifest.rs` (`Obj::get` takes the first, and `Obj::done` checks only for unknown names).
- **What's wrong:** `{"format":1,"format":2,...}` reads as format 1. A column with `"nullable":false,...,"nullable":true` reads as not nullable. Choice 4 says a wrong shape is refused. A duplicate key is a wrong shape whose meaning JSON leaves open.
- **Behaves wrongly:** only on a manifest `morm-mgr` didn't write, since the writer never repeats a key. Low.
- **Recommended fix:** `Obj::done` (or `Obj::new`) refuses a repeated key, naming its path. Add a test.

### S28-7 (blocks; R-0046, contracts): `contracts.md` doesn't record the registration interface that later steps build on

- **File:** `plans/plan-approved/contracts.md` › "Between `morm-mgr` and `morm-admin`".
- **What's wrong:**
  - Step 28 fixes the interface that `sql!`'s registration (step 45, R-0416 and R-0431) and managed objects (step 35, under the owner's answer (a)) must use. That interface is `morm::__morm_register!` with its `model` and `query` arms, `morm_core::meta::QueryMeta`, `ParamMeta` and `ParamKind`, `morm::__private::mgr_main`, and `morm_core::manifest` with format 1's keys.
  - `contracts.md` names none of them. Its "Changing the plan" rule says a shared signature goes into `contracts.md`.
  - Without it, step 45 or step 35, reading `contracts.md` and not this PR's code, could build a second list.
- **Behaves wrongly:** no, not directly. It is a gap in what later steps are told.
- **Recommended fix:**
  - Add a few lines to that section, with no new heading, so `write_reads.py` isn't needed. It should name the macro and its arms (with `object` to come in step 35), `QueryMeta` and `ParamMeta`, `mgr_main`, and the manifest module and format 1's top-level keys.
  - Re-run `budget.py`, since step 28 and the steps reading `contracts.md` grow slightly.
  - The fix round writing the owner's answer (a) into step 35 can point at this entry.

### S28-8 (nit; PR body)

- "CI: ... The first run failed only because `tests/tests/repo_policy.rs` ...": the branch had five failing pushes before `6c3a7c9` (runs 51397179311, 51397513913, 51397921460, 51398323495, 51398464049). Only the last, on `e6d63e7`, failed for that reason. Say "the previous run".
- "an `sql!` query registers through the same macro's `query` arm": `sql!` doesn't exist yet (step 16 builds it, and step 45 its registration), so the fixture writes a `QueryMeta` by hand and calls the arm itself. Say that, and that step 45 wires `sql!` to the arm.

### S28-9 (nit; CI hardening, for the backlog)

- CI's `clippy -D warnings` never compiles the code under `cfg(morm_mgr)`: `crates/morm/src/mgr.rs`'s `Registered`, `manifest()` and `mgr_main`'s cfg branch.
- A warning there only shows in the `--cfg morm_mgr` test step and in morm-admin's build, where it doesn't fail.
- The PR ran it locally. No requirement asks for it.
- A `cargo clippy --locked -p morm --all-targets -- -D warnings` with `RUSTFLAGS="--cfg morm_mgr"` and its own target directory would hold it.
