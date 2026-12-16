# Step 10, focused check 1 (fix round 3): PR #9 at `6126860`

A focused check of fix round 3 of PR #9 (step 10, branch `step-10-config`, head `6126860`). Scope: only what `git diff 208853e origin/step-10-config` touched: R-0109 (step 10), R-1234 and T-0297 (step 41), R-1119 and R-1237 (step 50), step 10's deliverables and step 41's "Context from other steps", the parser, the settings row, the shipped `morm.toml`, `connect.rs`'s comment, the new tests, `repo_policy.rs`, `nightly.yml` and `release.yml`. Read: `reviews/step-10-review-3.md`, INDEX's "Steps 04 and 10, review 3 choices (2026-12-10)" on `origin/main`, and the PR body's fix round 3 section. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 1 (S10-24). It would make the library behave wrongly, silently, in a narrow case behind PgBouncer, so under "Review cap" it goes to the owner.
  - S10-19's fix is built as recommended: the cut is gone, and two names that share their first 63 bytes of UTF-8 now read as two.
  - But the property the fix and the owner's entry state doesn't hold: in a database not in `UTF8`, two names Postgres keeps apart can still read as one. There are two other ways in:
    - **Folding.** In a one-byte encoding, under a locale that folds `À` to `à`, the parser folds only ASCII letters.
    - **Duplicate codes.** In `EUC_JP` and `EUC_TW`, two byte sequences can stand for one Unicode character, and both read the same in UTF-8.
  - Both were shown on 18.6 and 17.11, with a session sitting on the other schema while its path reads equal to the configured one.
- **Nits:** 2 (S10-25, S10-26).
- **S10-18, S10-20, S10-21:** fixed as recommended, read literally.
- **Owner's choices:** question 2 (a), question 3 (a) and S4-18 (a) are built as decided.
- **Choice 31's shorter text:** it loses nothing a later step must follow.
- **Choices 30 to 33:** sound.
- **CI and checks:** CI is green on the head, and `check_coverage.py` (both forms), `budget.py` and `check_step_refs.py` pass.
- **Ready to merge?** Not until the owner rules on S10-24: fix it now with a focused check, or queue it with a loud README notice. Nothing else holds it up.

## Checks run

- **CI on `6126860`:** green on both runs, push (`48601416484`, 18 jobs) and pull request (`48601422878`, 18 jobs). Every integration job, Postgres 15 to 18 over TCP and a socket, ran `tests/tests/config.rs`: 19 passed without `tls` and 21 with it. `a_reset_returns_a_non_ascii_search_path_to_the_roles_and_the_shipped_file_says_so` and `two_long_names_sharing_their_first_63_bytes_stay_two_outside_utf8` passed in each run (log of `48601422878`).
- **The PR tree at `6126860`,** exported with `git archive`, so read-only:
  - `check_coverage.py --step 10 --code crates tests benches fuzz .github` and the plain form: 1296 requirements, 335 test obligations, 0 problems.
  - `budget.py`: 60 steps, 0 over the cap. Step 14 is at 179,998 of 180,000, and the same with main's INDEX (`6d6ea1a`) in place of the branch's.
  - `check_step_refs.py`: 216 pairs, 0 gaps.
- **Tags:** nothing in `crates`, `tests` or `.github` carries a `covers:` tag for R-1234. The two `R-1234` mentions left are in `search_path.rs`'s module doc, which the checker doesn't count (it reads only `covers:` lines).
- **Manifest:** `git diff 208853e origin/step-10-config -- plans/plan-approved/tools/manifest.json` changes exactly R-0109, R-1119, R-1234, R-1237 and T-0297, the IDs the PR body lists. No new IDs.
- **Throwaway servers:** 18.6 (Manjaro package) and 17.11 (`/opt/pgsql-17`), with data under this worktree's `.claude/scratch/` and sockets under `~/.claude/scratch/s10c1`, all since stopped and deleted.
  - **P1, conversion to UTF-8 by server encoding.** I took every byte sequence of each server encoding a UTF-8 client can reach, with `convert_from(bytea, enc)` in a `UTF8` database:
    - every high single byte;
    - for the EUC encodings, every two-byte pair `A1`–`FE`, `8E` kana, `EUC_JP`'s three-byte `8F` row, and `EUC_TW`'s four-byte `8EA1`–`8EB0` planes.
    - **Result:** sequences that map to the same UTF-8 text: `EUC_JP` 23 (22 characters, such as `√`, `∩`, `Ⅰ` to `Ⅹ`, `№` and `㈱`, NEC row 13 against JIS X 0208 or 0212), and `EUC_TW` 5,864 (plane 1 written as `8EA1xxxx` and as two bytes). Every `LATINn`, `WINnnnn`, `ISO_8859_n`, `KOI8R`/`U`, `WIN866`, `WIN874`, `EUC_CN`, `EUC_KR` and `EUC_JIS_2004` had none. A UTF-8 client can't open a `MULE_INTERNAL` database at all ("conversion between UTF8 and MULE_INTERNAL is not supported").
  - **P2, `EUC_JP`** (`eucjp.sh`):
    - **Setup:** two schemas, `\xA2\xE5app` and `\xAD\xF5app`, created with `client_encoding = EUC_JP`. Each reads as `√app` to a UTF-8 client.
    - **As morm sets it:** a UTF-8 client sending `√app` through `set_config` gets `a2e5…`, the first schema.
    - **The role's own path:** a role with `ALTER ROLE ... IN DATABASE ... SET search_path = "\xAD\xF5app"` reads `current_setting('search_path')` as `"√app"`, equal to `√app` name by name, and its unqualified `t` is the second schema's.
    - Same on 18.6 and 17.11.
  - **P3, `EUC_TW`:**
    - **Setup:** `\xA1\xF0s` and `\x8E\xA1\xA1\xF0s` are two schemas, and both read as `§s`.
    - **As morm sets it:** UTF-8 `§s` converts to `a1f073`.
  - **P4, folding** (`fold.sh`), in a `LATIN9` database with locale `et_EE.iso885915`, holding schemas `città` and `cittÀ`, each with a table `t`:
    - **The configured `"cittÀ"`,** set as morm sets it, resolves to `cittÀ`.
    - **A role path written unquoted:** a role given `search_path` `CittÀ` by `ALTER ROLE ... SET search_path FROM CURRENT` reads `current_setting` as `CittÀ`, and its `t` is `città`'s. The parser reads `CittÀ` as `cittÀ`, the same name as the configured `"cittÀ"`.
    - **The reverse:** a role set with `ALTER ROLE ... SET search_path = "cittÀ"` reads `"cittÀ"` and resolves to `cittÀ`. A configured unquoted `CittÀ` reads as `cittÀ` to the parser, but Postgres resolves it to `città`.
    - Same on 18.6 and 17.11.
    - **A fold the server already offers:** `parse_ident('CittÀ')` there returns `{città}`, and `parse_ident('"cittÀ"')` returns `{cittÀ}`.
  - **P5, `SQL_ASCII`** (R-1119's and the PR body's claims), on 18.6: `server_encoding` is `SQL_ASCII`, `length('é')` is 2, and `'é  '::varchar(3)` is `'é '`.

## Review 3's findings

- **S10-18: fixed as recommended.** "ASCII control character (U+0000 to U+001F, or U+007F)" now appears in:
  - R-0109;
  - `Kind::SearchPath`'s doc, which also says a C1 control is allowed and why;
  - the row's allowed text and the shipped line;
  - the loader's message, and `connect.rs`'s comment.

  The code is unchanged (`char::is_ascii_control`). The new unit lines show `x\u0085y` accepted from the file and from `MORM_DB_SEARCH_PATH`.
- **S10-19: fixed as recommended, read literally.**
  - `cut` and `NAME_MAX` are gone. `parse` pushes each name whole, and the module doc says why.
  - The unit test shows `"à"×40 + x` and `+ y` share 63 bytes and parse apart. It would fail on `208853e`.
  - The integration test, on `LATIN1` and `EUC_JP` with locale `C`, shows Postgres keeps both names, morm sets the first whole, and the parser tells the two apart.
  - T-0297 gains the same case through PgBouncer.
  - Choice 27 in the PR body wasn't corrected (S10-25).
  - The stronger claim made alongside it doesn't hold (S10-24).
- **S10-20: fixed as recommended.** The four parser tests are tagged `covers: R-0109` only. The new tests are tagged R-0109 too.
- **S10-21: fixed as recommended.**
  - R-0109 says a value set after login isn't the reset value, and that `RESET search_path`, `RESET ALL` or `DISCARD ALL` gives the session the role's.
  - The row's comment and the shipped line say the same, with what to do: set the role's to the same value, or use ASCII names.
  - Step 41's "Context from other steps" says the startup check can't see it.
  - The new integration test shows all three resets on `città, public` (back to `"shadow, public"`) and on `app, public` (kept), with the zone staying `UTC`. It also checks the shipped file's phrases.

## The owner's choices

- **Question 2 (a):**
  - R-1234 says that in a one-byte encoding Postgres also folds non-ASCII capitals, which the parser can't, so users quote such names as stored.
  - R-1237's PgBouncer notice says to quote a name with non-ASCII capitals, in its stored case, in a one-byte encoding.
  - The module doc says the same.
  - Built as decided. S10-24 shows the advice closes only part of the folding case.
- **Question 3 (a):**
  - `nightly.yml`'s `property` job and `release.yml`'s `test` job now have the setup `ci.yml`'s integration job has: the socket volume and health options on `postgres`, `postgres-second` on the same image, `MORM_TEST_TCP`, `MORM_TEST_SOCKET`, `MORM_TEST_SECOND_SOCKET` and `MORM_TEST_SPACE_LOCALE`, and the locale step with `SERVER`. I compared them line by line with `ci.yml` lines 93–140.
  - `repo_policy.rs` checks all three jobs against one list (`STEP_10_SETUP`) and the locale command (`SPACE_LOCALE`).
  - Step 10's deliverables name all three jobs.
  - Built as decided. Neither workflow ran in CI: one runs on a schedule, the other on a tag.
- **S4-18 (a):**
  - R-1234 refuses a `SQL_ASCII` database from the same statement (`server_encoding`), as a wrong zone does, reported first.
  - T-0297 tests it directly and through PgBouncer, ahead of a wrong zone, with `check_schema = "off"` and `db.check_schema()`, and tests that `LATIN1` and `EUC_JP` pass.
  - R-1119's "What it does" and "What you give up" say so, and P5 confirms their claims.
  - Built as decided.

## Choice 31's shorter text

I compared the old and new R-0109 and R-1234 sentence by sentence.

- **R-0109:**
  - "its C library's `isspace()`" becomes "`isspace()`", which still names the function the review 2 Decision cites.
  - "and no escaping can stop it" becomes "past any escaping".
  - "as the startup parameter would have read it" goes, as S10-21 asked.
  - Nothing else is lost.
- **R-1234, the `search_path` refusal:** the removed list (the four entry points return `Error::Config` before any of the app's queries; every call retries while it fails; `check_schema = "off"` skips it at the pool's start; `db.check_schema()` checks it whatever R-1117 says) is each a rule the zone's text above states. "As a wrong zone does, in each respect above" carries them over. The parts that differ from the zone are still said explicitly: what's named, the `ALTER ROLE` fix, and the order (after a wrong zone, ahead of any schema finding).
- **The opening:** "as a startup parameter or, for a value holding a non-ASCII character, just after login" becomes "at login or just after it". The split belongs to R-0109, which states it.
- **The dropped clause** "so the session has the role's, the database's or the server's" is covered by the later example of the server's default, `"$user", public`.

Nothing a later step must follow is lost.

## Choices 30 to 33

- **30:** `SQL_ASCII` is reported first, follows the zone's rules, `check_schema = "off"` skips it and `db.check_schema()` checks it. Sound. It belongs to the database, and nothing a role or pooler sets changes it.
- **31:** sound, as above. Step 14 sits 2 tokens under its cap, so any fix to S10-24 in R-1234 or R-0109 has to make room.
- **32:** sound. Locale `C` is enough to show the encoding's cut, so no new locale is needed.
- **33:** sound. The `tls` run of `--test config` stays in `ci.yml`.

## Findings

### S10-24 · blocks · R-1234 (step 41), R-1237 (step 50), `crates/morm-core/src/config/search_path.rs` (module doc), INDEX's S10-19 entry

**What's wrong.** S10-19's fix and the owner's entry both claim that, with names read whole, "a mismatch can only cause a loud refusal". The module doc says "read whole, a difference only ever refuses, loudly". The PR body says "two names that differ can't read as one". In a database not in `UTF8` that isn't so. Two schemas Postgres keeps apart can still read as one name to step 41's comparison, which reads both lists as UTF-8 text through `parse`. There are two ways in.

1. **Folding, in a one-byte encoding** whose locale folds non-ASCII letters (P4, `LATIN9`, `et_EE.iso885915`, with schemas `città` and `cittÀ`):
   - **Configured unquoted:** a configured unquoted `CittÀ` reads as `cittÀ`. Postgres resolves it to `città`, as morm's own `set_config` shows on a direct connection. A role set with `ALTER ROLE ... SET search_path = "cittÀ"` reads `"cittÀ"`, also `cittÀ`. Equal, so behind PgBouncer the pool starts on `cittÀ`, while the configured value means `città`.
   - **Role path unquoted:** a configured `"cittÀ"`, as R-1234 now advises, against a role path `CittÀ` written unquoted (from `ALTER ROLE ... SET search_path FROM CURRENT`, or a server-wide default in `postgresql.conf`). The parser reads the session as `cittÀ`, equal, and the session resolves `città`.

   Question 2's text said this mismatch "is loud, never silent". Each direction above is silent. Question 2 (a)'s advice to quote closes only the first direction, and only when followed.
2. **Duplicate codes, in `EUC_JP` and `EUC_TW`** (P1 to P3).
   - **The duplicates:**
     - In `EUC_JP`, 22 characters (`√`, `∩`, `∪`, `≡`, `Ⅰ` to `Ⅹ`, `№`, `㈱` and others) each have two encodings, NEC row 13 (`AD..`) and JIS X 0208 or 0212.
     - In `EUC_TW`, every plane 1 character can be written as two bytes or as four (`8EA1....`).
   - Postgres compares names by bytes, so `\xA2\xE5app` and `\xAD\xF5app` are two schemas. Both convert to `√app` for a UTF-8 client.
   - **What morm's own value resolves to:** morm's `√app` converts to `\xA2\xE5app`.
   - **What the role's path does:** a role whose path was set from an `EUC_JP` or `SJIS` client with the other form reads as `"√app"` and resolves to the other schema.
   - **The result:** the comparison passes.

**Would it make the library behave wrongly, lose data or mislead a user?** Yes: behave wrongly, silently, in a narrow case. Behind PgBouncer in transaction mode, step 41 would pass a pool whose unqualified names resolve in a schema other than the configured one. That is the shadowing R-0109 and R-1234 exist to catch. It needs a database not in `UTF8`, two schemas whose names differ only as above, and a role path that names the other one. A direct connection is never affected, because morm sets the path itself. Nothing in step 10 compares lists, so step 41 would inherit it. The documentation is wrong today as well: the module doc, and the INDEX entry's premise.

**Options for the owner.** This needs a design choice, and question 2 (a) was chosen on the premise above.

- **(a) Recommended: step 41's one statement reads both lists in the server's terms.** No extra round trip.
  - **Folding:** each unquoted name of both lists is folded by the server, with `parse_ident(<name as written>)`, which folds as the database does (P4: `parse_ident('CittÀ')` is `{città}` in `LATIN9`). The configured list's names go as parameters.
  - **Duplicate codes:** the statement also checks that the session's `search_path` survives a trip through UTF-8 unchanged: `current_setting('search_path') = convert_from(convert_to(current_setting('search_path'), 'UTF8'), 'UTF8')`. That is false for P2's role and true for `"$user", public`. When it fails, the pool stops loudly, naming the session's path and saying it holds a character with two encodings in the database.
  - **What remains:** the parser still does the splitting and quoting, and the comparison stays name by name. R-1234, T-0297 and the module doc change. R-1237's quoting advice can stay or go.
- **(b) Keep the comparison and say plainly where it can pass silently.**
  - R-1234 and R-1237's notice name both cases: an unquoted name with non-ASCII capitals in either list in a one-byte encoding, and `EUC_JP` or `EUC_TW` names using a character with two encodings.
  - The loader refuses an unquoted non-ASCII capital in the configured `search_path`, question 2's old (c), which closes the first direction.
  - The second direction and the duplicate codes stay open, with a loud notice.
- **(c) Refuse what can't be compared.** Step 41 refuses a session `search_path` holding an unquoted non-ASCII letter or failing the UTF-8 round trip, and the loader refuses the same in the configured value. This is simpler than (a), but it refuses some setups that work.

Whichever is chosen, correct the module doc's "a difference only ever refuses, loudly" and the PR body's S10-19 bullet. Step 14 reads R-1234 and is 2 tokens under its cap, so the fix must make room there.

### S10-25 · nit · PR body (choice 27, the S10-19 bullet)

- **Choice 27** still says the parser "cuts a name to 63 bytes … as Postgres does". Under "Review process" 2, a wrong record is corrected in place, saying which round corrected it.
- **The S10-19 bullet** says "two names that differ can't read as one, and step 41's comparison can only refuse on a difference, loudly", which S10-24 shows is too strong.

### S10-26 · nit · `crates/morm-core/src/config/settings.rs` (the `search_path` refusal message)

- **The message** reads "it holds an ASCII control character, U+XXXX, which would end the value early and let the rest change other settings".
- **Why that's too strong:** that holds for the whitespace controls (tab, newline, CR, VT, FF) and for NUL. It doesn't hold for U+0001 to U+0008, U+000E to U+001F or U+007F, which Postgres's `isspace()` doesn't count as spaces.
- **Why it's a nit:** the wording predates this round, which only added "ASCII". The refusal is right, and what the user must do is the same, so nobody is misled into a wrong fix. Reword it in the hardening pass, for example as "…, which Postgres could read as the end of the value…".
