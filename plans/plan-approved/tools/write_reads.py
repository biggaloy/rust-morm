#!/usr/bin/env python3
"""Writes each step file's "## Reads" list, from READS below.

  write_reads.py

A step reads `rules.md`, `contracts.md`, its step file and the sections named
here, and nothing else. Why each step gets what it gets is beside it. The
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
    "14": ["P9"],                               # every parameter's carrier and cast
    "61": ["D55"],                              # over the cap even so: its requirements alone are about 39k tokens
    "62": ["S55", "P14", "P16", "P17", "SM", "XID"],  # its tests cite proofs 14 and 16, the design's evidence and the xid probe
    "15": ["P6", "P9"],
    "16": ["P6", "P9", "P13"],                  # fetch_ref; carriers; enum reads in raw SQL
    "17": ["P9"],
    "18": ["P9", "D02"],                        # DH4's parameter matrix
    "19": ["P8"],
    "20": ["P4", "D02", "P17"],                 # retry shape (DA, DF2, DH5); a standby's recovery conflict (SG)
    "63": ["D55", "P14", "SM"],                 # rows inside a transaction, the design's evidence
    "64": ["SW", "SM"],                         # the simulation's named settings rest on the switch counts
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
    "65": ["P9", "D02"],                        # the zone test at startup (DI1, DI3, DI4, DJ2)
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
    "59": ["S55", "P15", "P18", "D55"],         # the refresh and the no-op ALTER; plpgsql_check's rules
    "66": ["P15", "P16", "P17", "P18", "EF9"],  # its tests: "the way proof 16 / 17 recorded", proof 18
    "67": [], "68": [],
    "60": [],
}

OLD_LINE = ("Read `../rules.md`, `../contracts.md` and, once it exists, `../proofs.md` first. "
            "Everything needed for this step is in those files and this one.")
NEW_LINE = ("Read `../rules.md`, `../contracts.md`, this file and the sections under \"Reads\" first, "
            "and nothing else. Everything needed for this step is in those.")


def block(names):
    lines = ["## Reads", "",
             "Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its "
             "review, reads only these sections, each from the heading that starts as named to the next heading, or for an "
             "INDEX Decisions entry, that entry:", ""]
    items = []
    for n in names:
        if n in P:
            items.append(f"- `../proofs.md` › {P[n]}")
        else:
            kind, name = I[n]
            items.append(f"- `../INDEX.md`{' Decisions' if kind == 'decision' else ''} › {name}")
    if not items:
        items = ["- nothing else"]
    lines += items
    lines += ["", "Every other owner decision in INDEX's Decisions that binds this step is already written into "
              "this file's text (`tools/decisions_by_step.md` shows how that was checked).", ""]
    return "\n".join(lines)


def main():
    for f in sorted((ROOT / "steps").glob("*.md")):
        t = f.read_text(encoding="utf-8")
        t = t.replace(OLD_LINE, NEW_LINE)
        t = re.sub(r"\n## Reads\n.*?(?=\n## )", "\n", t, flags=re.S)
        if NEW_LINE not in t:
            raise SystemExit(f"{f.name}: no reading line")
        t = t.replace(NEW_LINE + "\n", NEW_LINE + "\n\n" + block(READS[f.name[:2]]), 1)
        t = re.sub(r"\n{3,}", "\n\n", t)
        f.write_text(t, encoding="utf-8")


if __name__ == "__main__":
    main()
