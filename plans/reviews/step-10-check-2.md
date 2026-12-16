# Step 10, focused check 2 (fix round 4): PR #9 at `24c49df`

A focused check of fix round 4 of PR #9 (step 10, branch `step-10-config`, head `24c49df`). Scope: only what `git diff 6126860 origin/step-10-config` touched:

- R-1234 and T-0297 (step 41), R-1237 (step 50);
- the parser's module doc (`search_path.rs`);
- step 14's Reads list, the new `####` subheadings in steps 10 and 41;
- `rules.md`, `budget.py`, `write_reads.py`, `decisions_by_step.py`, `manifest.json`.

Read: `reviews/step-10-check-1.md` (S10-24), INDEX's "S10-24 and step 14's budget" and "Step 10's fix round 4 landed" on `origin/main` (`1a04e43`), and the PR body's fix round 4 section. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 2.
  - **S10-27** would make the library behave wrongly, loudly, in a narrow case. In an `EUC_JP` database, a configured quoted name holding `¦` (U+00A6) reads back from the server as `￤` (U+FFE4). So every pool refuses to start, a direct connection included, and the advice in the error can't fix it. R-1234's "always passes" isn't true there. Under "Review cap" 5 it goes to the owner.
  - **S10-28** doesn't make the library behave wrongly. Step 14's `contracts.md` list names the sections it reads, so a section added to `contracts.md` later is left out of step 14's reading set, and no tool notices.
- **Nits:** 4 (S10-29 to S10-32).
- **S10-24 (a):** built as decided, read literally. The folding and duplicate-code cases are closed.
  - I tried every case from check 1, the `LATIN5` / `tr_TR` fold of `İ` to ASCII `i`, and T-0297's new cases. Each is on 18.6 and 17.11, and the truth is compared by schema OID.
  - No pair passes R-1234's check, as worded, while the two paths resolve to different schemas.
- **Step 14's narrowed reads:** nothing its text defers to dropped out. One reliance dropped, the `MORM_POOL_*` variable names (S10-29). The tools count what they say they count.
- **Choices 34 to 38:** sound.
- **CI and checks:**
  - CI is green on the head.
  - `check_coverage.py` (both forms), `check_step_refs.py` and `budget.py` pass on the branch.
  - They also pass on PR #9 merged with PR #8's current head `a65e154`. Step 14 is at 170,133 there.
- **Ready to merge?** Not until the owner rules on S10-27. S10-28 isn't the kind of finding that goes to the owner; under "Review cap" 4 it would go to the backlog. Still, a fix is cheapest before PRs #8 and #9 merge, as the coordinator chooses.

## Checks run

- **CI on `24c49df`:** green, push (`49755868892`) and pull request (`49755881446`), 36 checks, every one a success.
- **The PR tree at `24c49df`,** exported with `git archive`, so read-only:
  - `check_coverage.py --step 10 --code crates tests benches fuzz .github` and the plain form: 1296 requirements, 335 test obligations, 0 problems.
  - `check_step_refs.py`: 216 pairs, 110 read, 106 explained, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap. Step 14 is at 169,588: 15,774 for `contracts.md`'s 8 sections, 1,429 for step 10's R-0060 part and 1,952 for its R-1261 to R-1275 part, 3,864 for step 41's "The startup check". Step 41 is at 175,923.
  - `decisions_by_step.py`: 191 Decisions, 23 gaps. The output is identical, line for line, to the same run on `6126860`, as choice 38 says.
- **With PR #8:** `git merge-tree` of `origin/step-10-config` and `origin/step-04-model-core` (`a65e154`), with its `plans/` exported.
  - `plans/` merges cleanly apart from the generated `decisions_by_step.md`.
  - `check_coverage.py`: 1301 requirements, 337 test obligations, 0 problems.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 0 over the cap. Step 14 is at 170,133 (PR #8 has grown since the PR body's 169,897 at `8b28c80`), and step 41 is at 176,467.
- **With main's INDEX (`1a04e43`) in the PR tree:** `decisions_by_step.py` gives 212 Decisions and 52 gaps. None is from "S10-24 and step 14's budget". Three come from the coordinator's own entry "Step 10's fix round 4 landed": its span `` `write_reads.py` `` is in no reading set of steps 10, 14 or 41. That's a tool name in a record entry, not something PR #9 should hold, so it needs an explanation line in `decisions_by_step.py` when the coordinator merges. Not a finding against PR #9.
- **Manifest:** `git diff 6126860 origin/step-10-config -- plans/plan-approved/tools/manifest.json` changes exactly R-1234, R-1237 and T-0297's text and adds the four new headings to the frames. No new IDs.
- **Throwaway servers:** 18.6 (Manjaro package) and 17.11 (`/opt/pgsql-17`), with data under this worktree's `.claude/scratch/` and sockets under `~/.claude/scratch/s10c2`, all since stopped and deleted.
  - **P1, R-1234's check as worded, against the truth.**
    - **The check:** for each role path, I ran the statement R-1234 describes as role `r`, with no startup `search_path` (`ALTER ROLE r IN DATABASE d SET search_path FROM CURRENT` after `set_config`). It reads `current_setting('search_path')` and its trip `current_setting('search_path') = convert_from(convert_to(current_setting('search_path'), 'UTF8'), 'UTF8')`. It also reads `parse_ident(c)` for each non-ASCII character `c` of the session's list and the configured value. A script modelled on step 10's `parse` then folded ASCII letters, and each non-ASCII character of an unquoted name by that map, and compared the lists name by name.
    - **The truth:** the OIDs of `current_schemas(false)` for the session, and for the configured value as morm's `set_config` gives it.
    - **`LATIN9`, `et_EE.iso885915`:**
      - schemas `città`, `cittÀ` and `my-schemaà`;
      - role paths `"cittÀ"`, `CittÀ`, `"città"`, `CITTÀ`, `"my-schemaà"` and `"$user", public`;
      - configured values `"cittÀ"`, `CittÀ`, `città`, `My-SchemaÀ` and `public`.
    - **`LATIN5`, `tr_TR`:** there `parse_ident('İ')` is `{i}`. Schemas `istanbul` and `İstanbul`, with the paths `İstanbul`, `İSTANBUL` and `"İstanbul"` against `istanbul`, `"istanbul"`, `İSTANBUL` and `"İstanbul"`.
    - **`EUC_JP`:** schemas `\xA2\xE5app` and `\xAD\xF5app`, with role paths written with each, and `√app` from a UTF-8 client.
    - **`EUC_TW`:** schemas `\xA1\xF0s` and `\x8E\xA1\xA1\xF0s`, the same way.
    - **Results, the same on both versions:**
      - Every pair where the check passes resolves to the same schemas.
      - Every pair resolving to different schemas is refused: by the trip for `\xAD\xF5` and `\x8E\xA1\xA1\xF0`, and by the comparison for the folding cases.
      - Each of T-0297's new expectations matches: `'"cittÀ"'` against `CittÀ` fails and against `"cittÀ"` starts; `CittÀ` fails against `"cittÀ"` and starts against `"città"` and against `CittÀ`; `My-SchemaÀ` starts against `"my-schemaà"`; `√app` fails against `\xAD\xF5`, and starts against `\xA2\xE5` and against a path set from UTF-8. The same holds for `EUC_TW`.
      - The one pair refused while the schemas match is `"$user", public` against `public`, which R-1234 refuses on purpose.
  - **P2, choice 34:**
    - On 18.6, `parse_ident('a.b')` is `{a,b}`, and `parse_ident('my-schema')` and `parse_ident('$user')` fail with "string is not a valid identifier". The configured `My-SchemaÀ` resolves to `my-schemaà` (P1).
    - **Every high byte:** in `LATIN9` / `et_EE` and `LATIN5` / `tr_TR`, I created schema `x<parse_ident(c)>` for each high byte `c` and set `search_path` to `x<c>` unquoted. All 128 high bytes of each resolved to `x<parse_ident(c)>`, 0 different, on both versions. So folding one character at a time matches what `search_path` does.
  - **P3, choice 35:** `SELECT $1::text \bind 'Ņ'` in the `LATIN9` database fails with `character with byte sequence 0xc5 0x85 in encoding "UTF8" has no equivalent in encoding "LATIN9"` on the parameter, as R-1234 now says.
  - **P4, every code point against every server encoding:**
    - **Method:** in a `UTF8` database, for each of the 32 server encodings (`EUC_CN`, `EUC_JP`, `EUC_JIS_2004`, `EUC_KR`, `EUC_TW`, `ISO_8859_5` to `8`, `KOI8R`, `KOI8U`, `LATIN1` to `10`, `WIN866`, `WIN874`, `WIN1250` to `1258`) and every code point U+0001 to U+10FFFF that converts into it, I took `y`, stored it as `x`, and read it back as `y2`. Then I checked that `y2 = y` and that `x` survives the trip.
    - **Results:**
      - Every stored `x` survives the trip.
      - `y2 <> y` once: `EUC_JP`'s U+00A6 `¦`, stored as `\x8FA2C3`, reads back as U+FFE4 `￤` (S10-27).
      - 4,197 CJK characters convert into `EUC_TW` as CNS plane 14 (`\x8EAE....`), and 32 C1 controls into `EUC_JIS_2004` as single bytes `\x80` to `\x9F`, but neither converts back. In a real database `set_config` refuses each with "invalid byte sequence for encoding": `丄` in `EUC_TW`, and U+0085 in `EUC_JIS_2004`. So a configured value holding one fails the pool's start with Postgres's error, the case choice 35 covers.
  - **P5, `SQL_ASCII` with a role path that isn't UTF-8** (`e\xE9`, set from an `SQL_ASCII` client):
    - **17.11:** the trip expression fails the whole statement with `invalid byte sequence for encoding "UTF8": 0xe9`, and so does reading `current_setting('search_path')` as text. Guarded by `CASE WHEN current_setting('server_encoding') = 'SQL_ASCII' THEN NULL ELSE … END`, it returns `SQL_ASCII` and NULL.
    - **18.6:** a UTF-8 client's login itself fails with that error (S10-32).

## S10-24 (a), read literally

The owner's entry:

> step 41's startup check has the server read both lists in its one statement, folding unquoted names as the database does (`parse_ident`), and stops the pool loudly if the session's `search_path` doesn't survive a trip through UTF8 unchanged

- **R-1234's statement:**
  - It takes the configured value as a parameter and returns the server's fold of each non-ASCII character in both lists, through `parse_ident`. morm folds those characters in every unquoted name, and ASCII letters as before.
  - It refuses a session path that the trip changes, ahead of the comparison, as a wrong zone does. The error names both values and says to run the `ALTER ROLE` from a `UTF8` client.
  - No extra round trip.
- **Per character, not per name** (choice 34): this matches folding per name. Postgres folds each byte of an unquoted name on its own in a one-byte encoding, and only ASCII letters in a multibyte one; P2 shows it for every high byte of two locales.
- **The two ways in from check 1:**
  - **Folding, both directions:** closed (P1, `LATIN9`), and also where the fold leaves ASCII (`İ` to `i`, `LATIN5`).
  - **Duplicate codes:** closed (P1, `EUC_JP` and `EUC_TW`).
- **Why no pair can pass silently:**
  - A session name that survives the trip is the stored form of the UTF-8 text it reads as.
  - morm's configured value is always stored in that form, because P4 shows every converted value survives the trip.
  - So equal UTF-8 text, after the server's fold, means equal bytes in the database.
  - The S10-19 entry's "only a loud refusal" now holds in every encoding. S10-27 is the reverse: a refusal where the schemas match.
- **T-0297:** it gains every case the review listed, in both directions, plus `My-SchemaÀ`, the `EUC_JP` case through PgBouncer, and `Ņ`. Each expectation matches P1 and P3. Its wording of the error is looser than R-1234's (S10-30).
- **R-1237:** it drops question 2 (a)'s quoting advice, which the server's fold makes unneeded, and says to set the role's path from a `UTF8` client. That is true for `√` and `§` (P1). It doesn't help for `¦` (S10-27), and "a few characters" undersells `EUC_TW` (S10-31).
- **The module doc:** "a difference only ever refuses, loudly" is gone. What it says now is true:
  - only ASCII letters are folded, which is what Postgres does in a multibyte encoding;
  - a one-byte encoding also folds non-ASCII letters by locale;
  - the reading alone can merge names Postgres keeps apart, and step 41's check closes that.
- **The PR body's S10-19 bullet from round 3** still says "two names that differ can't read as one". That is S10-25, already in the backlog, and this round doesn't claim to fix it.

## Step 14's narrowed reads

**The tools:**

- **`budget.py`:**
  - `ITEM` now takes `../contracts.md` items as kind `contract`. A step that names any is charged only those sections, each from its heading to the next of any level.
  - A named section that doesn't exist, or whose name starts more than one heading, is an error, so a misspelt or ambiguous name can't pass.
  - `item_label` and the per-step table are right; `--step 14` shows "contracts.md, 8 sections".
- **`decisions_by_step.py`:** `reading_set` drops the whole `contracts.md` when a step names sections, and adds those sections through `item_text`.
  - A missing section reads as empty there (`or ""`), so this tool alone wouldn't notice one. `budget.py` does, and `rules.md` runs both.
- **`check_step_refs.py`:** ignores the new kind, which is right, because it checks only other steps' files.
- **`write_reads.py`:**
  - It writes the `contracts.md` items first, and changes the intro line and the reading line only for a step in `CONTRACTS`.
  - It turns `NEW_LINE_C` back into `NEW_LINE` before rewriting, so a second run is stable.
- **`rules.md`:** the step's and the reviewer's reading sets name "the sections of it the step reads". The common rule in `coordinator-briefs.md` already says the same.
- **One hole:** the list is of sections read, not of sections skipped (S10-28).

**What step 14 reads now, against what it read at `6126860`:** I built both reading sets with `budget.py`'s own functions. The definitions that left are:

- **`contracts.md`:** R-0001 to R-0005, the untitled heading. Choice 37 says "Crates" and "Conventions" state them, and they do: the crates, PostgreSQL 15 and later, the `morm-` prefix. "Between `morm-mgr` and `morm-admin`" and "`morm-admin` layout" left too. Step 14's text names none of `morm-mgr`, `morm-admin`, the manifest, registration, the dispatcher or R-0001 to R-0010.
- **Step 10:**
  - R-0063 to R-0100, R-1259, R-1260 and R-1290, the environment variable table;
  - R-1273, the shipped `morm.toml`;
  - R-0111, R-1277 and R-1282, credentials and TLS;
  - R-0113 to R-0115, named pools.

  Step 14 mentions step 10 on four lines:
  - lines 164 and 587, "merged as step 10 says", rely on R-0060 and R-0062, still read;
  - lines 581 and 591, "as step 10's config loading says", rely on R-1275, now in the second part.

  Its text restates the rule it uses from R-0113, that a profile takes `[pool]`'s value when it sets none, and R-0101 is still read. What's left is the variable names, which its text and T-0329's test use (S10-29).
- **Step 41:** R-0612, R-1108, R-1110, R-1111, R-1113 to R-1115 and R-1136, the narrowing rules, and R-1118, step 10's table row. Step 14 mentions step 41 on lines 162, 476, 507 and 554. Each is about the start read folded into the startup statement, or about retrying as the check does, and R-1116 states both. Step 14 names none of the narrowing rules.
- **The parts are whole:**
  - Step 10's `Either a URL…` part runs from the `#` line inside R-0060's code block to the new `####` heading, past R-0061 and R-0062. No `#` line in between, because every comment in that block trails a value.
  - No line in `contracts.md` starts with `#` except its real headings, on the branch and on PR #8.

## Choices 34 to 38

- **34:** sound. P2 shows `parse_ident` on a whole name fails for `my-schema` and `$user` and splits `a.b`, and that per character matches `search_path`'s fold for every high byte of two locales.
- **35:** sound. Postgres's conversion error is loud, and it's the same error a direct connection's `set_config` gives. P4 adds the `EUC_TW` plane 14 and `EUC_JIS_2004` C1 characters, which fail the same way.
- **36:** sound. With the trip unchecked, `\xAD\xF5app` would compare equal to `√app`, so the trip must come first.
- **37:** sound, as above.
- **38:** sound. The gap list is identical to `6126860`'s.

## Findings

### S10-27 · blocks · R-1234 and T-0297 (step 41), R-1237 (step 50)

**What's wrong.** R-1234 says:

> A session given the configured `search_path` as a startup parameter, …, or just after login, always passes

and its comparison parses the configured value as morm holds it. One character in one server encoding doesn't come back as it went in:

- In `EUC_JP`, U+00A6 `¦` is stored as `\x8FA2C3`, which converts back to U+FFE4 `￤` (P4).
- On 18.6 and 17.11, in an `EUC_JP` database holding schema `"a¦b"`, `set_config('search_path', '"a¦b"', false)` gives `current_setting('search_path')` = `"a￤b"`, `current_schemas` = `{a￤b}`, and the trip passes.
- So a pool with `search_path = '"a¦b"'` compares `a￤b` with `a¦b`, both quoted and so not folded, and stops with `Error::Config`. That happens on a direct connection too, where morm set the path itself.
- The error says to run `ALTER ROLE <role> SET search_path = <configured>`, or to set it from a `UTF8` client (R-1237). Neither can help, because the session will always read `￤`.
- Unquoted, the same name passes: the server's fold maps `¦` to `￤`.

P4 found no other such character in any of the 32 server encodings.

**Would it make the library behave wrongly, lose data or mislead a user?** It behaves wrongly, loudly, in a narrow case. Every pool refuses to start on a database and setting that work. The error's advice can't fix it, which misleads a little. No data is at risk. It needs an `EUC_JP` database and a double-quoted name holding `¦`.

**Recommended fix.** Compare the session's list with the configured value as the server reads it back, not as morm holds it.

- **The statement:** it already takes the configured value as a parameter, so it also returns it, `$1::text`, and morm parses that echo in place of its own text. No extra round trip.
- **Why it stays safe:** the echo of `"a¦b"` is `"a￤b"` (shown on both versions). Every stored value survives the trip (P4), so a session that passes the trip and equals the echo still holds the same bytes.
- **The text:** R-1234 says so. T-0297 adds the `EUC_JP` `"a¦b"` case: it starts directly and through PgBouncer with the role set from a `UTF8` client. R-1237 needs no change.
- **If the owner prefers not to:** R-1234 has to drop "always passes" for this case. R-1237 then needs a loud line saying to write `￤` for `¦` in a quoted name in `EUC_JP`.

### S10-28 · blocks · step 14's Reads list, `write_reads.py` (`CONTRACTS`), `budget.py`, `rules.md`

**What's wrong.** Step 14's `contracts.md` items name the eight sections it reads. A section added to `contracts.md` later is outside step 14's reading set, and nothing reports it:

- `budget.py` errors only on a named section that's missing;
- `decisions_by_step.py` catches it only if a Decision that binds step 14 has a span there;
- `check_step_refs.py` doesn't look at `contracts.md`.

`rules.md`'s "Changing the plan" expects `contracts.md` to change ("A change to a shared signature also updates `contracts.md`, and every in-progress step is told"). `contracts.md` already holds one per-step section, "Defined in step 03". Steps 11, 12, 13 and 56 come before step 14, and a "Defined in step NN" section from any of them would be skipped silently. The comment in `write_reads.py` describes the intent as "Step 14 reads every section but three", but what's stored is the eight sections read.

**Would it make the library behave wrongly, lose data or mislead a user?** Not by itself. It's a hole in the reading mechanism, through which step 14's session could miss a contract it must follow, with no check to say so. The brief asked whether the tools can let a step silently miss a section, and here they can.

**Recommended fix.** Make a new heading a decision, not a silent skip:

- `write_reads.py` keeps, beside `CONTRACTS`, the sections each such step skips (step 14's three, with the reasons it already gives).
- `budget.py` fails when `contracts.md` has a heading that a step in `CONTRACTS` neither reads nor skips.
- `budget.py` has no access to `write_reads.py`'s lists, so it needs the skip list itself: it can import it, or the step's Reads intro can name the skipped sections.
- `rules.md` says a step reading `contracts.md` in sections has each new heading added to its list or its skips.

### S10-29 · nit · step 14's Reads list (step 10's environment variable table)

Step 14 says each stale-session setting is set "by its `MORM_POOL_*` variable for the pool a process opens at startup" (line 572). Its tests set `MORM_POOL_SERVERS` and the stale-session variables (lines 610 and 612). The names are in step 10's table, R-0099, R-1259, R-1260 and R-1290, which step 14 no longer reads.

It's a nit because nothing built changes. Step 10 already loads every one of them. Its shipped `morm.toml` names each ("Variable: MORM_POOL_STALE_COOLDOWN."), and step 14 builds on that code without changing the loader. Choice 38 checked Decision spans only, not this. In the hardening pass, have step 14's text name the variables (about 40 tokens), or record in `write_reads.py` that step 14 takes them from the code.

### S10-30 · nit · T-0297 (step 41)

T-0297's `EUC_JP` case says the pool "fails naming the role's path and the two encodings". R-1234 says the error names the session's path and the configured one, and says the path "holds a character the database's encoding writes two ways". The statement it describes returns only whether the trip passed, not the byte sequences.

"The two encodings" can be read as asking for `A2E5` and `ADF5` in the message. Either reading builds a loud, correct refusal, so nobody is misled. In the hardening pass, word it as R-1234 does: "naming the role's path and the configured one, and saying the database writes a character in it two ways".

### S10-31 · nit · R-1237 (step 50)

"in `EUC_JP` and `EUC_TW`, where a few characters can be written two ways" is right for `EUC_JP` (22 characters, check 1's P1). In `EUC_TW`, every CNS plane 1 character can be written two ways (5,864, check 1's P1). The advice, to set the role's path from a `UTF8` client, is the same and right, so nobody is misled into a wrong fix. In the hardening pass, say "some characters" or name the two cases.

### S10-32 · nit · R-1234 (step 41), the `SQL_ASCII` refusal and the new trip

R-1234 says a `SQL_ASCII` database is refused from the same statement, "reported first". With a role `search_path` holding a byte that isn't UTF-8, that doesn't happen (P5):

- **On 17.11:** the statement fails with Postgres's `invalid byte sequence for encoding "UTF8"`. Reading `current_setting('search_path')` as text fails the same way, so this predates round 4, and the new trip expression adds a second way to fail.
- **On 18.6:** a UTF-8 client can't even log in.

It's a nit because the failure is loud either way, and fixing the path is what's needed; the `SQL_ASCII` refusal then comes on the next start. For step 41's builder, in the hardening pass: read the path and the trip under `CASE WHEN current_setting('server_encoding') = 'SQL_ASCII' THEN NULL ELSE … END`, which returns the encoding and NULL on 17.11. R-1234 could say that.
