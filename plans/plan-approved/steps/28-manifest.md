# Step 28: Registration and `morm-mgr`

- **Phase:** Migrations
- **Depends on:** 06, 05
- **Can run beside:** 10, 11, 12
- **Crates:** `morm-macros`, `morm-core`, `morm-admin`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- `../proofs.md` › 10. Registration: pass, with two refinements

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Get model metadata out of a project without touching the app binary.

## Deliverables

- Registration behind `cfg(morm_mgr)`, a minimal `morm-mgr` that prints the JSON manifest, the `morm-admin` code that builds it in its own target directory with that `cfg`, manifest types in `morm-core`

## End-to-end check

`morm-mgr` prints a correct manifest for models in several crates, including one nothing references, and the app binary contains none of it.

## Out of scope

- `morm-mgr` packaging for `init` (step 42)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Crates and tools

**R-0045** **How it fits together:** `morm-admin` holds the engine. When a command needs the models, it builds and runs `morm-mgr` to get the manifest. A workspace with no `morm-mgr` package is refused with an error naming `morm-admin init`, which creates it, and every other failure to get the manifest says what went wrong and how to proceed. Commands that don't need models (`migrate`, `rollback`, `status`, `purge`) run from `morm-migrations/` alone, so a production host needs `morm-admin` and no Rust toolchain. The app binary carries no migration code or schema metadata, apart from the short per-model column list `check_schema` reads.

**R-0046** **Registration:** models and `sql!` queries register themselves through a distributed static list, with no central list to maintain; managed objects join the same list through the macros that declare them. Their metadata is behind `cfg(morm_mgr)`, not a cargo feature, because `cargo build --workspace` unifies features and would pull it into the app. `morm-admin` builds `morm-mgr` in its own target directory with that `cfg` set: a directory of each workspace's own under cargo's target directory, so two projects sharing one never share a `morm-mgr`, with the flag joined to the developer's own rustflags wherever cargo reads them (the environment, `build.rustflags` or target rustflags); and it refuses a manifest that didn't come from this workspace's `morm-mgr`. On every manifest build, `morm-admin` writes `morm-mgr`'s list of crates from `cargo metadata`: every crate the workspace's members build for this host, through their normal dependencies but not a proc-macro's (compiled for the compiler, not the app), whose library depends on `morm` (members, path dependencies outside the workspace, git and registry crates), each with its own source and the features cargo resolves for it with every member binary's and example's `required-features` on, and every crate `morm-mgr` names itself outside that list, so a crate added later is never missed; a crate whose source it can't write, a line in the list it didn't write, and a crate that depends on `morm` only through another platform's dependencies (a `cfg` or target triple, so also a cross-compile target's), are refused before building, naming them and that platform. A member binary's or example's required `dep/feature`, which cargo turns on for every member's dependency of key `dep`, is refused before `cargo metadata` runs with it when `dep` is another member's name but not that member, or when another member uses the key `dep` for a different crate (the same package from the same source counts as the same crate, whatever its version requirement and whether either side is optional), naming the members, the key and the crates. A model or `sql!` query in a binary or an example, which `morm-mgr` can't link, is a compile error under the `cfg` saying to move it into a library: `morm-admin` builds each binary and example of a member that depends on `morm` with the `cfg`, one with `required-features` with those features. A library that depends on `morm` but is only a `cdylib` or `staticlib`, and a crate built against a second, incompatible `morm`, are refused, naming them. The manifest's order never depends on link order, and its reader refuses a key written twice. This needs proof early, including models in several crates, where a linker can drop a crate nothing references (section 16).

## Test obligations

None beyond one tagged test per requirement.
