# Step 10, review 1 (deep): PR #9 at `ba6329b`

Independent review of step 10 (config, TLS and connecting), PR #9, branch `step-10-config`, head `ba6329b`, the whole PR (`git diff origin/main...origin/step-10-config`). Read: `rules.md`, `contracts.md`, `steps/10-config.md` and its "Reads" list (proofs 9, "Owner decisions on step 02", "TLS over a Unix socket: evidence", steps 29, 33 and 42, step 50's notices section), on the PR branch; INDEX's "Step 10 built (2026-12-10)" and the PR body on `origin/main`. Step 12's R-0670 and step 11's text were read only to check what this step leaves to them. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 12 (S10-1 to S10-12). S10-1 is the one serious one: a `search_path` holding a tab or a newline injects startup settings, so it can override `TimeZone = 'UTC'`, which R-1206 says nothing changes. S10-4 is a design question for the owner.
- **Nits:** 2 (S10-13, S10-14).
- **Ready apart from the open question?** No: S10-1 to S10-12 need one fix round, S10-4 needs the owner's choice first, then review 2.
- Most of the step is right and well tested. The settings table, the shipped `morm.toml` and T-0320 agree. Unknown keys, `timezone` and the removed setting are refused before anything opens. TLS modes check what they say they check: I ran extra probes on real servers, below. Secrets stay out of messages and `Debug` output. The agent's own choices 1 to 16 are sound apart from what S10-4 and S10-12 raise.

## Checks run

- `check_coverage.py --step 10 --code crates tests benches fuzz .github` and the plain form, on `ba6329b`: 1296 requirements, 335 test obligations, 0 problems, both.
- `check_step_refs.py`: 213 pairs, 0 gaps. `decisions_by_step.py`: 182 Decisions, 620 bindings, 0 gaps. `budget.py`: 60 steps, 0 over the cap. The PR changes nothing under `plans/`, so `manifest.json` is unchanged and no ID needs an INDEX entry.
- CI on `ba6329b`: every job green: coverage, fmt, clippy, unit, trybuild, doc, integration on Postgres 15 to 18 over TCP and a socket (each running `tests/tests/config.rs` without `tls` and again with it), pooler, msrv, features, ci.
- Local, on throwaway servers under `~/.claude/scratch/s10r1` (Postgres 18.6, the Manjaro package, and 17 from `/opt/pgsql-17`), with `CARGO_HOME` and the target directory in this worktree's scratch: `cargo test -p morm-core -p morm -p morm-migrate -p morm-admin` passed, and so did `cargo test -p morm --features tls --lib`. `cargo test -p morm-tests --test config` gave 13 passed on 18 and on 17, without `tls` and with it.
- **My own probes** (a test file in a scratch checkout, never pushed, run with `--features tls` on 18.6 and 17, the same on both):
  - **`search_path` with a tab or newline:** `"public\t-c\tTimeZone=Asia/Dhaka"` connected with `TimeZone` `Asia/Dhaka`. `"public\n-c\nstatement_timeout=1ms"` connected with `statement_timeout` `1ms`. `MORM_DB_SEARCH_PATH` with a tab did the same (S10-1).
  - **`sslrootcert` naming another CA:** with `require`, `verify-full` and `prefer` each, the open failed with `invalid peer certificate: UnknownIssuer`.
  - **Client certificates:** with `hostssl all morm_cert_user 127.0.0.1/32 cert` and `ssl_ca_file` set, `sslcert` and `sslkey` connected as `morm_cert_user`, under `verify-full` and under `require`, and `pg_stat_ssl.client_dn` read `/CN=morm_cert_user`. Without them the open failed with `FATAL: connection requires a valid client certificate`.
  - **`prefer`:** with `tls` on, `prefer` used TLS against `ssl = on` and connected without it against `ssl = off`.
  - **Messages:** `[database.migratoin]` and `[pools.jobs.servr]` (S10-3), and an unset `${APP_DB_USER}` (S10-2).
- **The `ring` claim in choice 9 checked:** rustls 0.23.48's `src/crypto/ring/mod.rs` marks `default_provider()` `#[deprecated(since = "0.23.48", note = "no support for post-quantum algorithms")]`, so aws-lc-rs is the justified provider.

## Findings

### S10-1 · blocks · R-0109, R-1205, R-1206 · `crates/morm/src/connect.rs` (`options`), `crates/morm-core/src/config/settings.rs` (`search_path`'s row)

**What's wrong.** `options()` escapes only a space and a backslash in `search_path`. Postgres's `pg_split_opts` splits the `options` startup parameter at every `isspace` character: space, tab, newline, carriage return, vertical tab and form feed. So a `search_path` holding a tab or a newline ends its value early, and the rest becomes more `-c` settings. They come after `-c TimeZone=UTC`, so they win. That breaks R-1206 ("No setting or environment variable changes the session's zone") and R-1205 ("Nothing overrides it"), and lets any setting in. `search_path`'s row is `Kind::Text`, so the loader accepts any such value, from `morm.toml` or from `MORM_DB_SEARCH_PATH`.

**Evidence.** On 18.6 and 17, `search_path = "public\t-c\tTimeZone=Asia/Dhaka"` connected with `show timezone` giving `Asia/Dhaka` and `search_path` giving `public`. With `\n`, `statement_timeout=1ms` took effect. `MORM_DB_SEARCH_PATH` behaved the same. The unit test `every_connection_sends_utc_and_its_search_path_at_startup` checks only a space.

**Fix.** Refuse at load, with `Error::Config` naming `search_path` and its source, any `search_path` holding a control character (below U+0020, or U+007F); a space stays allowed and escaped. Alternatively, escape every character `isspace` matches, but refusing is clearer, because no schema name needs one. Add a unit test of the loader's refusal and of `options()`, and an integration test that a tab in `search_path` from the file and from `MORM_DB_SEARCH_PATH` is refused before any connection opens.

### S10-2 · blocks · R-0061 · `crates/morm-core/src/config.rs` (`Connection::check_required`), `config/file.rs`

**What's wrong.** R-0061: "An unset `${VAR}` leaves that field unset, and if a required value ends up missing, startup fails and names the variable." When a required field (`user`, `name`) is a placeholder whose variable is unset, the message never names that variable. It names `MORM_DB_USER` and `DATABASE_URL` whatever the file's placeholder says. This only happens to look right for the shipped file, whose placeholders are those same variables.

**Evidence.** `[database]\nuser = "${APP_DB_USER}"\nname = "d"` loads, and `check_required` gives `no database user is set: set `user` in [database] of morm.toml, MORM_DB_USER, or its user in DATABASE_URL`, with no `APP_DB_USER`. The unit test `an_unset_variable_leaves_its_field_unset_and_a_missing_required_value_names_it` uses `${APP_USER}` but asserts only `MORM_DB_USER` and `DATABASE_URL`. The same holds for `[database.migration]` and profiles.

**Fix.** Keep, per connection field, the variables of a placeholder left unset (`FileValue::vars` where `raw` is `None`). When that field ends up missing, name them first, such as "`[database] user` in morm.toml is `${APP_DB_USER}`, which is unset", then the other places to set it. Assert `APP_USER` in the existing test, and add the same for a profile's and `[database.migration]`'s field.

### S10-3 · blocks · R-1275, T-0322 · `crates/morm-core/src/config/file.rs` (`unknown_key`)

**What's wrong.** R-1275: "When a key morm reads in that table is close to the unknown one, the message names it." `migration` in `[database]` and `server` in `[pools.<name>]` are keys morm reads there, as sub-tables, but `unknown_key` draws its candidates only from the settings table's rows. So a misspelt sub-table gets no suggestion, and in a profile it gets a wrong one.

**Evidence.** `[database.migratoin]` gives `unknown key `migratoin` in [database]` with no "Did you mean". `[pools.jobs.servr]` gives `Did you mean `servers`?`, the `[pool]` setting, not `[pools.jobs.server]`.

**Fix.** Add `migration` to `[database]`'s candidates and `server` to each profile's, and suggest them as tables (`Did you mean [database.migration]?`, `Did you mean [pools.jobs.server]?`). Add both cases to `every_key_morm_doesnt_read_is_refused_naming_it_and_its_table`. Optionally, also suggest `[pools.<name>]` for a table written under `[pool]`, such as `[pool.jobs]`.

### S10-4 · blocks · design question for the owner · choice 11 · `crates/morm/src/conn.rs` (`Db`, `Session`, `__opened`, `__client`); `contracts.md`; steps 11 and 14

**What's wrong.** Until step 11, `Db` holds a `Session`: the loaded config, the resolved pool, and one `tokio_postgres::Client` opened at the call. It also gains two public `#[doc(hidden)]` methods, `Db::__opened()` and `Db::__client()`, documented "for tests, until step 11's `pool_stats()`" and "until step 14 runs queries through `Conn::run`". `Session.config` carries `#[expect(dead_code, reason = "step 11 opens db.pool(name) from it")]`. The brief asks that anything left for a later step be named in that step's text or in `contracts.md`. None of this is:

- Step 11's text says nothing about replacing step 10's single connection or `Session`, or about `__opened`.
- Step 14's says nothing about `__client`.
- `contracts.md` lists neither hidden method among `Db`'s items, though `Db` is frozen there.

`rules.md` also says "no 'handled later' comments", and these reasons are such comments. Without a record, step 11 can't know these exist for the step 10 tests, and the tests would silently lose their way to query a session.

**Options.**

- **(a) Record them.** `contracts.md` lists `Db::__opened()` and `Db::__client()` as hidden test accessors, with their owners. Step 11's text says it replaces step 10's one connection with the pool and keeps `__opened()`, or moves step 10's tests to `pool_stats()`. Step 14's text says whether `__client()` stays, as a hidden accessor for tests that query a session's settings, or goes once `Conn::run` can run `SHOW`. The code comments then point at those lines. This follows "Changing the plan", with an INDEX entry and the Reads lists updated.
- **(b) Remove the accessors.** Check what tests can from outside, through an admin session reading `pg_stat_ssl` and `pg_stat_activity` by `application_name`. But `TimeZone` and `search_path` (T-0298, R-0109) can't be seen that way, so those checks would wait for step 14.
- **(c) Keep them and say nothing.** That leaves the gap.

**Recommendation:** (a). The tests need a session to prove UTC, `search_path` and `pg_stat_ssl`, and recording the accessors costs one line in `contracts.md` and a sentence in each of steps 11 and 14.

### S10-5 · blocks · R-0073, R-0072, T-0323 · `tests/tests/config.rs`

**What's wrong.** Two TLS paths that matter for security have no test on a real server:

- **Client certificates.** `sslcert` and `sslkey` (R-0073) are checked only as config fields (`each_variable_sets_its_field`). Nothing shows that a client certificate is sent, or that `sslcert` without `sslkey` is refused before any connection opens.
- **`require` with `sslrootcert`.** Choice 9, the shipped file and `tls.rs` say this checks the chain. The integration test connects with the right CA only, so a `require` that ignored `sslrootcert` would still pass.

**Evidence.** My probes, above, show both work on 18.6 and 17. A client certificate signed by the server's `ssl_ca_file` logs in under `cert` auth, with `client_dn` `/CN=morm_cert_user`, and fails without it. `require` with another CA fails with `UnknownIssuer`. Neither is pinned by a test.

**Fix.** Under `cfg(feature = "tls")`, add:

- a client-certificate case: `ssl_ca_file` and a `hostssl ... cert` line written through `COPY ... TO PROGRAM`, as the test already writes its certificates. It connects with `sslcert` and `sslkey`, checks `pg_stat_ssl.client_dn`, and fails without them.
- `require` with an `sslrootcert` naming another CA, refused.
- `sslcert` without `sslkey`, refused with `Error::Config` before any connection opens.

### S10-6 · blocks · the end-to-end check · `tests/tests/config.rs`

**What's wrong.** The end-to-end check is: "An app connects from `morm.toml` alone, and from environment variables alone, over TCP, Unix socket and TLS." The environment-only test, `an_app_connects_from_environment_variables_alone`, runs with the server's TLS off and `?sslmode=disable`. So nothing connects over TLS from environment variables alone; only `morm.toml` reaches TLS (`with_tls_a_tcp_connection_uses_it_by_default`).

**Fix.** Under `cfg(feature = "tls")`, with the server's TLS on and no file, connect from `DATABASE_URL` with no `sslmode`, and from `MORM_DB_HOST`, `MORM_DB_PORT`, `MORM_DB_USER` and `MORM_DB_NAME` alone. Check that each reports `ssl` true. Say so in the PR body's end-to-end result.

### S10-7 · blocks · T-0323 · `tests/tests/config.rs` (`without_tls_a_tcp_host_needs_it_and_prefer_warns`)

**What's wrong.** T-0323 lists "`prefer` with the `tls` feature off connects with R-0111's warning" under "against one with `ssl = off`". The test turns the server's TLS on (`server_ssl(true)`) before its `prefer` case, and never runs it against `ssl = off`.

**Fix.** Run the `prefer` case against `ssl = off` as well, keeping the `ssl = on` case, which shows no TLS is used even when the server offers it.

### S10-8 · blocks · R-1273 (what the shipped file tells users) · `crates/morm-core/src/config/settings.rs` (`sslrootcert`'s `about`), `crates/morm-core/morm.toml`

**What's wrong.** `sslrootcert`'s comment says "with require, setting it checks the chain too". `tls.rs` does the same for `prefer`: any mode but `verify-full` gets the chain-only verifier when `sslrootcert` is set. My probe confirms that `prefer` with another CA fails with `UnknownIssuer`, with no fallback to plain. libpq's `prefer` doesn't do that, so the file doesn't tell users what morm does.

**Fix.** Word the row's `about` text as "with require or prefer, setting it checks the chain too", which regenerates the line T-0320 compares. Or, if `prefer` should not check, change `tls.rs`. Recommendation: keep the stricter behaviour and fix the wording.

### S10-9 · blocks (trivial) · R-0061, R-0064 · `crates/morm-core/src/config.rs` (`Config::load`)

**What's wrong.** With `MORM_CONFIG` unset, a `./morm.toml` that exists but can't be read, such as one with no read permission or one that is a directory, fails with `MORM_CONFIG names morm.toml, which can't be read: ...`. `MORM_CONFIG` names nothing then, so the message points at the wrong cause.

**Fix.** When `MORM_CONFIG` is unset, say `morm.toml can't be read: ...`. Add a unit case, such as a directory named `morm.toml` loaded through `Config::load` in a temporary working directory, or factor the message so it can be tested without changing the working directory.

### S10-10 · blocks (trivial) · R-0048 · `crates/morm/src/tls.rs`, module doc

**What's wrong.** The module doc says "rustls, with ring as its crypto provider". The code, `Cargo.toml` and choice 9 use aws-lc-rs.

**Fix.** Say aws-lc-rs.

### S10-11 · blocks · "use this when" lines (`rules.md`, "When a step is done", item 5) · PR body

**What's wrong.** The PR body gives lines for `Db::connect`, `connect_as`, `connect_to` and `Db::options().min(n).max(n)` only. These new public calls have none:

- `morm_migrate::load_config()` and `load_config_from(..)`. `contracts.md` says `morm-migrate` is "used on its own as a library too".
- `ConnectOptions::connect`, `connect_as` and `connect_to`. These are arguably covered by `Db::options()`'s line.
- `morm-core`'s new public API: `Config::load`, `load_from`, `open` and `open_url`, `Connection::from_url`, `check_required` and `sslmode_for`, and `Host::sslmode`.

The lines feed step 50's README table, and nits are queued until after step 50, so this can't wait for the backlog. I grade it *blocks*.

**Fix.** Add lines for `morm-migrate`'s two functions. For `morm-core`'s config API, either give lines or state in the PR body, and in `morm-core`'s crate doc, that it is the crates' shared internals and not for apps, so it needs none. Recommendation: the latter for `morm-core`, lines for `morm-migrate`.

### S10-12 · blocks · design question for the owner · choice 3 · `crates/morm-core/src/config/file.rs` (`interpolate`)

**What's wrong.** A file value can't hold a literal `${`. `password = "a${b"` is refused (`a `${` in it has no closing `}``), and `password = "x${Y}z"` is read as a placeholder, unset when `Y` is. A password, `application_name` or path holding `${` can't be written in `morm.toml`, and nothing tells the user. Values from environment variables aren't interpolated, so they're unaffected.

**Options.**

- **(a) An escape:** `$${` writes a literal `${`, as Docker Compose does.
- **(b) Say so:** the shipped file's header says a value can't hold `${`, and such a value goes in its environment variable. The error for an unclosed `${` says the same.
- **(c) Leave it.**

**Recommendation:** (b). It needs no new syntax, keeps secrets in the environment as R-0060 advises, and matches what the loader already does.

### S10-13 · nit · PR body

The PR body's "Where each is tested" and end-to-end result should be updated after S10-5 to S10-7. Choice 9 should also say that `prefer` with `sslrootcert` checks the chain (S10-8).

### S10-14 · nit · `crates/morm-admin/src/main.rs`

The comment "Step 31 adds the commands." is a pointer to later work, in the same family as S10-4. `contracts.md`'s "`morm-admin` layout" already gives step 31 the dispatcher, so this one is recorded. Rewording it to "the dispatcher (step 31, `contracts.md`) keeps this load first" would make clear that T-0298 and T-0322's `morm-admin` tests must keep passing.

## The agent's own choices 1 to 16

- **1 and 2 (bounds, value forms):** sound. The plan's own bounds are as written: the stale-session settings (R-1268's list, bare numbers refused), `servers`, `check_schema`, and a `wait_timeout` that can't be off. The rest follow the plan's words. Steps 11 and 14 can tighten a row and its line together; T-0320 makes them.
- **3 (placeholders):** sound, apart from S10-12. An empty variable counting as unset keeps R-1273's "the shipped file is no file" property.
- **4 (URLs):** sound. Refusing an unknown query parameter, `options` among them, also stops a URL from smuggling `-c TimeZone=..`. No message repeats the URL; tested.
- **5 (`[database.migration]`):** sound and consistent with R-0078 ("using the same host and database") and R-1277. Refusing a password with no user or URL is reasonable, and the shipped file loads alike with and without it (T-0320 checks it).
- **6 (profiles):** sound. `MORM_DB_*` not overriding a profile's own fields is what lets a replica keep its `host`. Inheriting `[database]`'s password follows R-0113 literally.
- **7 (`connect_to(url)`):** sound. It treats the URL as a URL of its own, R-1277's rule, and its "use this when" line says so.
- **8 (required `user` and `name`):** matches R-1273, which says `name` and `user` have no default. They're checked before any connection opens. See S10-2 for the message.
- **9 (TLS):** sound, and checked on real servers above. `verify-ca` maps only the name errors to success, after webpki has checked the chain; the name is checked after the chain in rustls 0.23. Refusing `verify-*` with no `sslrootcert` matches step 50's sslmode notice ("`verify-full` does, with `sslrootcert`"). The aws-lc-rs reason is true (the deprecation is quoted above). See S10-8.
- **10 (`Error::Connect` with morm's message):** within the contract's `Connect(Box<tokio_postgres::Error>)`. The added cause in `Display` is right: tokio-postgres 0.7.18's `Display` writes only the error's kind.
- **11 (`Db` until step 11):** see S10-4.
- **12 to 16:** sound.

**New dependencies:**

- `toml` in `morm-core` is the only one there, and not async.
- `tokio` (`rt`, `net`, `time`) and tokio-postgres's `runtime` feature in `morm` follow "Tokio only".
- `rustls` and `tokio-rustls` are behind `tls` (R-0048, R-0019).
- `rcgen` is in `morm-tests` only.
- `tests/tests/workspace.rs`'s allowed list is updated.

## Secrets

No password or URL with a password reaches a message, a warning or `Debug` output:

- `Password`'s `Debug` is `***`, and `Config`'s `Debug` test checks three sources.
- `bad_value` never repeats a `Secret` or `Url` value.
- URL errors never repeat the URL, and the test checks four malformed URLs.
- A TOML syntax error gives only the line number, and that is tested.
- R-1282's password warning names neither value, and that is tested.
- Driver errors carry no password.

## README notices and the shipped file

The shipped `morm.toml` has the `# WARNING:` lines R-1273 lists: `check_schema`, `stale_pending_expiry` (naming `"off"` and `"0s"`), `stale_pending_max`, `sslmode` (naming `"disable"`, `"prefer"` and the notice on `sslmode`) and `servers` (naming `"one"` and the notice beside `read_only` and host lists). The header says every value is the default and that unknown keys stop the app. The notices themselves are step 50's, whose `sslmode` notice already says what this step built: `require` encrypts without checking, and `verify-full` checks with `sslrootcert`. Nothing new in this step silences a check beyond those settings. The only addition to what users are told is S10-8.

## Step 04 (PR #8) beside this step

`git merge-tree` of `origin/step-10-config` and `origin/step-04-model-core` (`9576213`) conflicts in four files:

- `Cargo.lock`
- `crates/morm/Cargo.toml`: PR #8 makes `serde` non-optional and `outbox = []`, while PR #9 adds `tokio`, `rustls` and `tokio-rustls` and the `tls` feature.
- `tests/Cargo.toml`: PR #8 adds `serde` and the `mgr` feature, while PR #9 adds `morm-core`, `rcgen` and the `tls` feature.
- `tests/tests/workspace.rs`: both edit `morm`'s allowed list.

All four are adjacent-line edits with no semantic clash. `ci.yml`, `crates/morm/src/lib.rs`, `tests/src/lib.rs` and `tests/tests/repo_policy.rs` merge cleanly. Whichever merges second needs a rebase that keeps both sides, and `Cargo.lock` regenerated with `--locked` checked.

## The open question: `search_path` behind PgBouncer (not decided here)

Three things bear on it:

1. **Step 12 already decides part of it.** R-0670 says that behind PgBouncer only `application_name` and `TimeZone` go at startup, and that `lock_timeout`, `idle_in_transaction_session_timeout`, `client_connection_check_interval` and `search_path` go on the role with `ALTER ROLE`. So sending no `search_path` with `pooler = "transaction"`, as PR #9 does, matches R-0670. The question is really whether a startup check backs it, as R-1234 does for `TimeZone`, which is the PR's option (a), or a README line alone, option (c). Option (b), `-c search_path` with PgBouncer's `track_extra_parameters`, departs from R-0670. I didn't verify here which PgBouncer version has that setting.
2. **R-1272's advice clashes behind PgBouncer.** It says to "set `search_path` per pool rather than per transaction, one `[pools.<name>]` per tenant schema". Behind PgBouncer in transaction mode a pool's `search_path` isn't sent, so that works only if each such pool logs in as its own role with its own role-level `search_path`. Whatever the owner picks, R-1272's advice should say so behind a pooler. Under (a), the check would refuse a profile whose `search_path` differs from its role's, so the advice and the check must agree.
3. **Option (b) depends on S10-1.** It would send `search_path` in `options` through PgBouncer too, so S10-1's fix must land first.

Until the owner answers, a `search_path` set with `pooler = "transaction"` is ignored without a warning.
