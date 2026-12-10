# Step 10, review 3 (the last full review): PR #9 at `208853e`

Review 3 under "Review cap" for step 10 (config, TLS and connecting), PR #9, branch `step-10-config`, head `208853e`. Scope: the fix round, `git diff 89443c0 origin/step-10-config` (`f40d18d`, `3612929`, `89404c1`, `208853e`), and anything blocking that remains in the PR. Read on the PR branch: `rules.md`, `contracts.md`, `steps/10-config.md` and its Reads list, and step 41's R-1234. Read on `origin/main`: `reviews/step-10-review-2.md`, INDEX's step 10 Decisions entries and the PR body. `plans/models/` wasn't read or run. The two questions with the owner (unquoted non-ASCII capitals in one-byte-encoding databases; the nightly and release workflows' test setup) aren't decided here, and S10-17 isn't raised.

## Summary

- **Blocks:** 4 (S10-18 to S10-21). None of them reopens S10-15. No source, encoding or locale I tried gets any setting other than `search_path` into a session, and every `search_path` took effect whole.
  - **S10-19** is the one that could make the library behave wrongly, and only in a narrow case. The shared parser cuts each name to 63 bytes of UTF-8. Postgres cuts at 63 bytes of the database's encoding. So in a `LATIN1`, `WIN1252` or `EUC_JP` database, step 41's comparison would call two different long schema names equal, and pass a pool it should refuse. This happens only behind PgBouncer, and it stays silent.
  - **S10-18** is wording: "a control character" in R-0109, the settings row and the shipped file, while only ASCII ones are refused.
  - **S10-20** is test tags: step 10's parser tests are tagged R-1234, step 41's requirement, so step 41's coverage gate for R-1234 is already met.
  - **S10-21:** after `RESET search_path`, `RESET ALL` or `DISCARD ALL`, a non-ASCII `search_path` reverts to the role's, while an ASCII one stays. Nothing says so.
- **Nits:** 2 (S10-22, S10-23).
- **Review 2's blocking findings:** S10-15 is fixed as the owner decided (b), and S10-16 as recommended.
- **The parser agrees with Postgres:** on 30,000 generated values, on 18.6 and 17.11, apart from S10-19's cut, which shows only outside `UTF8`.
- **Choices 25 to 29:** sound, apart from choice 27's cut (S10-19).
- **Secrets:** nothing new reaches a message, log or `Debug` output.
- **Regressions:** none found.
- **Ready to merge?** Not as it stands, apart from the two questions. S10-19 needs a fix, or the owner's ruling as part of question 2, since it is that question's area. S10-18, S10-20 and S10-21 are small text or tag fixes. Under "Review cap" they go to the backlog unless the coordinator takes them in the same round.

## Checks run

- **On the PR tree at `208853e`** (exported with `git archive`, so read-only):
  - `check_coverage.py --step 10 --code crates tests benches fuzz .github` and the plain form: 1296 requirements, 335 test obligations, 0 problems, both.
  - `check_step_refs.py`: 216 pairs (110 read, 106 explained), 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap.
  - `decisions_by_step.py`: 191 Decisions, 23 gaps, every one a step 04 Decision (`Step 04's questions` 12, `review 1 choices` 5, `fix round 1 landed` 4, `fix round 2 landed` 2). With main's INDEX as of `91b5001` in its place: 198 Decisions, 34 gaps. Every one is a step 04 span (`varchar(n)`, `was = "<old field>"`, `name = "<prefix>"`, `#[morm::columns]`, `NameKind::Check`, `OrDefault::Default` and the like), including the 4 listed under step 10 through the shared "Steps 04 and 10, review 2 choices" and "Step 04's fix round 3 landed". No step 10 span is missing.
- **Manifest:** `git diff 89443c0 origin/step-10-config -- plans/plan-approved/tools/manifest.json` changes exactly R-0109, R-1205 and R-1234, the IDs INDEX's "Step 10's fix round 2 landed" and the PR body list. No new IDs. `coverage.md`'s excerpts of the three are unchanged and still match.
- **CI on `208853e`:** green on both runs, push (`48543727414`) and pull request (`48543737039`). Every job passed: unit, features, coverage, trybuild, doc, msrv, clippy, fmt, pooler, ci, and integration on Postgres 15 to 18 over TCP and a socket. `tests/tests/config.rs` passed 17 without `tls` and 19 with it, with the three new tests passing in each integration job.
- **Local runs.** Throwaway servers under `~/.claude/scratch/s10r3`, with the target directory in this worktree's scratch, on Postgres 18.6 (the Manjaro package) and 17.11 (`/opt/pgsql-17`):
  - `cargo test -p morm-core -p morm -p morm-migrate -p morm-admin` and `cargo test -p morm --features tls --lib` passed.
  - `cargo test -p morm-tests --test config` passed 17 on 18 and on 17, and 19 with `--features tls` on both.
- **My probes.** A test file in the exported tree, never pushed and since deleted. It runs on the test helper's servers, the space-locale server among them, on 18.6 and 17.11, with and without `tls`.
  - **P1, the parser against Postgres.** I generated 30,000 values from `a b B Q à À ß Ņ É İ K` (U+212A), U+00A0, U+0085, `"`, `""`, `,`, space, tab, newline, CR, VT, FF, `$`, `-`, `=` and `\`, one in seven with a 30 to 70 character name.
    - Each value went through `parse` and through the server's `set_config('search_path', $1, false)`.
    - Where both accepted a value, I created every schema the parser named. I then compared the parser's list, without duplicates, with `current_schemas(false)`.
    - Result, on both versions: 17,071 accepted by both with equal lists, 12,929 refused by both, 0 disagreeing. Folding (`K`, `İ` and `À` stay unfolded in `UTF8`), quoting, `""`, VT and FF as spaces, and the 63-byte cut all agree in a `UTF8` database.
  - **P2, injection through every source,** on a `LATIN1` database whose locale counts `0x85` and `0xA0` as spaces (the PR's `space_locale.sh`). The raw driver given `-c search_path=xà-cTimeZone=America/Lima` there got `America/Lima`, so the split was live.
    - Values: `xà-cTimeZone=America/Lima`, `x<U+0085>-cTimeZone=America/Lima`, `public,<U+00A0>-cstatement_timeout=7ms`, `"q à -c TimeZone=America/Lima"`, `"q -c TimeZone=America/Lima"` (ASCII, so in `options`, escaped), `"a\ -cTimeZone=America/Lima"`, `"a\\ -clock_timeout=5ms"`, `"x<U+00A0>\-clock_timeout=5ms"` and `"ÿ<U+00A0>-clock_timeout=5ms"`.
    - Sources: `[database]` in the file, `MORM_DB_SEARCH_PATH`, a `${VAR}` placeholder, `[pools.jobs]` through `connect_as` and through `MORM_POOL`, `connect_to(url)`, `Db::options().connect_to(url)`, and `DATABASE_URL` with the variable.
    - Every combination, 72 per run and 288 across the four runs, connected with `TimeZone` `UTC`, `statement_timeout` and `lock_timeout` `0`, and `SHOW search_path` equal to the value whole.
  - **P4, encodings.** `città, public`, `"Ünï", public` and `xŅ`, on databases in `SQL_ASCII`, `EUC_JP`, `WIN1252` and `LATIN1`:
    - Each value is set whole in `UTC`, or, where the encoding can't hold `Ņ` (`WIN1252`, `LATIN1`), the open fails with `Error::Connect` (`character with byte sequence 0xc5 0x85 ... has no equivalent`).
    - Logged in as a role whose own path is `evil, pg_catalog`, with `evil.set_config(text, text, boolean)` in that schema, `città, public` is still set whole. The qualified call holds.
  - **P3, resetting the session:** see S10-21.
  - **Truncation,** on a fresh 18.6 server with `PGCLIENTENCODING=UTF8`: see S10-19.
  - **Other ways in, still closed:** `?options=` in a URL is refused, and a URL can't carry `search_path` (choice 7). `application_name`, `user` and `name` are separate startup parameters, never split. tokio-postgres 0.7.18 sends only `client_encoding`, `user`, `database`, `options` and `application_name` (`connect_raw.rs`), and `client_encoding=UTF8` as a startup parameter outranks a role's or database's setting. `Connection` is `#[non_exhaustive]`, so no app builds one past the loader.

## Review 2's findings

- **S10-15 (b):** fixed as decided.
  - An ASCII `search_path` still goes in `options`, escaped (`search_path_at_login`). A value with any non-ASCII character never does. On a direct connection, it's set before the client is handed back, by `SELECT pg_catalog.set_config('search_path', $1, false)` with a `TEXT` parameter, inside `connect_timeout`, on the TLS and plain paths alike. Behind PgBouncer nothing is sent either way.
  - The owner's entry says "with `SET`". `set_config(..., false)` is `SET`'s function form, and choice 25 says why it's used: a `SET` would need each name re-quoted, folding as the database does. It doesn't depart from the decision.
  - The unit test covers values built past the loader. The integration test, run on the crafted locale in CI on 15 to 18, shows the split is live and that morm sets nothing else.
- **S10-16:** fixed as recommended.
  - `search_path::parse` is Postgres's `SplitIdentifierString`. `Kind::SearchPath` refuses what it refuses, with `Error::Config` naming the setting and its source, from the file, a placeholder, a profile and the variable.
  - R-1234 says the configured value is always a valid list, and step 41 reads both lists through the same parser.
  - The 21-value integration test agrees with the server on 15 to 18, and P1 extends that to 30,000 values on 17 and 18.
- **S10-17:** queued, not raised.

## The parser, R-0109, R-1205 and R-1234

- **The parser** agrees with Postgres's list syntax in every respect P1 checked, and with its 63-byte cut in a `UTF8` database. The cut is wrong in a database with another encoding (S10-19).
- **R-0109** says what the code does: each way of sending, the escaping, the one round trip, nothing behind PgBouncer, and what loading refuses. Three things don't match:
  - "A control character" means ASCII ones only (S10-18).
  - "Before the connection runs anything else" isn't quite so (S10-22).
  - "Read whole, as the startup parameter would have read it" holds for reading but not after a reset (S10-21).
- **R-1205's** new sentence is true: `options` holds `-c TimeZone=UTC` first, and after it only an escaped ASCII `search_path`.
- **R-1234's** additions are consistent with step 10's code: set at login or just after it, both lists through the parser, the configured one always valid.

## The fix's own choices 25 to 29

- **25 (`set_config`, not `SET`):** sound. P2 and P4 show the value is read whole, and the role's own `evil.set_config` doesn't stand in for it.
- **26 (a failure is `Error::Connect`, inside `connect_timeout`):** sound. With several hosts, the next host is tried, as for any open failure.
- **27 (the public parser):** sound apart from the 63-byte cut (S10-19). It also now accepts a value of spaces alone, which reads as the same empty list the refused `""` gives. That is S10-17's subject, and the backlog entry should cover both.
- **28 (the locale test):** sound. It never skips. CI builds the locale in the service container, and the split showed there.
- **29 (the row's and the shipped file's comments):** sound, apart from S10-18's "control character".

## Secrets

The new paths add nothing that could carry a secret:

- **The list-syntax messages:** `ListError`'s messages never repeat the value.
- **The `set_config` failure:** it carries only Postgres's message about the `search_path` value, which isn't secret.
- **Tests:** the new tests log no password.
- **`Debug` output:** `Connection`'s `Debug` and the masking are unchanged.

## Findings

### S10-18 · blocks · R-0109 · `steps/10-config.md`, `crates/morm-core/src/config/settings.rs` (the `search_path` row's allowed text, `Kind::SearchPath`), `crates/morm-core/morm.toml`

**What's wrong.** Three places say loading refuses "a value holding a control character", and the row's allowed text and the shipped file say "with no tab, newline or other control character": R-0109, the settings row and the shipped file. The code refuses only ASCII control characters (`char::is_ascii_control`: U+0000 to U+001F and U+007F). A C1 control character such as U+0085 is accepted. Read literally, R-0109 isn't built as written.

**Would it make the library behave wrongly, lose data or mislead a user?** No. A non-ASCII value goes through `set_config`, never `options`. P2 shows `x<U+0085>-cTimeZone=America/Lima` set whole in `UTC` on the space locale. The text only overstates what's refused.

**Fix.** Say "an ASCII control character (U+0000 to U+001F, or U+007F)" in R-0109, the row's allowed text, the shipped line and `Kind::SearchPath`'s doc. Refusing C1 controls too would also be consistent, but it isn't needed.

### S10-19 · blocks · R-1234 (step 41), choice 27 · `crates/morm-core/src/config/search_path.rs` (`cut`)

**What's wrong.** `parse` cuts each name to 63 bytes of its UTF-8 form, and the module says "as Postgres cuts an identifier". Postgres cuts at 63 bytes of the database's encoding (`truncate_identifier`, `pg_mbcliplen`). Those agree only in `UTF8` and `SQL_ASCII`.

On a fresh 18.6 server, with the client in `UTF8`:

- **In `LATIN1`:** a 41-character name, 40 `à` then `x`, is kept whole as 41 bytes. Postgres treats `…x` and `…y` as different schemas. `parse` cuts both to the same 31 `à`.
- **In `EUC_JP`:** 25 `漢` then `x` is kept whole (26 characters). In `UTF8` Postgres cuts the same name to 21 characters, as `parse` does everywhere.

R-1234's comparison reads both lists through `parse`. So behind PgBouncer, in any database not in `UTF8`, a session whose `search_path` names a different schema can compare equal to the configured one, when the two names agree on their first 63 UTF-8 bytes. Step 41 then passes a pool it should refuse. The cut can only make two names equal, never make equal names differ.

**Would it make the library behave wrongly?** Yes, in a narrow case and silently. Unqualified names would resolve in a schema other than the configured one. That needs `pooler = "transaction"`, a database not in `UTF8`, and two schema names over 63 UTF-8 bytes that share those bytes. A direct connection always passes R-1234 anyway, because morm sets the path itself. Nothing in step 10 compares lists, so nothing is wrong yet; step 41 would inherit it.

**Fix.** Recommended: drop the cut, so the comparison reads names whole. Then a difference between the two can only be a refusal, which is loud and names `ALTER ROLE ... SET search_path = <configured>`, never a silent pass. The one case it adds is in a `UTF8` database: a role path holding a name over 63 bytes and a configured name equal to Postgres's cut of it. That is refused until the role's path is set to the configured text. Correct choice 27 and the module doc.

This sits in question 2's area, the parser not knowing the database's encoding. If the owner prefers to settle both together, option (b) there, letting the server read the configured list, covers this too.

### S10-20 · blocks · R-1234 (step 41) · `crates/morm-core/src/config/search_path.rs`, `crates/morm-core/src/config/tests.rs`, `tests/tests/config.rs`

**What's wrong.** Four of step 10's tests are tagged `covers: R-0109, R-1234`: the parser's two unit tests, the loader's list-syntax test and the list-syntax integration test. R-1234 is step 41's startup check of the session's zone and `search_path`. These tests exercise only the parser it names. Before this round nothing was tagged R-1234 (`git grep` on `89443c0` and `origin/main`).

`check_coverage.py` counts a tag anywhere (`tags` is global, line 158). So `--step 41` will already find R-1234 tagged, and its gate no longer checks that step 41 tests the zone check or the comparison. "A tag means the test really exercises that requirement", and these exercise one clause of it.

**Would it make the library behave wrongly?** Not by itself. T-0297 still needs a step 41 tag. But it weakens step 41's gate for every rule of R-1234 that T-0297 doesn't name.

**Fix.** Tag those four tests R-0109 only. R-0109 now names the parser and says it's public for step 41, which is what they prove.

### S10-21 · blocks · R-0109 · `steps/10-config.md`

**What's wrong.** A value sent in `options` becomes the session's reset value. One set by `set_config` after login doesn't. On 18.6 and 17.11 (P3), as a role whose own path is `'shadow, public'`:

- `app, public` stayed `app, public` after `RESET search_path`, `RESET ALL` and `DISCARD ALL`.
- `città, public` became `"shadow, public"` after each of the three.

`TimeZone` stayed `UTC` in both. So for a non-ASCII value only, an app that resets session state in its own SQL on a pooled connection puts that connection, and every later borrower of it, back on the role's path. That is the shadowing R-0109 exists to prevent.

R-0109 says the value "is read whole, as the startup parameter would have read it". That is true of the reading, but nothing says the two ways differ here. morm can't avoid it: tokio-postgres 0.7.18 sends no startup parameter but its five, so `search_path` can't go as its own parameter, unsplit.

**Would it make the library behave wrongly, lose data or mislead a user?** Not through anything morm does. morm never resets a session, and R-0698 closes a held connection rather than reuse it. It affects only an app that runs `RESET` or `DISCARD ALL` itself, which with any `search_path` already leaks a `SET` to later borrowers.

**Fix.** One sentence in R-0109, and the same in the row's comment and the shipped line: a value set just after login is the session's value but not its reset value, so `RESET search_path`, `RESET ALL` or `DISCARD ALL` returns that connection to the role's `search_path`. Then say what to do instead: set the role's `search_path` to the same value, or use ASCII schema names. No design choice is needed.

### S10-22 · nit · R-0109, `crates/morm/src/connect.rs` (comment), PR body

R-0109 and the PR body say the value is set "before the connection runs anything else". With `target_session_attrs` `read-write` or `read-only`, tokio-postgres first runs `SHOW transaction_read_only` inside `connect` (`connect.rs`, line 166). That resolves no name, so nothing depends on the path. Say "before morm runs anything on it", or name the driver's check.

### S10-23 · nit · PR body

- **The "What's built" bullet** still says `-c search_path=...` goes in `options` straight to Postgres. Since this round that holds only for an ASCII value. This is like S10-17's second point.
- **The S10-15 bullet** says "One function decides which way a value goes". It's two, `search_path_at_login` and `search_path_after_login`, with complementary conditions, so they can't disagree. Say that.
