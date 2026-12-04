#!/usr/bin/env python3
"""One-time: splits proofs.md into what steps follow and a history file.

  split_proofs.py [REV]

Reads `proofs.md` at REV (default 905623d, the last commit before the split)
and writes `proofs.md`, which keeps each proof's result and the rules, bounds
and conditions the steps rely on, and `proofs-history.md`, which takes the
rest word for word: the round-by-round records, the fix agents' choices, the
spares' table, and the model and probe notes. Lines move whole, or sentence by
sentence where `SPLIT` says; only the headings and pointers in `ADD_*` are new.
`check_proofs_split.py` checks the result.
"""
import re
import subprocess
import sys
from pathlib import Path

from check_proofs_split import sentences

ROOT = Path(__file__).resolve().parent.parent

# Old line numbers (1-based) that move to the history file, whole.
MOVE = [
    (13, 13),        # step 02's "How to rerun"
    (146, 146),      # proof 9's "What came before, superseded"
    (179, 179),      # DE: the spikes deleted
    (182, 182),      # DF3 to DF10: fixed as the review recommends
    (200, 204),      # DL, DM, DK4/DK7-9, DJ1/DJ5-11, DH6-9: review fixes, written into R-/T- text
    (208, 208),      # step 55's build environment
    (212, 212),      # step 55's logs
    (214, 214),      # step 55's "How to rerun"
    (437, 1104),     # step 55's review rounds EF to the two answers' question
    (1114, 1420),    # rounds from the twenty-third review to the <n>-returns probe
    (1422, 1446),    # the <n>-returns and xid rounds, apart from the pg_resetwal hops
    (1448, 1821),    # the rest of the rounds, and the spares' table
    (1896, 1896),    # the spikes' last commit
]
# Old line -> indexes of its sentences that move; the rest stay.
SPLIT = {
    3: {1},          # "Every step reads this file." (now each step reads its list)
    7: {0},          # the spikes' build and run environment
    9: {0},          # which reviews decided what, and their files
    225: {0, 1, 2, 3},   # who answered what, and the design session's and review's environments
}
# Old lines that stay but lose their indent, so they read as top-level bullets
# under the headings added before them.
DEDENT = {1421, 1447}

# New text in proofs.md: inserted before the old line named.
ADD_KEEP = {
    4: [
        "",
        "Each step reads only the sections its \"Reads\" list names. The round-by-round records, "
        "the fix agents' choices, the spares' table and the model and probe notes moved word for "
        "word to `proofs-history.md`, which steps don't read; `tools/check_proofs_split.py` shows "
        "that every sentence is in one file or the other.",
        "",
    ],
    1105: [
        "### The model's switch counts the stale-session simulation cites",
        "",
        "From step 55's round on the owner's answer to the two answers' open question; the rest of "
        "that round is in `proofs-history.md`. The simulation's named settings, step 20's, rest on these counts.",
        "",
    ],
    1421: [
        "### The xid wraparound probe step 14's stale-session test cites",
        "",
        "From step 55's rounds on the `<n>`-returns case and on xid wraparound; the rest of them is "
        "in `proofs-history.md`. Step 14's test of stale sessions straight to Postgres moves the xid "
        "counter round with `pg_resetwal` the way these probes did.",
        "",
    ],
}
# New text in the history file: its opening, and a heading wherever moved text
# comes from a section whose heading stays in proofs.md (keyed by that heading's old line).
HIST_OPEN = [
    "# Proofs: history",
    "",
    "Records moved word for word out of `proofs.md` when it was split for the context budget "
    "(INDEX Decisions, \"The context budget (2026-12-04)\"). Steps don't read this file: what they "
    "follow is in their step files and in `proofs.md`. `tools/check_proofs_split.py` checks that "
    "every sentence of the old `proofs.md` is in exactly one of the two files.",
    "",
]
CONTEXT = {
    1: "## Before the split",
    5: "## Step 02: the proofs' records",
    108: "### Proof 9: the earlier design",
    173: "### Step 02: the review fixes",
    206: "## Step 55: the proofs' records",
    423: "### Step 55: the review rounds",
    1872: "### Step 55: the spikes' last commit",
}


def main():
    rev = sys.argv[1] if len(sys.argv) > 1 else "905623d"
    old = subprocess.run(["git", "show", f"{rev}:plans/plan-approved/proofs.md"], cwd=ROOT,
                         capture_output=True, text=True, check=True).stdout.split("\n")
    move = set()
    for a, b in MOVE:
        move.update(range(a, b + 1))
    keep, hist = [], list(HIST_OPEN)
    heading = 0          # old line of the nearest heading so far
    shown = None         # the heading whose context the history file last showed
    for n, line in enumerate(old, 1):
        if n in ADD_KEEP:
            keep.extend(ADD_KEEP[n])
        if line.startswith("#"):
            heading = n
        lead = re.match(r"^\s*(?:#+\s+|[-*]\s+|\d+\.\s+)?", line).group(0)

        def to_hist(text):
            nonlocal shown
            if not line.startswith("#") and heading not in move and shown != heading:
                hist.extend(["", CONTEXT[heading], ""])
                shown = heading
            if line.startswith("#"):
                shown = n
            hist.append(text)

        if not line.strip():
            keep.append("")
            hist.append("")
        elif n in SPLIT:
            parts = sentences(line)
            kept = [s for i, s in enumerate(parts) if i not in SPLIT[n]]
            gone = [s for i, s in enumerate(parts) if i in SPLIT[n]]
            if kept:
                keep.append((lead if 0 not in SPLIT[n] else "") + " ".join(kept))
            if gone:
                to_hist((lead if 0 in SPLIT[n] else "") + " ".join(gone))
        elif n in move:
            to_hist(line)
        else:
            keep.append(line.lstrip() if n in DEDENT else line)

    def tidy(lines):
        out = []
        for x in lines:
            if x == "" and (not out or out[-1] == ""):
                continue
            out.append(x)
        while out and out[-1] == "":
            out.pop()
        return "\n".join(out) + "\n"

    (ROOT / "proofs.md").write_text(tidy(keep), encoding="utf-8")
    (ROOT / "proofs-history.md").write_text(tidy(hist), encoding="utf-8")


if __name__ == "__main__":
    main()
