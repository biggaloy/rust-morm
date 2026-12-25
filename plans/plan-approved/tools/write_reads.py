#!/usr/bin/env python3
"""Writes each step file's "## Reads" list, from READS below.

  write_reads.py

A step reads `rules.md`, `contracts.md`, its step file and the sections and
other steps' files (or parts) named here, and nothing else; a step CONTRACTS
names reads only those sections of `contracts.md`, and SKIPS lists the ones it
skips. Why each step gets what it gets is beside it. The
INDEX Decisions a step doesn't list are already written into its text: see
`decisions_by_step.md`, which `decisions_by_step.py` makes.
Run it again after changing READS; it replaces the lists it wrote.
"""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

P = {   # short names for proofs.md's headings
    "S02": "Step 02: proofs 1 to 12",
    "P1": "1. `#[view]`: pass",
    "P2": "2. `#[morm::base]`: pass",
    "P3": "3. `Bits<N>`: pass, with two refinements",
    "P4": "4. `async |tx|` closures and `.retry(n)`: pass in the owner's shape (DA, DF2)",
    "P5": "5. Hooks: pass, with `#[model(hooks)]` (DB) and two rules (DF3)",
    "P6": "6. Borrowed `ProductRef<'r>`: pass",
    "P7": "7. `NestedConnection`: pass, with two refinements",
    "P8": "8. Upsert conflict targets: pass, with a refinement",
    "P9": "9. `morm::Param` with `query_typed`: pass with a carrier and a cast for every parameter (DH2)",
    "P10": "10. Registration: pass, with two refinements",
    "P11": "11. The loop detector: detection and cost pass, exclusions in step 45 (DD)",
    "P12": "12. `deadpool` with our own manager: pass",
    "D02": "Owner decisions on step 02",
    "S55": "Step 55: proofs 13 to 18",
    "P13": "13. Enum and composite binding with no OID: pass, with an owner-approved change (EA)",
    "P14": "14. Stale statements after a type swap: recorded, with an owner-approved change (SA, SC)",
    "P15": "15. Compiled plpgsql after a swap: recorded, with an owner-approved change (SA, SB)",
    "P16": "16. Stale state behind PgBouncer in transaction mode",
    "P17": "17. Stale state on a hot standby: recorded, with an owner-approved change (SG)",
    "P18": "18. `plpgsql_check`: pass, with an owner-approved change (SH)",
    "D55": "Owner decisions on step 55",
    "SW": "The model's switch counts the stale-session simulation cites",
    "XID": "The xid wraparound probe step 14's stale-session test cites",
    "TLS": "TLS over a Unix socket: evidence",
    "SM": "The stale-session state machine: evidence",
    "EF9": "Re-run in CI for the second review (EF9)",
}
I = {   # INDEX.md sections and Decisions entries
    "Steps": ("section", "Steps"),
    "Order": ("section", "Order"),
    "RepoSettings": ("decision", "Repo settings"),
    "ReleaseTags": ("decision", "Release tags are limited"),
    "GithubRelease": ("decision", "`github-release` stays"),
}

# step number -> names from P and I. Each proof goes to the steps that build what it
# proved; a step's own text says "proof N" or "proofs.md" where it leans on one.
READS = {
    "01": [],                                   # done
    "02": ["S02", "P1", "P2", "P3", "P4", "P5", "P6", "P7", "P8", "P9", "P10", "P11", "P12", "D02"],  # done
    "03": ["S02", "P3", "P4", "P5", "P8", "P9", "D02", "S55", "P13", "D55", "Steps", "Order"],  # API shapes it freezes; "proofs 13 to 18 confirmed"; INDEX's groups
    "04": ["P8"],                               # the per-column marker type in `Column<M, T, C>`
    "05": ["P6"],                               # borrowed decoding
    "06": ["P2", "P8"],                         # bases; unique keys from a base
    "07": ["P1"],                               # views
    "08": ["P3"],                               # masks
    "09": [],
    "10": ["P9", "D02", "TLS"],                 # UTC sessions (DH1, DI2, DJ2, DK1, DK5); R-1281 cites the TLS evidence
    "11": ["P12"],                              # deadpool manager
    "12": ["D02", "P16", "P17"],                # the pooler job (DK2, DL, DM); proofs 16 and 17's jobs
    "13": ["S02", "P9", "D02", "P13"],          # R-1207 to R-1214 cite proof 9; enum carriers
    "14": ["P9", "S55", "P13", "P14", "P15", "P16", "P17", "D55", "XID", "SM"],  # carriers and casts; S55, P13 and P15 restored (cut only to fit the old 200k window); the stale-session machine (D55, SM); its tests cite proofs 14, 16 and 17 and the xid probe
    "15": ["P6", "P9"],
    "16": ["P6", "P9", "P13"],                  # fetch_ref; carriers; enum reads in raw SQL
    "17": ["P9"],
    "18": ["P9", "D02"],                        # DH4's parameter matrix
    "19": ["P8"],
    "20": ["P4", "D02", "P14", "P17", "D55", "SW", "SM"],  # retry shape (DA, DF2, DH5); SG; the stale rows inside a transaction; T-0319 cites SW
    "21": ["P7"],                               # T-0... cites proof 7's numbers
    "22": ["P4"],                               # per-transaction settings
    "23": ["P6"],
    "24": ["P5"],
    "25": ["P5"],
    "26": ["P3"],
    "27": [],
    "28": ["P10"],
    "29": [], "30": [], "31": [], "32": [],
    "33": ["P14", "EF9"],                       # the reset each tx step ends with (SA, R-1248)
    "34": [], "35": [], "36": [], "37": [],
    "38": ["P15"],                              # the refresh and the no-op ALTER
    "39": [], "40": [],
    "41": ["P9", "D02"],                        # R-1234 cites proof 9; DI1, DI3, DI4
    "42": ["TLS"],                              # init's sslmode and sockets
    "43": [], "44": [],
    "45": ["P9", "P11", "D02"],                 # check-sql (DH2, DH4), the loop detector (DD), `Sql` (DJ3)
    "46": [], "47": [], "48": [], "49": [],
    "50": ["RepoSettings", "ReleaseTags", "GithubRelease"],  # publishing runs under these; not in step text
    "51": [],
    "52": ["P14"],                              # the relabel and the reset an online swap relies on
    "53": [], "54": [],
    "55": ["S55", "P13", "P14", "P15", "P16", "P17", "P18", "D55", "SM", "EF9"],  # done
    "56": ["P9", "P13"],
    "57": [], "58": [],
    "59": ["S55", "P15", "P16", "P17", "P18", "D55", "EF9"],  # S55 restored (cut only to fit the old window); the refresh and the no-op ALTER; plpgsql_check's rules; its tests: "the way proof 16 / 17 recorded"
    "60": [],
}

# step number -> the sections of contracts.md it reads, for a step that reads only some of them, each from its
# heading to the next heading of any level (INDEX Decisions, "S10-24 and step 14's budget (2026-12-10)"). Every
# other step reads the whole file.
CONTRACTS = {
    "14": ["Contracts", "Crates", "Conventions", "Shared types", "Defined in step 03", "Approved key decisions",
           "Goals (in priority order)", "Key decisions"],
    # Step 41, to make room for step 08's section (INDEX Decisions, "Step 08's review 1 choices (2026-12-24)").
    "41": ["Contracts", "Crates", "Conventions", "Shared types", "Defined in step 03",
           "Between `morm-mgr` and `morm-admin`", "Approved key decisions", "Goals (in priority order)",
           "Key decisions"],
}

# step number -> the sections of contracts.md it skips, each with why, for every step in CONTRACTS. The list
# writes each as a "Reads" item marked skipped, and budget.py fails on a heading of contracts.md that a step in
# CONTRACTS neither reads nor skips, so a heading added later is a choice for each such step, not a silent skip
# (INDEX Decisions, "S10-27 and S10-28 (2026-12-16)"). An untitled heading is named as budget.py's headings()
# names it.
SKIPS = {
    # Step 14 skips three, none of which its text names: the manifest (step 28's), morm-admin's dispatcher (step
    # 31's), and the untitled heading holding R-0001 to R-0005, which "Crates" and "Conventions" state too.
    "14": {"Between `morm-mgr` and `morm-admin`": "the manifest between the two tools, which this step's text doesn't use",
           "`morm-admin` layout": "the admin tool's dispatcher, which this step's text doesn't use",
           "(untitled, after Approved key decisions)": "what morm is, its repo, crates, Postgres versions and "
                                                       "prefix, which Crates and Conventions state too",
           "Groups (step 08)": "groups and masks, which this step's text doesn't use"},
    # Step 41 skips three: group masks, the admin tool's dispatcher (it adds no command) and the untitled
    # heading, as step 14 does.
    "41": {"Groups (step 08)": "groups, unused here",
           "`morm-admin` layout": "the dispatcher; no command added",
           "(untitled, after Approved key decisions)": "in Crates and Conventions too"},
}

# Parts of step 50's README section, which its subheadings group so a step reads only the notices it relies
# on (INDEX Decisions, "Step 14's budget (2026-12-04)").
N_PGB = "Notices on PgBouncer and schema changes made outside morm"
N_SERVERS = "Notices on the stale-session settings, several servers and `tx.set_local`"
N_HELD = "Notices on raw SQL and held connections"
# A part a step file splits at a `#` line inside a code block, which budget.py and a session read as a heading.
CFG = "Either a URL, or the separate fields below. Separate fields override URL parts."   # step 10's morm.toml, from
                                                                                          # [database] on, R-0061, R-0062
CFG_KEYS = "Removed and refused keys, the startup pool, sockets, `search_path` and the zone"  # step 10's R-1261 to R-1275
ROW = "[derive(morm::Row)]"                   # step 16's raw SQL requirements, after `#[derive(morm::Row)]` in R-0412's example

# step number -> other steps' files it reads, (step, None) for the whole file or (step, part) for the part
# from that heading to the next, one entry per part (INDEX Decisions, "Cross-step reads (2026-12-04)"). A step reads another's
# text where its own text relies on it: "as step N says", "under step N's rule", or a rule, list, setting,
# test or job of that step that this step builds on, uses or tests. `check_step_refs.py` checks every
# mention of another step against these lists, and says why each step it names but doesn't read needs
# none of its text. A part is named where everything relied on sits in it.
STEPS = {
    # Step 03 freezes the public query entry points steps 15 to 27 add to Conn, Db and Tx, and PoolStats's
    # four stale-session settings (INDEX Decisions, "Step 03's questions (2026-12-09)"), and opening a pool and
    # holding a connection ("Step 03's questions 10 to 12"): the parts that define them.
    "03": [("10", "Reading and writing / Connecting"),  # Db::connect, connect_as, connect_to and their options (R-0333, R-0334)
           ("11", "Performance and memory / Dynamic size"),  # .recycle_when(..), a pool option (R-0640)
           ("12", "Performance and memory / `db.hold()`"),   # db.hold() and .on_connect(..) (R-0689, R-0699)
           ("14", "Managed enums"),                   # R-1262: the four stale-session settings, for PoolStats
           ("15", "Crates and tools / Configuration: `morm.toml`"),  # db.pool(name) (R-0116)
           ("15", "Reading and writing / Get"),       # get, get_by, get_where, get_all_by, get_q
           ("15", "Reading and writing / Lists"),     # select, raw
           ("16", "Reading and writing / Related rows"),            # load_related
           ("16", "Reading and writing / Raw SQL, with no model"),  # db.sql
           ("16", ROW),                               # db.sql and db.raw take sql!'s output (R-0415)
           ("17", "Reading and writing / Insert and update"),       # insert, insert_many, insert_stream, upsert, update forms
           ("18", "Reading and writing / Delete"),    # the delete forms
           ("19", "Reading and writing / Insert and update"),       # upsert and upsert_many targets
           ("20", "Reading and writing / Get"),       # tx.get_for_update
           ("21", "Reading and writing / Deadlocks"), # db.extra_conn()
           ("22", "Reading and writing / Deadlocks"), # tx.lock, tx.advisory_lock, per-transaction limits, pool_stats()
           ("25", "Performance and memory / `db.hold()`"),          # db.close()
           ("26", "Views and groups / Groups: granular field access"),  # db.groups(mask), db.sudo()
           ("26", "Views and groups / Masks"),        # what db.groups() takes
           ("27", "Hooks / Outbox: events that must not be lost")],  # tx.emit, tx.emit_keyed
    "10": [("29", None), ("33", None), ("42", None),  # morm-migrate, morm-admin and init's morm-mgr carry TLS "as step N says"
           ("50", N_SERVERS)],                        # the refusal of servers = "one" names step 50's README notice (R-1288)
    "12": [("01", None)],                             # changes step 01's ci.yml, scripts and repo_policy tests, tagged with its CI requirement
    "13": [("05", None),                              # "as step 05 lets it widen", step 05's fit check
           ("41", None),                              # step 41's check_schema and its hold on narrowings, which the scale check relies on
           ("56", None)],                             # step 56's READ_AS and READ_AS_LIST; CARRIES "as step 56 says"
    "14": [("10", CFG),                               # host lists merged (R-0062) "as step 10 says"
           ("10", CFG_KEYS),                          # config loading refusing keys (R-1275) "as step 10 says"; R-0101's
                                                      # startup pool
           ("11", None),                              # step 11's connection generation, which *replace* raises
           ("12", "Performance and memory / Behind a pooler"),  # the standby job (R-1244) and the pooler rules
           ("12", "Performance and memory / `db.hold()`"),     # errors on a held connection "as steps 12 and 20 say" (R-0697)
           ("20", None),                              # the rows inside a transaction; 14 and 20 read each other (owner, option a)
           ("21", None),                              # step 21's nested-connection check
           ("41", "The startup check"),               # the start read "as step 41's check does", folded into its startup
                                                      # statement (R-1116, R-1117, R-1230, R-1234)
           ("50", N_PGB),                             # RECONNECT after a lowering (R-1258); a test renames a kept type as the notice
                                                      # beside changes made outside morm says (R-1253, R-1294)
           ("50", N_SERVERS),                         # the notice beside read_only, host lists and servers, "as step 50 says" (R-1288)
           ("59", "Migrations / Managed enums / Dependents")],  # RECONNECT and server_lifetime "as step 59 says" (R-1256)
    "20": [("12", None),                              # the connection task's kept error "as step 12 says"; the standby job
           ("14", None),                              # the stale-session machine; 14 and 20 read each other (owner, option a)
           ("50", N_PGB),                             # changes made outside morm (R-1253, R-1294), RECONNECT after a lowering (R-1258)
           ("50", N_SERVERS),                         # the stale-session settings (R-1268) and tx.set_local (R-1272)
           ("50", N_HELD)],                           # a held connection's release "as step 50's README notice says" (R-1293)
    "22": [("12", None)],                             # the pooler job "as step 12 sets the job up"
    "29": [("10", None),                              # sslmode's default and refusals "as step 10 says"
           ("33", None)],                             # morm-admin carries morm-migrate "as step 33 has morm-admin do"
    "30": [("29", None),                              # "under step 29's rule" for a partition's key and identity
           ("39", None)],                             # "under step 39's rule" for statements Postgres carries to children
    "32": [("29", "Migrations / Source of truth"),    # makemigrations replays the chain "through step 29's replay" (R-0544)
           ("33", "Migrations / Runtime guarantees"),  # schema_before and schema_after "built as step 33 says" (R-0600)
           ("33", "Migrations / Commands")],           # the same, from the reader's IR (R-1176)
    "33": [("10", None),                              # sslmode "as step 10 says"
           ("29", None),                              # "under step 29's rule" for a partition's key and identity
           ("32", None),                              # a decision's ID "as step 32 says of a deparsed body"
           ("39", None),                              # "under step 39's rule for a partition's pk"
           ("41", None)],                             # db_set "as step 41's check at pool start requires"
    "34": [("29", None),                              # "under step 29's rule" for a partition's key and identity
           ("33", None),                              # step 33's preflight, --decide rules and test-only op
           ("41", None)],                             # --phase contract lets through "the silent narrowings step 41 holds"
    "36": [("29", None)],                             # reads a partition's trigger as step 29 reads its constraints and indexes
    "37": [("33", None),                              # the reset every migration tx step ends with (step 33)
           ("53", None),                              # "as step 53 does for enums"
           ("57", None)],                             # replaces step 57's refusal of a composite change with dependents
    "38": [("39", None),                              # step 39's rule for retiring a table with children; the matview copy
           ("52", None)],                             # retired names mapped "as step 52 says"
    "39": [("10", None),                              # its settings go into step 10's table of settings
           ("29", None),                              # "under step 29's rule" for a partition's key and identity
           ("30", None), ("36", None),                # step 30's ops and step 36's triggers fall under R-1157's rule
           ("33", None),                              # preflight stops the run "as step 33 says"
           ("34", None),                              # step 34's rollback --fast and pg_major replay
           ("38", None),                              # retire "as step 38 says"; step 38's rollback of a retire
           ("41", None)],                             # the type families step 41's check_schema accepts
    "40": [("33", None),                              # "under step 33's rules for --decide"; its test-only op
           ("52", None),                              # retired names mapped "as step 52 says"
           ("59", None),                              # T-0217: step 59's one list of a type change's walk
           ("60", None)],                             # T-0236: revert runs online in step 60's form
    "41": [("12", "Performance and memory / Behind a pooler"),  # T-0297: the pooler job "as step 12 sets it up"
                                                      # (R-1238), and R-1234's tracked startup parameters (R-0670)
           ("14", "Managed enums"),                   # step 14's read of <n> at open, its last-read <n> and its catalog query
           ("29", "Managed enums"),                   # "under step 29's rule for a partition's identity": R-1187 sits there
           ("30", "Migrations / Typed operations"),   # step 30's op that adds identity (R-1132) or replaces a
                                                      # default with it (R-1199)
           ("32", None),                              # "as step 32 does", step 32's exit codes, with-data proof and decision IDs
           ("33", None),                              # "as step 33's preflight says"
           ("34", None),                              # rollback --fast "as step 34 says"; "under step 34's rules"
           ("39", None),                              # "step 39's rule for statements Postgres carries"
           ("40", None),                              # rehearse runs preflight "as step 40 says"
           ("59", "Test obligations"),                # updates step 59's test of a widening's fixed line
           ("60", None)],                             # step 60's key widening, its cutover and its online form in T-0221
    "42": [("10", None)],                             # step 10's shipped morm.toml and config loading
    "44": [("29", None),                              # "under step 29's rule" for a partition's key and identity
           ("41", None)],                             # db_set, "which step 41's check at pool start requires"
    "45": [("18", None),                              # T-0296: step 18's parameter matrix
           ("56", None)],                             # the cast step 56 writes as the fix for a domain array
    "49": [("34", None)],                             # extends the full-chain job step 34 set up (T-0127)
    "50": [("03", None)],                             # checks no unimplemented! from step 03 remains
    "51": [("10", None)],                             # max_rewrite_mb goes into step 10's table of settings
    "52": [("10", None),                              # settings go into step 10's table of settings
           ("38", None),                              # retires "as step 38 retires an enum type", step 38's random part
           ("39", None),                              # step 39's index check, route, cutover rule and refusals
           ("41", None),                              # the type families step 41's check_schema accepts
           ("51", None),                              # step 51's max_rewrite_mb
           ("53", None),                              # step 53's dependents, dropped and restored
           ("60", None)],                             # tables in order "as step 60's cutover takes the key table first"
    "57": [("30", None)],                             # step 30's op that drops or rebuilds an owned sequence for identity
    "58": [("38", None),                              # step 38's retired state tracks the kept column
           ("52", None)],                             # labels mapped "as step 52 says"
    "59": [("10", None),                              # pgbouncer_admin_urls in step 10's table; suites' sslmode "as step 10 says"
           ("12", None),                              # the standby job step 12 adds
           ("14", "Managed enums"),                   # a confirmation "as step 14 defines", its no-confirm list, "as step 14 says"
           ("20", "Managed enums"),                   # "as step 20's Churn counts them"
           ("38", None)],                             # step 38's source search before a retire or a rename
    "60": [("06", None),                              # step 06's typed foreign keys
           ("10", None),                              # settings go into step 10's table of settings
           ("33", None),                              # step kinds and lock_timeout "as step 33 says"
           ("34", None),                              # rollback --fast "as step 34 says"
           ("37", None),                              # refresh functions "as step 37 does"
           ("38", None),                              # retire "as step 38 does"
           ("39", None),                              # the online swap "as step 39 does", its rules, check and refusals
           ("41", None),                              # step 41's families, narrowings, lossy decision and row count
           ("51", None),                              # step 51's max_rewrite_mb
           ("52", None),                              # step 52's copy, refusals and route
           ("59", "Migrations / Managed enums / Dependents")],  # T-0234: step 59's walk opens one decision
}

OLD_LINE = ("Read `../rules.md`, `../contracts.md` and, once it exists, `../proofs.md` first. "
            "Everything needed for this step is in those files and this one.")
NEW_LINE = ("Read `../rules.md`, `../contracts.md`, this file and the sections under \"Reads\" first, "
            "and nothing else. Everything needed for this step is in those.")
NEW_LINE_C = ("Read `../rules.md`, this file and the sections under \"Reads\", those of `../contracts.md` among them, "
              "first, and nothing else. Everything needed for this step is in those.")   # a step in CONTRACTS


def block(names, steps=(), contracts=(), skips=None):
    intro = ("Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its "
             "review, reads only these sections, each from the heading that starts as named to the next heading, or for an "
             "INDEX Decisions entry, that entry:")
    if steps:   # only these lists name other steps' files, so only they say how one is read
        intro = ("Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its "
                 "review, reads only these: each section from the heading that starts as named to the next heading; "
                 "an INDEX Decisions entry, that entry; and another step's file, the whole of it, or where a part is "
                 "named, that part, from its heading to the next heading:")
    if contracts:   # it reads only these sections of contracts.md
        intro = intro.replace("Besides `../rules.md`, `../contracts.md` and this file", "Besides `../rules.md` and this file")
        intro = intro.replace("these: each section from", "these: each section, of `../contracts.md` too, from")
        intro = intro[:-1] + (". It reads none of a section of `../contracts.md` marked skipped; every heading of "
                              "that file is listed, read or skipped, which `tools/budget.py` checks:")
    lines = ["## Reads", "", intro, ""]
    items = [f"- `../contracts.md` › {c}" for c in contracts]
    items += [f"- `../contracts.md` › {c} (skipped: {why})" for c, why in (skips or {}).items()]
    for n in names:
        if n in P:
            items.append(f"- `../proofs.md` › {P[n]}")
        else:
            kind, name = I[n]
            items.append(f"- `../INDEX.md`{' Decisions' if kind == 'decision' else ''} › {name}")
    files = {f.name[:2]: f.name for f in (ROOT / "steps").glob("*.md")}
    for n, part in sorted(steps):
        items.append(f"- `{files[n]}`" + (f" › {part}" if part else ""))
    if not items:
        items = ["- nothing else"]
    lines += items
    lines += ["", "Every other owner decision in INDEX's Decisions that binds this step is already written into "
              "this file's text (`tools/decisions_by_step.md` shows how that was checked).", ""]
    return "\n".join(lines)


def main():
    for f in sorted((ROOT / "steps").glob("*.md")):
        t = f.read_text(encoding="utf-8")
        n = f.name[:2]
        t = t.replace(OLD_LINE, NEW_LINE).replace(NEW_LINE_C, NEW_LINE)
        t = re.sub(r"\n## Reads\n.*?(?=\n## )", "\n", t, flags=re.S)
        if NEW_LINE not in t:
            raise SystemExit(f"{f.name}: no reading line")
        line = NEW_LINE_C if n in CONTRACTS else NEW_LINE
        if n in CONTRACTS and n not in SKIPS:
            raise SystemExit(f"step {n} reads contracts.md in sections: give SKIPS the sections it skips")
        t = t.replace(NEW_LINE + "\n", line + "\n\n" + block(READS[n], STEPS.get(n, ()), CONTRACTS.get(n, ()),
                                                             SKIPS.get(n)), 1)
        t = re.sub(r"\n{3,}", "\n\n", t)
        f.write_text(t, encoding="utf-8")


if __name__ == "__main__":
    main()
