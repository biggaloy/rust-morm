# Dependabot PRs #43 to #46 (2027-01-01)

Checked against `origin/main` `f3da18e`. All four are based on `78e08e5`; main has changed only under `plans/` since. Each is one commit signed by Dependabot that changes only `Cargo.lock` and adds no crate to it. The checksums match crates.io.

| PR | Bump | Head checked | CI | Verdict |
|---|---|---|---|---|
| #43 | proc-macro2 1.0.107 to 1.0.113 | `2572699cb481f6dd310cd7d252c7951b55e77d21` | green | **pass** |
| #44 | uuid 1.29.3 to 1.30.0 | `2cb64dd2ec3fb48a8ce848fdcfaabff686cff924` | green | **pass** |
| #45 | inventory 0.3.25 to 0.3.29 (replaces #37) | `7e58b518b4d996f9db6915a8a701821a329c70fb` | green | **pass** |
| #46 | tokio 1.54.2 to 1.55.1, mio 1.2.4 to 1.2.6 (replaces #38) | `8f9d9a97051034544640b9bc86f3677a1f68baa8` | green | **pass** |

None of the versions is yanked or has an advisory on OSV. For #43 and #44, the publisher is the one of the earlier versions, and the packaged files match the release tag upstream (`Cargo.toml` as cargo rewrites it). Minimum Rust versions are unchanged (1.71 and 1.89, under the workspace's 1.99.1).

## #43 proc-macro2

Six releases in three days (1.0.108 to 1.0.113), all in the fallback implementation. That one runs outside a real macro expansion, such as in morm-macros' unit tests; in a user's build the derives go through the compiler's own `proc_macro`. No change to spans, features, dependencies or `build.rs`.

- **Printing:** `TokenStream`'s `Display` no longer recurses, so deep nesting can't overflow the stack. By reading, the text is the same, spacing and braces included.
- **Parsing is stricter:** it now refuses text rustc refuses too: reserved prefixes (`prefix#x`, `prefix"s"`), a `_` literal suffix, bare quotes or control characters in char and byte literals, and hex, octal or binary floats. `k#name` now parses as one identifier. rust-morm relies on none of these.

## #44 uuid

- **v7:** `now_v7` still takes its random bytes from `getrandom`. The one change to its path is a 64-bit division when the nanoseconds fit in 64 bits, with the same result.
- **Parsing, formatting, serde:** those files are unchanged.
- **Features:** `fast-rng` is now an alias of `rng-rand`, and `rng-getrandom` wins when both are on. The workspace turns on only `serde`, `std` and `v7`, so neither applies. The wasm random source moved to the `uuid-rng-internal` crate, which isn't in the lock.
- **1.30.1 is out (2026-12-31).** It fixes nothing that 1.30.0 broke for rust-morm, so there is no need to wait. If Dependabot moves #44 to it, that also passes when CI is green and the lock changes only uuid (checksum `d565c3f4...335fdb7`). I read that difference too: `{:>40}` and the like now pad a UUID, some parse error texts change, and v7 times stop at the 48-bit limit.

## #45 inventory and #46 tokio

The version and checksum of each match what `dependabot-36-38.md` reviewed: inventory 0.3.29, tokio 1.55.1 (`a24fcb98...c347ec`) and mio 1.2.6, with `windows-link` 0.101.0 in place of `windows-sys`. #46 is on current main, so the missing rebase noted for #38 is settled. The note there about raising inventory's minimum in `crates/morm/Cargo.toml` still stands.

## Merging

- `git merge-tree` finds no conflict, `Cargo.lock` included, between any two of #36 (`f7a68b0`), #40 (`ffb7e93`), #41 (`5c199f6`) and #43 to #46. Two different orders of all seven give the same tree.
- **Order:** #36, #45, #43, #44, #46, then #40 and #41 in either order. Any order works; tokio goes last of the five because it is the largest change. #41 should take main in and pass CI before it merges, since it is the first to use tokio's `signal`.
- **All seven together, run locally:** CI's main unit command, `morm`'s lib tests with only the `uuid` feature, and clippy pass.
- **trybuild, run locally:** 5 cases fail, and the same 5 fail on plain main, because this machine has `rust-src` and rustc then prints standard library source lines. With only the five bumps, the output of those 5 is identical to main's. With all seven, one case also lists its errors in another order, which is the change #40 makes to its expected output. The suite passes in each PR's CI.

## Found on the way: main's CI is red on `78e08e5`

One job failed, `pooler (pg 17)`: `a_migrations_raised_generation_is_adopted_and_a_hand_made_change_is_salted`, at `tests/tests/pooler_stale.rs:175`, with `(salts_added, pool_actions_deferred)` `(1, 0)` instead of `(0, 1)`. That commit has the old dependencies, so these PRs didn't cause it, and the test passes in all four PRs' CI.

Likely cause, by reading only: the test expects its hand-made change to come within the 1 s window the adoption opens, and on a slow runner the calls in between take longer. **Recommended:** fix the test so it doesn't depend on that, as a separate change. Until then the same job can fail on any PR.

## Not checked

- The combined tree on Postgres, PgBouncer or a standby; each PR's own CI covers those alone.
- Windows, macOS and wasm builds.
