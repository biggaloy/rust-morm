# Step 10, review 2 (a check): PR #9 at `89443c0`

Review 2 under "Review cap" for step 10 (config, TLS and connecting), PR #9, branch `step-10-config`, head `89443c0`. Scope: the fix round, `git diff ba6329b f15ee2c` (`8065d99`, `22ac628`, `dd8d235`, `af6cd6f`, `266433d`, `f15ee2c`), leaving out what the merge of main (`89443c0`) brought in. That merge touches only `plans/` records, and its one conflict was the generated `decisions_by_step.md`. Read, on the PR branch: `rules.md`, `contracts.md`, `steps/10-config.md` and its Reads list, and the changed parts of steps 11, 14, 41 and 50. Read on `origin/main`: `reviews/step-10-review-1.md`, INDEX's step 10 Decisions entries and the PR body. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 2 (S10-15, S10-16).
  - S10-15 is S10-1 again, through bytes outside ASCII. Postgres splits `options` with the C library's `isspace()` under the database's `LC_CTYPE`. Where that locale counts byte `0xA0` or `0x85` as a space, a `search_path` holding `à`, a no-break space or `Ņ` ends early, and the rest becomes more `-c` settings. That overrides `TimeZone` and sets anything else. I showed this on real Postgres 18.6 and 17.11 servers, through `morm.toml` and through `MORM_DB_SEARCH_PATH`.
  - S10-16 is smaller: the configured `search_path` isn't checked against Postgres's list syntax, so R-1234's new comparison has no defined result for a value Postgres can't read.
- **Nits:** 1 (S10-17, records only).
- **Review 1's blocking findings:** S10-2 to S10-12 are fixed as recommended, with S10-4 and S10-12 as the owner decided. S10-1 is fixed for every ASCII character but not beyond, which is S10-15.
- **The `search_path` answer:** written in as decided. The changed IDs say what they said before, apart from it.
- **Choices 17 to 24:** sound, apart from choice 17's "a non-ASCII schema name stays allowed", which S10-15 contradicts.
- **Secrets:** nothing new reaches a message.
- **Regressions:** none found.
- **Ready to merge?** No. S10-15 and S10-16 need a fix round, then review 3.

## Checks run

- On `89443c0`:
  - `check_coverage.py --step 10 --code crates tests benches fuzz .github` and the plain form: 1296 requirements, 335 test obligations, 0 problems, both. With an empty `--code` directory the same command reports 66 problems, so the run really read the code.
  - `check_step_refs.py`: 214 pairs, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap.
  - `decisions_by_step.py`: 191 Decisions, 23 gaps, every one a step 04 Decision (`Step 04's questions`, `review 1 choices`, `fix round 1 landed`, `fix round 2 landed`), none of them step 10's. With main's INDEX as of `706392a` put in its place, there are 194 Decisions and 26 gaps, again all step 04's. `git merge-tree` of `origin/main` and the PR merges cleanly.
- **Manifest:** `git diff ba6329b f15ee2c -- plans/plan-approved/tools/manifest.json` changes exactly R-1117, R-1119, R-1234, R-1237, R-1272, R-1273, T-0297 and T-0320. Those are the IDs INDEX's "Step 10's fix round 1 landed" entry and the PR body list. No IDs are new.
- **CI on `89443c0`:** green on both runs, push (`48507701221`) and pull request (`48507710014`). Every job passed: coverage, fmt, clippy, unit, trybuild, doc, msrv, features, pooler and ci. The integration job ran on Postgres 15 to 18 over TCP and a socket, with `tests/tests/config.rs` at 14 passed without `tls` and 16 with it.
- **Local runs.** These used throwaway servers under `~/.claude/scratch/s10r2`, with `CARGO_HOME` and the target directory in this worktree's scratch, on Postgres 18.6 (the Manjaro package) and 17.11 (`/opt/pgsql-17`):
  - `cargo test -p morm-core -p morm -p morm-migrate -p morm-admin` and `cargo test -p morm --features tls --lib` passed.
  - `cargo test -p morm-tests --test config` passed, 14 on 18 and on 17, and 16 with `--features tls` on both.
- **My probes.** I wrote a test file in a scratch checkout, never pushed and since deleted. It connects through `Db::connect` and reads `SHOW` through `__client()`.
  - **No-break-space locale.** I built a glibc locale identical to `en_US` except that its `space` class adds U+0085 and U+00A0. I compiled it for ISO-8859-1, and initdb'd clusters on 18.6 and 17.11 with `--encoding=LATIN1` and that locale. This stands for a C library whose `isspace()` counts those bytes, which no glibc locale on this machine does (all 505 checked). On both servers, `search_path` set to each of these values, from `morm.toml` and from `MORM_DB_SEARCH_PATH`, connected as follows:
    - `"xà-cTimeZone=America/Lima"` (`à` is `C3 A0`): `TimeZone` `America/Lima`, `search_path` `x\xC3`.
    - `"public -cTimeZone=America/Lima"`: `TimeZone` `America/Lima`.
    - `"xŅ-cstatement_timeout=7ms"` (`Ņ` is `C5 85`): `statement_timeout` `7ms`.
  - **Which locale counts.** On the same cluster, a database made with `UTF8` and `C.UTF-8` didn't split. psql with the same `PGOPTIONS` reported `UTC`. So the database's `LC_CTYPE` is what counts, not the server's environment.
  - **Escaping can't help.** With psql, a backslash before the character (`x\à`) still split at `0xA0`. Only a backslash between the two bytes, before the `0xA0` itself, kept it inside the value. A Rust `&str` can't hold that, since it splits a UTF-8 character.
  - **Plain UTF-8 server.** On a stock 18.6 cluster (`UTF8`, `C.UTF-8`), every one of those values connected in `UTC` with no timeout, the whole text taken as the `search_path`.
  - **Other ways in, all closed:**
    - A NUL in `application_name`, `user` or `name`, from `morm.toml` and from `DATABASE_URL`, fails with `Error::Connect` (`string contains embedded null`). tokio-postgres refuses it before anything is sent.
    - `?options=` in `DATABASE_URL` is refused with `Error::Config`.
    - An `application_name` with spaces and `-c TimeZone=...` in a URL is a separate startup parameter, and connects in `UTC`.
    - With `pooler = "transaction"`, `options` holds only `-c TimeZone=UTC`.
    - `Db::options()` has no `search_path` setter.
  - **List syntax.** `search_path` set to `app,,public`, `"unterminated` or `a b` loads, then the connection fails with `Error::Connect`: `FATAL: invalid value for parameter "search_path" ... List syntax is invalid` (S10-16).

## Review 1's findings

- **S10-1:** fixed for ASCII as recommended:
  - `Kind::SearchPath` refuses U+0000 to U+001F and U+007F at load, naming the setting, its source and the character, from the file, a placeholder, a profile and `MORM_DB_SEARCH_PATH`.
  - `options()` escapes every ASCII whitespace character.
  - There are unit tests of both, and the integration test proves the refusal against a reachable server, on 18 and 17.
  - Not fixed beyond ASCII: S10-15.
- **S10-2:** fixed. A missing `user` or `name` names the placeholder's unset variables first, in `[database]`, a profile and `[database.migration]`, with tests for one variable and for two. `Unset` takes no part in `Connection`'s equality, so the shipped file still equals no file (choice 18).
- **S10-3:** fixed. `[database.migratoin]` and `[pools.x.servr]` suggest the table, and `[pool.jobs]` suggests `[pools.jobs]`. The unit and integration tests cover them through `connect` and `connect_as`.
- **S10-4 (a):** as decided.
  - `contracts.md` lists `__opened()` and `__client()` under `impl Db` with their later owners.
  - Step 10's deliverables name the interim `Db`. Step 11's keep `__opened()` and change `__client()`, and step 14's remove `__client()`. `check_step_refs.py` explains step 11's mentions of step 10.
  - The `dead_code` `config` field is gone.
  - The code's comments point at `contracts.md`. The remaining `unimplemented!("step 11")` stubs are step 03's frozen-stub pattern.
- **S10-5:** fixed. These were run with `tls` on 18 and 17 here and in CI:
  - The client certificate logs in under `cert` auth with `verify-full` and `require`, from the file and from the variables (`client_dn` `/CN=morm_cert_user`), and the login is refused without it.
  - `sslcert` or `sslkey` alone is refused before any connection opens.
  - `require` and `prefer` with a foreign `sslrootcert` fail with `UnknownIssuer`.
- **S10-6:** fixed. `DATABASE_URL` alone and `MORM_DB_*` alone reach TLS with `sslmode` set nowhere.
- **S10-7:** fixed. The `prefer` case runs against `ssl = on` and `ssl = off`.
- **S10-8 to S10-10:** fixed as recommended.
  - `sslrootcert`'s `about` text and the shipped line say "require or prefer".
  - `read_file` names `MORM_CONFIG` only when it named the file, and there is a unit test for that.
  - `tls.rs` names aws-lc-rs.
- **S10-11:** fixed. The PR body has lines for `load_config()` and `load_config_from(..)`. `morm-core`'s crate doc and the PR body say its config API is shared internals, with no line.
- **S10-12 (b):** as decided.
  - The shipped file's header says a value can't hold a literal `${` and where such a value goes. T-0320's test checks two phrases of it.
  - The unclosed-`${` message says the same without repeating the value, which a unit test checks.
  - R-1273 and T-0320 say so.
- **S10-13 and S10-14:** queued, not raised.

## The `search_path` answer

As the owner decided:

- **R-1234:** step 41's check reads `current_setting('search_path')` in the same statement. It compares that with the configured value, both read as Postgres reads a list, and refuses with `Error::Config` naming both and `ALTER ROLE`. The check comes after the zone and before schema findings, is skipped at start with `check_schema = "off"`, and runs in `db.check_schema()`.
- **T-0297:** pins the role with none (`"$user", public`), `APP, Public` against `app,public`, `'app, public'` and `"App"` refused, the zone named first, `"off"`, and the direct connection.
- **R-1272:** says each tenant pool behind PgBouncer needs its own login role with that `search_path`.
- **R-1237 and R-1119:** say the check exists and what turning it off gives up. **R-1117:** says the same.

Every change is an addition. The zone text of R-1234 and T-0297, and the earlier text of R-1117, R-1119, R-1237 and R-1272, are word for word as before, apart from R-1237's one sentence that now goes on with an example. I checked the PR body's probes against what Postgres does: `ALTER ROLE ... SET search_path = APP, Public` stores `app, public` because the parser folds unquoted names. This is consistent with R-0670, step 12's rule that `search_path` goes on the role behind PgBouncer.

## The fix's own choices 17 to 24

- **17:** contradicted by S10-15, because a non-ASCII `search_path` is exactly what still injects on such a server. The escaped values in messages (`escape_debug`) are sound. See also S10-17 for the empty value.
- **18 to 20:** sound. They agree with `contracts.md` and the step text.
- **21:** sound, and the folding and quoting rules match Postgres. S10-16 covers the one case it leaves undefined. Writing the rule into R-1234 and T-0297 rather than new IDs is right, given `check_coverage.py`'s contiguous IDs.
- **22 to 24:** sound. Choice 23's `pg_hba.conf` line matches only `morm_cert_user`. With `ssl_ca_file` reset after the test, the server asks for no client certificate, so that role's `cert` login fails and the line left behind opens nothing.

## Secrets

Secrets still reach no message, log or `Debug` output:

- **Escaped values:** the new escaped value in `bad_value` applies only to kinds other than `Secret` and `Url`, which are never shown.
- **Unset placeholders:** the `Unset` record holds variable names, never values, and only `user` and `name` reach a message.
- **Placeholder errors:** the unclosed-`${` and bad-name messages carry no part of the value. The unit test checks that `a${b` in a password isn't repeated.
- **NUL errors:** the NUL refusals above name no value.

## Findings

### S10-15 · blocks · R-0109, R-1205, R-1206 (S10-1 again) · `crates/morm-core/src/config/settings.rs` (`Kind::SearchPath`), `crates/morm/src/connect.rs` (`options`)

**What's wrong.** Postgres's `pg_split_opts` splits the `options` startup parameter at every byte for which the C library's `isspace()` is true, under the connecting database's `LC_CTYPE`. A backslash protects only the next single byte. The fix refuses ASCII control characters and escapes ASCII whitespace. It lets every non-ASCII character through, on purpose (choice 17). Where the database's locale counts byte `0xA0` or `0x85` as a space, a `search_path` holding any character whose UTF-8 form contains one of those bytes ends the value there. Such characters include `à` (`C3 A0`), U+00A0 (`C2 A0`) and `Ņ` (`C5 85`). The rest then becomes more `-c` settings, which come after `-c TimeZone=UTC` and win. That breaks R-1206 ("No setting or environment variable changes the session's zone") and R-1205 ("Nothing overrides it"), and lets any setting in.

There's a second effect on such a server. A legitimate non-ASCII schema name in `search_path`, such as `città`, is cut off with no error. The session then runs with a `search_path` ending in a stray `\xC3`, so unqualified names silently resolve elsewhere.

`options()`'s comment and the PR body say every whitespace character Postgres splits at is escaped, which isn't so. Per-character escaping can't fix it either: the backslash must sit before the `0xA0` byte, inside the UTF-8 character, which no `&str` passed to `tokio_postgres::Config::options` can hold.

**Would it make the library behave wrongly?** Yes, on servers whose libc locale counts those bytes as spaces: the session's zone and any other setting can be changed from `morm.toml` or an environment variable, and a non-ASCII `search_path` is silently wrong. On Linux with glibc it doesn't happen. None of the 505 locales installed here counts a byte above `0x7F` as a space, and the stock UTF-8 server took each value whole.

I couldn't run macOS, BSD or Windows servers. PostgreSQL's own SQL scanner uses `scanner_isspace()` rather than `isspace()`, because `isspace()` is locale-dependent. macOS's C library is widely reported to count `0x85` and `0xA0` as spaces in UTF-8 locales, the usual developer setup. That is not verified here.

**Evidence.** On Postgres 18.6 and 17.11, the probes above (the locale whose `space` class adds U+0085 and U+00A0, a `LATIN1` database) gave these results, from `morm.toml` and `MORM_DB_SEARCH_PATH` alike:

- `"xà-cTimeZone=America/Lima"` connected with `TimeZone` `America/Lima`.
- `"public -cTimeZone=America/Lima"` the same.
- `"xŅ-cstatement_timeout=7ms"` with `statement_timeout` `7ms`.

A `UTF8`/`C.UTF-8` database on that same cluster didn't split. Neither did a stock cluster.

**Fix.** Recommended: (a). Option (a) follows S10-1's own recommendation, refusing at load what Postgres would read as the end of the value. Option (b) needs a design choice the owner hasn't made.

- **(a) Refuse every non-ASCII character in `search_path` at load,** as control characters are refused, with `Error::Config` naming the setting, its source and the character. The message should say that a schema with a non-ASCII name is reached by qualifying names with it, or through the role's own `search_path` (`ALTER ROLE ... SET search_path`).
  - Make `options()` a second guard: `Connector::new` refuses a connection whose `search_path` isn't ASCII, whatever built it, since `Connection`'s fields are public.
  - Change the row's allowed text and the shipped line to say ASCII schema names.
  - Correct choice 17 and the PR body.
  - Tests: unit tests of the refusal for U+00A0, `à` and `Ņ` from the file, a placeholder, a profile and the variable; and `options()`'s guard.
  - Optionally, an integration case using this review's locale technique, which needs `localedef`. Otherwise say plainly that the server-side split was shown only here.
- **(b) Keep non-ASCII schema names** by sending a `search_path` that isn't pure ASCII with `SET search_path` after the login, rather than in `options`, on direct connections only. This costs one round trip on those connections and departs from R-0109's "set on every connection" as a startup parameter.

### S10-16 · blocks · R-1234 (step 41), R-0109 · `crates/morm-core/src/config/settings.rs` (`Kind::SearchPath`), `steps/41-rolling.md`

**What's wrong.** The loader accepts any `search_path` without a control character, though the row's allowed text and the shipped file say "schema names, comma-separated". It accepts values Postgres's list syntax refuses: an empty element (`app,,public`), an unquoted name holding a space (`a b`) or an unclosed quote (`"unterminated`).

- **Straight to Postgres,** such a value fails the open with `Error::Connect` and Postgres's `FATAL: invalid value for parameter "search_path"`. That is loud, but it isn't the `Error::Config` naming the source that every other invalid value gets before any connection opens.
- **Behind PgBouncer with `pooler = "transaction"`,** nothing is sent, so nothing refuses it. R-1234's new comparison reads the configured value "as Postgres reads one", which has no result for a value Postgres can't read. Step 41's builder is left to guess, and could pass a pool on a value Postgres would have refused, or fail it with an `ALTER ROLE ... SET search_path = <configured>` hint that itself fails.

**Would it make the library behave wrongly?** Not today: the direct case fails loudly. It is a gap in R-1234, written by this fix, which the owner's rule on gaps doesn't allow to stay open.

**Evidence.** On 18.6, `search_path` set to `app,,public`, `"unterminated` and `a b` each loaded, and the open failed with `Error::Connect`: `FATAL: invalid value for parameter "search_path" ... List syntax is invalid.`

**Fix.**

- **Loader:** refuse at load, with `Error::Config` naming the setting and its source, a `search_path` that Postgres's list syntax refuses. The syntax is that of `SplitIdentifierString`, the same reading R-1234 already describes: names separated by commas, spaces around each ignored, double-quoted names with `""` for a quote, no empty name and no unclosed quote. The parser R-1234 needs can be the one the loader uses.
- **R-1234:** add one clause saying the configured value is always a valid list, because loading refused any other.
- **Tests:** unit cases for the three values above, and the shipped default and `"$user", public` still accepted.

S10-15's fix can share this check.

### S10-17 · nit · PR body (choice 17)

- **The empty value.** `Kind::SearchPath` refuses an empty `search_path` ("it can't be empty"), which `Kind::Text` accepted and Postgres accepts too, as a path with no schema. That is a reasonable choice, since R-0109 wants a path set, but it is one of the fix's own choices and the PR body doesn't list it. Add it to choice 17.
- **S10-1's line.** The PR body's S10-1 line says `options()` "escapes every whitespace character Postgres splits at". After S10-15's fix it should say what is refused and escaped.
