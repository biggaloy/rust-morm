# Step 10, focused check 3 (fix round 5): PR #9 at `28e635a`

A focused check of fix round 5 of PR #9 (step 10, branch `step-10-config`, head `28e635a`). Scope: what `git diff 24c49df origin/step-10-config` touched, leaving out what the merge of main (`9a3beb0`) brought in:

- R-1234 and T-0297 (step 41);
- the parser's module doc (`search_path.rs`);
- step 14's Reads list, `rules.md`, `budget.py`, `write_reads.py`, `decisions_by_step.py`, `manifest.json`;
- the merge's conflict resolution in `crates/morm/Cargo.toml`, `tests/Cargo.toml`, `tests/tests/workspace.rs` and `Cargo.lock`.

Read: `reviews/step-10-check-2.md` (S10-27, S10-28), INDEX Decisions "S10-27 and S10-28" and "Step 10's fix round 5 landed" on `origin/main` (`c8caa36`), and the PR body's fix round 5 section. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 0.
- **Nits:** 1 (S10-33): `budget.py` doesn't see a `contracts.md` heading written indented or as a setext heading, so a section added that way after a skipped one is skipped silently. No file under `plan-approved/` uses either form.
- **S10-27 (a):** written in as decided, read literally. Probed on 18.6 and 17.11 with the same results: the `EUC_JP` `"a¦b"` case passes on both routes, its schema resolves, and the echo differs from the sent text in no other character of any server encoding.
- **S10-28:** built as decided. Of ten broken copies I tried, eight fail `budget.py` naming the problem. The two that pass are S10-33's. A renamed skipped heading also passes, which is right (below).
- **Touched lines:** true against the text around them. **Choices 39 to 41:** sound.
- **Merge of main (`9a3beb0`):** each of the four conflicted files keeps both sides.
- **CI and checks:**
  - CI is green on `28e635a`, push and pull request.
  - `check_coverage.py` (both forms), `check_step_refs.py` and `budget.py` pass on the PR tree, and with `origin/main`'s `INDEX.md` in it.
  - `decisions_by_step.py` passes with `origin/main`'s `INDEX.md` (0 gaps). On the PR's own INDEX it reports the 5 step 04 gaps the PR body names, which main's `c8caa36` has since reworded away.
- **Ready to merge?** Yes. Nothing blocks; S10-33 is for the backlog.

## Checks run

- **CI on `28e635a`:** green, push (`49763894894`) and pull request (`49763903615`), 18 jobs each, every one a success. The `--locked` builds and `model_meta` (`--features mgr`) ran in them, so the merged `Cargo.lock` agrees with both manifests.
- **The PR tree at `28e635a`,** exported with `git archive`, so read-only:
  - `check_coverage.py --step 10 --code crates tests benches fuzz .github` and the plain form: 1301 requirements, 337 test obligations, 0 problems.
  - `check_step_refs.py`: 217 pairs, 110 read, 107 explained, 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap. Step 10 at 62,110, step 14 at 170,543, step 41 at 176,773, as the PR body says.
  - `decisions_by_step.py`: 217 Decisions, 5 gaps, exit 1. All five are step 04's ("Step 04's S4-25" and "Step 04's fix round 6 landed": `SqlType::CAST`, `float4`, `Meters(f64)`), from main's INDEX as it was at the merge. The regenerated `decisions_by_step.md` is identical to the committed one.
  - `write_reads.py` run on a copy changes no file. With step 14's `SKIPS` entry removed it stops: "step 14 reads contracts.md in sections: give SKIPS the sections it skips".
- **With `origin/main`'s `INDEX.md` (`c8caa36`) in the PR tree:** the first four checks give the same results. `decisions_by_step.py` gives 218 Decisions, 716 bindings, 0 gaps, exit 0.
- **Merging into main:** `git merge-tree origin/main origin/step-10-config` conflicts only in the generated `decisions_by_step.md`. Running the script again resolves it, with the 0 gaps above.
- **Manifest:** R-1234's `block` and T-0297's `text` in `manifest.json` are each verbatim in step 41, and both hold the new text (`$1::text`, `a¦b`). `coverage.md` changed in this round only through the merge; its 90-character excerpts of R-1234 and T-0297 didn't change.
- **Throwaway servers:** 18.6 (Manjaro package) and 17.11 (`/opt/pgsql-17`), with data under this check's worktree `.claude/scratch/` and sockets under `~/.claude/scratch/s10c3`, every client `PGCLIENTENCODING=UTF8`. PgBouncer wasn't run: there's no binary on this machine. In transaction mode morm sends no `search_path`, so the session holds the role's path, and logging in as a role whose path is set, with nothing set at login, gives the same session. I stood that in for the PgBouncer route.
  - The worktree was lost in a restart after the probes ran, and the probe scripts with it. The results below are as they were printed at the time. Only the servers were gone; nothing else was left behind.
  - **P1, the `EUC_JP` `¦` case, R-1234's statement as now worded.** Database `ENCODING 'EUC_JP' LOCALE 'C'`, schema `"a¦b"` with a table `t`, created from the UTF8 client.
    - `CREATE SCHEMA "a￤b"` fails, `schema "a￤b" already exists`: the name is stored `618fa2c362`, and it reads `a￤b`. `parse_ident('¦')` and `parse_ident('￤')` are both `{￤}`, and both characters convert to `8fa2c3`.
    - **The statement:** it reads `current_setting('search_path')`, `$1::text`, the trip `current_setting('search_path') = convert_from(convert_to(current_setting('search_path'), 'UTF8'), 'UTF8')`, both values' bytes, `current_schemas(false)` with OIDs, and a row of `t` unqualified.
    - **Role path (the PgBouncer route), set from the UTF8 client with `ALTER ROLE r IN DATABASE ej SET search_path = "a¦b"`,** the form R-1234's advice gives, `SET search_path = <configured>`:
      - configured `"a¦b"`: session `"a￤b"`, echo `"a￤b"`, both `22618fa2c36222`, trip true, `{a￤b}`, the schema's OID, `t`'s row;
      - configured `a¦b`, unquoted: echo `a￤b` (`618fa2c362`). morm's reading folds no non-ASCII letter in a multibyte encoding, so `a￤b` equals the session's `"a￤b"`. The same schema.
    - **Role path set as a string, `'a¦b'`:** Postgres quotes it, and the session reports `"a￤b"`. Each configured form passes and resolves as above.
    - **Direct (morm's `set_config('search_path', $1, false)` just after login):**
      - configured `"a¦b"`: session and echo both `"a￤b"`, `22618fa2c36222`, trip true, the schema's OID;
      - configured `a¦b`: both `a￤b`, `618fa2c362`.
    - **Without the echo,** morm's own `"a¦b"` against the session's `"a￤b"` differs in every row above, which is S10-27. With it, every row is equal on both sides, and each resolves to the one schema.
    - **Setting the role's path as the string `'"a¦b"'`** makes it one schema named `"a¦b"`, quotes included, so `t` isn't found. That's Postgres's rule for a quoted string, which R-1234 already gives for `'app, public'`. It isn't the form R-1234's advice gives.
  - **P2, the echo through the wire, every server encoding.**
    - **Method:** in a `UTF8` database, a PL/pgSQL loop took every non-ASCII code point that converts into the encoding and back with `convert_to` and `convert_from`. That's U+0080 to U+FFFF for each of the 32 server encodings, to U+10FFFF for the five `EUC_` ones. Then, in a database of that encoding, `SELECT $1::text` bound to all of them at once, from the UTF8 client. Python compared what came back with what went in, character by character.
    - **Results, the same on 18.6 and 17.11:**
      - One character differs: `EUC_JP`'s U+00A6, which comes back as U+FFE4.
      - `EUC_JP` has 13,175 characters, `EUC_TW` 13,514, `EUC_JIS_2004` 11,271, `EUC_KR` 8,227 and `EUC_CN` 7,445. The one-byte encodings have 83 to 128 each.
      - Every result has the same length as the input. So R-1234's "What it returns differs from morm's text only in such a character" holds through the protocol too, as check 2's P4 showed with `convert`.
  - **P3, a character that goes in but doesn't come back out** (check 2's P4): `EUC_TW`'s `丄` (plane 14) and `EUC_JIS_2004`'s U+0085. Both `SELECT $1::text` and `set_config` bound to `"s丄"` fail on the parameter itself, with `invalid byte sequence for encoding "EUC_TW": 0x8e 0xae 0xa1 0xa6`, and likewise `"EUC_JIS_2004": 0x85 0x22`, on both versions. That matches R-1234's "fails that statement, and the pool's start with it, with Postgres's error".
  - **P4, broken copies of `plan-approved/`, `budget.py` on each:**

    | Change | Result |
    |---|---|
    | `## Defined in step 11` at the end | fails: neither reads nor skips `Defined in step 11` |
    | `### Key decisions of step 12`, starting as a read name | fails: `no 'contracts.md › Key decisions'`, and both headings neither read nor skipped |
    | a second `## Crates` | fails: `no 'contracts.md › Crates'`, neither read nor skipped |
    | `### Decisions of step 11` between "Approved key decisions" and the untitled heading | fails: the untitled skip "starts 0 headings", the new heading and `(untitled, after Decisions of step 11)` neither read nor skipped |
    | a code block in "Shared types" with `#[derive(Debug)]` at the start of a line | fails: neither reads nor skips `[derive(Debug)]` |
    | `(skiped:` for `(skipped:` in step 14's list | fails: names a section that isn't there, and `` `morm-admin` layout `` neither read nor skipped |
    | `Crates` both read and skipped | fails: names `Crates` twice |
    | `` ## `morm-admin` layout `` renamed `` ## `morm-admin` layout and step 11's shared widget `` | passes |
    | a setext heading `Defined in step 11` / `------------------` after `` ## `morm-admin` layout `` | passes (S10-33) |
    | `  ## Defined in step 11`, indented two spaces, at the same place | passes (S10-33) |

    - **The rename passing is right.** A name matches a heading by its start (choice 39), so the section is still the one skipped. No new section was added.
    - **The code-block case fails closed, but for the wrong reason.** Any line starting `#` counts as a heading, as `section()` already counted it in round 4. No line of `contracts.md` does so today.

## S10-27 (a), read literally

The owner's entry: "step 41's startup statement also returns the configured value as the server holds it (`$1::text`), and morm parses and compares that instead of its own text, so a character the server stores differently (`¦` in EUC_JP) can't refuse every pool; no extra round trip; a T-0297 case."

- **R-1234:** "The configured side is that value as the server holds it, not morm's own text: the same statement, given the configured value as a parameter, also returns it, `$1::text`, and morm parses and compares what it returns".
  - It's the same statement, so there's no extra round trip.
  - The `¦` example is exact: `8FA2C3`, U+FFE4, `"a￤b"` (P1).
- **"What it returns differs from morm's text only in such a character, so it's a valid list too":** true. P2 finds one such character in all 32 encodings, and U+FFE4 is neither a quote, a comma nor a space. So the parser reads the echo the way it reads morm's text.
- **The fold:** "the server's fold of each non-ASCII character in either list" still covers the echo. In a one-byte encoding the echo is morm's text (P2). In `EUC_JP` the parser folds no non-ASCII letter, and `parse_ident` maps `¦` and `￤` alike (P1).
- **"always passes, since both sides are then the server's form":** true on both of morm's routes.
  - An ASCII value goes in the `options` startup parameter (R-0109), and the session reads it back unchanged.
  - A non-ASCII one is set by `set_config` just after login (`connect.rs`, line 143), and P1 shows session and echo byte-identical.
- **"Its error names … the configured one as written" (choice 41):** the `ALTER ROLE r SET search_path = "a¦b"` the error advises, run from a `UTF8` client, gives a session that passes (P1).
- **T-0297:** it adds the case on both routes, directly and through PgBouncer with the role's path set from a `UTF8` client, and says its sessions report `"a￤b"`. Each matches P1.
  - A test that sets the role's path as the string `'"a¦b"'` gets a different schema and fails loudly (P1), so the test's own setup can't hide a bug.
- **The module doc:** "compares the session's list with the configured one, as the server returns it, through the same reading" is true.

## S10-28, read literally

The owner's entry: "a step that names `contracts.md` sections also lists the ones it skips, and `budget.py` fails on any `contracts.md` heading neither read nor skipped by such a step."

- **`write_reads.py`:**
  - `SKIPS` gives step 14's three, each with why.
  - `block()` writes them as items marked `(skipped: …)`, after the read ones.
  - `main()` stops on a step in `CONTRACTS` with no `SKIPS` entry (shown above).
  - A second run changes nothing.
- **`budget.py`:**
  - `headings()` names every line starting `#`, an empty one as `(untitled, after <the heading before it>)`.
  - Every name must be claimed by exactly one read or skip item. A skip matching no heading or several, or a heading claimed twice, is an error too.
  - A read item matching several headings is caught twice over: `section()` fails it, and the headings stay unclaimed.
  - The check runs only for a step that names `contracts.md` sections; every other step reads the whole file.
  - A skipped section adds no tokens.
- **`decisions_by_step.py`:** a step with read or skip items doesn't get the whole `contracts.md`, and a skip adds no text.
- **`rules.md`:**
  - The first paragraph now says the skipped sections are "listed and marked skipped".
  - "Changing the plan" says a heading added to `contracts.md` goes into each such step's list, as read or skipped, through `write_reads.py`, and that `budget.py` fails until it does. All true, apart from S10-33's two heading forms.
- **Step 14's Reads intro:** "It reads none of a section of `../contracts.md` marked skipped; every heading of that file is listed, read or skipped, which `tools/budget.py` checks". True: 11 headings in `contracts.md`, 8 read and 3 skipped.
- **The skip reasons** are true against `contracts.md`:
  - "Between `morm-mgr` and `morm-admin`" is registration and the manifest, step 28's.
  - "`morm-admin` layout" is step 31's dispatcher.
  - The untitled heading holds R-0001 to R-0005. "Crates" and "Conventions" state the crates, PostgreSQL 15 and later and the `morm-` prefix. R-0002, the repo, isn't in either, but `rules.md`, which every step reads, gives the remote `biggaloy/rust-morm`. So nothing step 14 needs is lost.

## Choices 39 to 41

- **39:** sound. A skip item keeps the read item's form with a suffix, so a name still matches by its start. P4 shows a misspelt marker fails rather than passing as a read item. The untitled heading's generated name tracks the heading before it, so inserting a heading there fails (P4).
- **40:** sound. The plan tools have no tests. I repeated the idea on ten copies of my own (P4).
- **41:** sound (P1).

## The merge of main (`9a3beb0`)

I compared each file's diff from `24c49df` to the merge with main's own change (merge base `0eac3ee` to `cb80415`), and its diff from `cb80415` to the merge with step 10's own change (`0eac3ee` to `24c49df`).

- **`crates/morm/Cargo.toml`:** both sides are kept.
  - From main: `serde` always on with `std`, `outbox = []`, the `serde_json` dev-dependency and the `unexpected_cfgs` lint for `morm_mgr`.
  - From step 10: `tokio-postgres`'s `runtime` feature, `rustls`, `tokio-rustls`, the `tls` feature and the `tokio` dev-dependency.
  - Step 10's separate `[dev-dependencies]` table was folded into main's, so it appears once.
- **`tests/Cargo.toml`:** step 10's `tls` feature, `morm-core`, `rcgen` and `tokio` features sit beside main's `mgr` feature, `serde`, the `model_meta` test and the lint.
- **`tests/tests/workspace.rs`:** one comment joins step 04's "serde always" and step 10's "tokio … rustls and tokio-rustls". The allowed list holds `serde` beside step 10's `tokio`, `rustls` and `tokio-rustls`.
- **`Cargo.lock`:** main's two additions, `serde_json` under `morm` and `serde` under `morm-tests`, are in the merge beside step 10's packages. CI's `--locked` runs pass.

## Findings

### S10-33 · nit · `budget.py` (`headings()`), S10-28's check

**What's wrong.** `budget.py` takes a heading to be a line starting `#`. CommonMark also makes a heading of a `#` line indented one to three spaces, and of a line underlined with `---` or `===` (a setext heading). In `contracts.md`, a section added in either form after a skipped one counts as part of the skipped section. It is skipped silently, and `budget.py` passes (P4, the last two rows). After a read section it would be read, so only the skipped case loses anything.

**Would it make the library behave wrongly, lose data or mislead a user?** No. Nothing built changes. No file under `plan-approved/` has an indented or setext heading; every heading there is a `#` line at the start of the line, which the check catches (P4). It's an edge of S10-28's hole that a writer would only reach by using a heading form the plan never uses.

**Recommended fix,** in the hardening pass: `budget.py` refuses, in `contracts.md`, a line matching `^ {1,3}#` or a `---` / `===` underline under a text line, outside a code fence. Neither occurs today, so this gives no false alarm. While there, `headings()` could skip lines inside fenced code blocks, so a `#[derive]` line isn't taken as a heading (P4); that one already fails closed.
