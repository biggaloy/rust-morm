#!/usr/bin/env python3
"""Shows that no step leans on another step's text that it doesn't read.

  check_step_refs.py            exit 1 on a gap
  check_step_refs.py --list     also lists every mention, step by step

A step session reads only its reading set (`budget.py`), whose "Reads" list may
name another step's file, whole or by part (INDEX Decisions, "Cross-step
reads (2026-12-04)"). This script finds every place a step file names another
step ("step 14", "steps 39 and 52", "Steps 31, 32 and 33"), outside the lines
that only place the step in the build: its title, the bullets under it
("Depends on", "Can run beside", ...), its "Reads" list and its "Out of scope"
list, which says what this step leaves to others. Then, for each pair of a
step and a step it names:

1. A mention that defers to the other step's text is a gap unless the "Reads"
   list names that step's file or a part of it: "as step N says" (or states,
   does, sets up, ...), "as step N's ... does", "under step N's rule", "step N
   says" or "states" or "defines". No explanation can excuse one.
2. Any other mention is read too (step N's rule, list, setting, test or test
   job that this step builds on, uses or tests), or NOT_READ below says why the
   step needs none of that step's text, with the number of mentions it covers,
   so a new mention fails the check until someone decides it.
3. A "Reads" list names no step file that its text doesn't mention, and every
   NOT_READ entry is still needed.

A part is named where the reliance sits in that part; `write_reads.py` says
which, beside each step's list. What the script can't prove: that a part
holds everything a mention relies on. A review reads the mention and the part.

Requirement and test IDs are already one step's each: `check_coverage.py`
places an ID in every step file that names it, so no step names another
step's ID. The stale-session machine's rows (A1 to E) are named only in steps
14 and 20, which read each other's files.
"""
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from budget import reads  # noqa: E402

REF = re.compile(r"\b[Ss]teps? (\d{2}(?:(?:,| to| and| or|, and|, or)? ?\d{2})*)\b")
META = re.compile(r"^(# Step \d|- \*\*(Phase|Depends on|Can run beside|Crates|PR approval):\*\*)")
DEFER = [   # filled in with the step's number; the second form also holds "step 14's no-confirm list says"
    r"\b(?:as|under) steps? (?:\d{2}(?:,? (?:and|or) |, ))*NN\b",
    r"\bsteps? (?:\d{2}(?:,? (?:and|or) |, ))*NN(?:'s [^.,;:]*?)? (?:says?|states?|defines?)\b",
]

_OWN = "says only which step builds, keeps or changes something; this step's text states what it does itself"
_CTX = "in \"Context from other steps\", which states what this step needs from it"
_HIST = "a record of what an earlier step ran"
_PROOF = "names a proof's record in `proofs.md`, which this step's \"Reads\" list names"
_TESTED = "says which steps test that their commands run this step's `Op::preflight()` checks"
_RUNS = ("says this step's command runs step 30's `Op::preflight()` checks; this step's text states how it "
         "finds and runs them, and each check carries its own SQL, in the form `Preflight::to_op_data()` gives, "
         "and builds its message from the rows it finds")
NOT_READ = {   # (step, step it names): (mentions, why this step needs none of that step's text)
    ("04", "41"): (1, "says which step refuses a `SQL_ASCII` database; how this step counts characters is its "
                      "own"),
    ("05", "13"): (2, _OWN), ("05", "56"): (1, _OWN),
    ("10", "14"): (3, "step 14's settings point here, its ceilings are an example of a bound T-0320 "
                      "catches in any setting the table holds, and it names the step whose scanner "
                      "`standard_conforming_strings=on` is sent for; this step's text says what it sends"),
    ("10", "41"): (1, _OWN),
    ("10", "55"): (1, _PROOF),
    ("10", "59"): (1, "names step 59's `pgbouncer_admin_urls` connections among every connection the rule "
                      "covers, by the setting's name; the rule is this step's"),
    ("11", "10"): (2, "names step 10's interim `Db` and its tests, which this step replaces and keeps "
                      "passing; `contracts.md`, under `impl Db`, states the interim `Db`"),
    ("11", "14"): (1, "says how step 14 uses the connection generation this step builds; this step's text "
                      "states the generation"),
    ("12", "14"): (1, "names the step whose scanner `standard_conforming_strings=on` is sent for; this "
                      "step's text says what it sends"),
    ("12", "50"): (1, _OWN), ("12", "55"): (1, _PROOF),
    ("12", "59"): (1, "names the test the extra PgBouncer instances are for; this step's text states the "
                      "instances"),
    ("13", "15"): (2, _OWN),
    ("15", "14"): (1, "says where T-0348 moved from (owner decision, 2026-12-25, Q9); this step's text states what it tests"),
    ("14", "39"): (2, "names the steps that build shadow indexes, as the reason for the name mapping this "
                      "step's text states in full (`_morm_new_<name>`)"),
    ("14", "52"): (1, "the same sentence as step 39's"),
    ("14", "15"): (3, "says the decoder choice and the caches-off text read moved to step 15 (owner decisions, 2026-12-25, Q1 and Q9); this step builds none of it"),
    ("14", "60"): (1, "the same sentence as step 39's"),
    ("16", "45"): (1, _OWN), ("17", "20"): (1, _OWN),
    ("20", "55"): (1, _PROOF),
    ("30", "01"): (1, _HIST), ("30", "51"): (1, _OWN), ("30", "56"): (1, _CTX),
    ("30", "32"): (1, _TESTED),
    ("30", "33"): (3, _CTX + "; and " + _TESTED + "; and " + _OWN + ": step 33 records `drop_identity`'s "
                      "next value"),
    ("30", "34"): (2, _TESTED + "; and " + _OWN + ": step 34 gives `drop_identity`'s next value back"),
    ("30", "57"): (1, _CTX),
    ("31", "32"): (1, _OWN),
    ("32", "30"): (2, _RUNS), ("32", "53"): (1, _OWN),
    ("33", "30"): (3, _RUNS + "; and once that it records the value step 30's `Op::stored_value()` names, "
                      "which this step's text says where and when it reads"),
    ("33", "34"): (1, _OWN),
    ("34", "01"): (1, _HIST), ("34", "30"): (2, _RUNS), ("34", "49"): (1, _OWN),
    ("35", "41"): (1, _OWN), ("35", "59"): (1, _OWN),
    ("37", "32"): (1, _CTX), ("37", "59"): (1, _OWN),
    ("32", "38"): (1, "says which step's `down_fill` ends its rule that a table losing a required column gets no "
                      "rows; what is done until then is this step's own"),
    ("38", "14"): (1, "lists step 14's signals among what knows a retired name by its `_morm_retired_` start; "
                      "this step's rule is that the start never changes"),
    ("38", "32"): (2, "lists step 32 in its context, and says what this step undoes of step 32's proof: a table "
                      "that loses a required column gets no made-up rows; this step's text says what changes"),
    ("38", "33"): (1, _CTX), ("38", "34"): (1, _CTX),
    ("38", "35"): (1, _OWN), ("38", "59"): (2, _OWN),
    ("39", "14"): (3, "says how step 14 recovers from or maps what this step's cutover causes; this step "
                      "names its shadow indexes as its own text states"),
    ("39", "32"): (1, _CTX), ("39", "37"): (1, _CTX), ("39", "52"): (1, _OWN), ("39", "59"): (1, _CTX),
    ("39", "60"): (3, _OWN),
    ("41", "10"): (2, "says step 10 sets the configured `search_path` and built the parser this step "
                      "calls; R-1234 states how the parser reads a list and that the value is always one"),
    ("41", "17"): (1, _CTX),
    ("49", "01"): (1, _HIST),
    ("50", "12"): (1, "step 12 starts the README's \"Contributing\" section; this step's R-1240 states the "
                      "notice in full"),
    ("51", "30"): (1, _CTX), ("51", "31"): (1, _CTX), ("51", "32"): (1, _CTX), ("51", "33"): (1, _CTX),
    ("51", "37"): (1, _CTX), ("51", "38"): (1, _CTX), ("51", "53"): (2, _OWN), ("51", "57"): (1, _CTX),
    ("52", "14"): (2, "says step 14 maps the shadow index names this step's text gives in full"),
    ("52", "54"): (1, _CTX), ("52", "59"): (1, _CTX),
    ("53", "32"): (1, _CTX), ("53", "33"): (1, _CTX), ("53", "37"): (1, _CTX), ("53", "51"): (1, _CTX),
    ("54", "51"): (1, _CTX), ("54", "53"): (1, _CTX), ("54", "58"): (1, _CTX),
    ("55", "02"): (1, "continues step 02's proof numbering; step 55 is done"),
    ("55", "14"): (1, "names the steps that keep the proofs' tests; step 55 is done"),
    ("55", "59"): (3, "names what step 59 builds on the proofs' results; step 55 is done"),
    ("56", "05"): (1, _CTX), ("56", "13"): (1, _CTX), ("56", "30"): (1, _CTX), ("56", "32"): (1, _OWN),
    ("56", "35"): (3, _OWN), ("56", "41"): (1, _CTX),
    ("57", "29"): (1, _CTX), ("57", "32"): (1, _CTX), ("57", "33"): (2, _CTX), ("57", "34"): (1, _CTX),
    ("57", "35"): (1, _CTX), ("57", "36"): (1, _CTX), ("57", "37"): (2, _OWN), ("57", "51"): (2, _OWN),
    ("57", "58"): (1, _OWN),
    ("58", "31"): (1, _CTX), ("58", "32"): (1, _CTX), ("58", "33"): (1, _CTX), ("58", "51"): (2, _CTX),
    ("58", "57"): (1, _CTX),
    ("59", "29"): (1, _CTX), ("59", "32"): (2, _CTX), ("59", "33"): (1, _CTX), ("59", "34"): (1, _CTX),
    ("59", "35"): (1, _CTX), ("59", "37"): (4, _CTX), ("59", "39"): (1, _CTX), ("59", "40"): (1, _CTX),
    ("59", "51"): (1, _CTX), ("59", "52"): (1, _CTX), ("59", "53"): (1, _CTX), ("59", "55"): (1, _PROOF),
    ("59", "57"): (2, _CTX), ("59", "60"): (1, _CTX),
    ("60", "05"): (1, _CTX), ("60", "13"): (1, "says step 13 stops apps writing extra decimals, as the reason "
                                                "this case is rare; nothing here depends on how"),
    ("60", "14"): (3, "says step 14 maps the shadow index names this step's text gives in full"),
    ("60", "30"): (1, _CTX),
}


def mentions(text, me):
    """(step named, line number, line, deferring?) for each mention of another step outside the placing lines."""
    out, sec = [], ""
    for i, line in enumerate(text.split("\n"), 1):
        if line.startswith("#"):
            sec = line.lstrip("#").strip()
        if sec in ("Reads", "Out of scope") or META.match(line):
            continue
        for m in REF.finditer(line):
            nums = re.findall(r"\d{2}", m.group(1))
            if " to " in m.group(1) and len(nums) == 2:
                nums = [f"{k:02d}" for k in range(int(nums[0]), int(nums[1]) + 1)]
            for n in nums:
                if n != me:
                    defer = any(re.search(p.replace("NN", n), line) for p in DEFER)
                    out.append((n, i, line, defer))
    return out


def main():
    files = {f.name[:2]: f for f in sorted((ROOT / "steps").glob("*.md"))}
    gaps, used, listing = [], set(), []
    for me, f in files.items():
        text = f.read_text(encoding="utf-8")
        read = defaultdict(list)
        for file, kind, name in reads(text) or []:
            if kind in ("step", "part"):
                read[file[:2]].append(name or "whole file")
        by = defaultdict(list)
        for n, i, line, defer in mentions(text, me):
            by[n].append((i, defer))
        for n in sorted(by):
            ms = by[n]
            how = ", ".join(read[n]) if n in read else None
            listing.append(f"{me} -> {n}: {len(ms)} mention(s) on lines {', '.join(str(i) for i, _ in ms)}; "
                           f"{'read: ' + how if how else 'not read'}")
            if how:
                if (me, n) in NOT_READ:
                    gaps.append(f"step {me} reads step {n}, and NOT_READ explains it too")
                continue
            deferring = [i for i, d in ms if d]
            if deferring:
                gaps.append(f"step {me} defers to step {n}'s text on line(s) {', '.join(map(str, deferring))}, "
                            f"and its \"Reads\" list doesn't name {files[n].name}")
            elif (me, n) not in NOT_READ:
                gaps.append(f"step {me} names step {n} on line(s) {', '.join(str(i) for i, _ in ms)}, "
                            f"which its \"Reads\" list doesn't name and NOT_READ doesn't explain")
            else:
                used.add((me, n))
                if NOT_READ[(me, n)][0] != len(ms):
                    gaps.append(f"step {me} names step {n} {len(ms)} time(s), and NOT_READ explains "
                                f"{NOT_READ[(me, n)][0]}: decide the new ones")
        for n in read:
            if n not in by:
                gaps.append(f"step {me} reads step {n}'s file, which its text never names")
    for k in sorted(set(NOT_READ) - used):
        if not any(g.startswith(f"step {k[0]} reads step {k[1]},") for g in gaps):
            gaps.append(f"NOT_READ explains step {k[0]} naming step {k[1]}, which it no longer does")
    if "--list" in sys.argv[1:]:
        print("\n".join(listing))
    for g in gaps:
        print(g)
    pairs = len(listing)
    readn = sum(1 for x in listing if "; read: " in x)
    print(f"{len(files)} steps, {pairs} pairs of a step and a step it names: {readn} read, "
          f"{pairs - readn} explained; {len(gaps)} gaps")
    sys.exit(1 if gaps else 0)


if __name__ == "__main__":
    main()
