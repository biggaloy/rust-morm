#!/usr/bin/env python3
"""Shows that the split of proofs.md moved text and changed none.

  check_proofs_split.py [REV]

Every sentence of `proofs.md` at REV (default 905623d, the last commit before
the split) must be in today's `proofs.md` and `proofs-history.md` together
exactly as often as it was in the old file, so each copy is in one of the two. A sentence is a line's text,
with its indent, list marker or heading marks taken off, cut at each full stop,
question or exclamation mark followed by a space and a capital, a backtick, a
bold mark or a bracket, outside code spans. Sentences the split added (the
history file's headings and the pointers between the files) are listed in full,
so a reader can see each one is new and says nothing a step must follow.
Exit 0 when nothing is lost or doubled.
"""
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEAD = re.compile(r"^\s*(?:#+\s+|[-*]\s+|\d+\.\s+)?")
CODE = re.compile(r"(`+)(.+?)\1")
CUT = re.compile(r"(?<=[.?!])\s+(?=[A-Z`*(\[\"_\x00])")


def sentences(line):
    """The sentences of one line, as the docstring defines them."""
    text = LEAD.sub("", line, count=1).strip()
    if not text:
        return []
    spans = []

    def hide(m):
        spans.append(m.group(0))
        return f"\x00{len(spans) - 1}\x00"

    hidden = CODE.sub(hide, text)
    out = []
    for part in CUT.split(hidden):
        out.append(re.sub(r"\x00(\d+)\x00", lambda m: spans[int(m.group(1))], part).strip())
    return [s for s in out if s]


def count(text):
    c = Counter()
    for line in text.split("\n"):
        c.update(sentences(line))
    return c


def main():
    rev = sys.argv[1] if len(sys.argv) > 1 else "905623d"
    old = subprocess.run(["git", "show", f"{rev}:plans/plan-approved/proofs.md"], cwd=ROOT,
                         capture_output=True, text=True, check=True).stdout
    keep = (ROOT / "proofs.md").read_text(encoding="utf-8")
    hist = (ROOT / "proofs-history.md").read_text(encoding="utf-8")
    before, k, h = count(old), count(keep), count(hist)
    after = k + h
    lost = before - after
    doubled = Counter({s: after[s] - before[s] for s in before if after[s] > before[s]})
    added = Counter({s: n for s, n in after.items() if s not in before})
    for s, n in sorted(lost.items()):
        print(f"LOST x{n}: {s[:160]}")
    for s, n in sorted(doubled.items()):
        print(f"MORE COPIES THAN BEFORE x{n}: {s[:160]}")
    print(f"{sum(before.values())} sentences before ({len(old.encode())} bytes); "
          f"{sum(k.values())} in proofs.md ({len(keep.encode())} bytes), "
          f"{sum(h.values())} in proofs-history.md ({len(hist.encode())} bytes)")
    print(f"{sum(lost.values())} lost, {sum(doubled.values())} doubled, {sum(added.values())} added by the split:")
    for s, n in sorted(added.items()):
        print(f"  ADDED x{n}: {s}")
    sys.exit(1 if lost or doubled else 0)


if __name__ == "__main__":
    main()
