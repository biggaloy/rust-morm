#!/usr/bin/env python3
"""Shows that a plan change only moved requirements and test obligations.

  check_moves.py [REV]

Compares `tools/manifest.json` at REV (default 905623d, before the context-budget
split) with today's: every ID must be there with the same kind, plan line and a
text and block whose SHA-256 is unchanged, and the frozen plan's hash must be
the same. What may differ is the step an ID sits in; each move is listed by the
step it left and the step it joined. Exit 0 when nothing but moves changed.
"""
import hashlib
import json
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def sha(x):
    return hashlib.sha256((x or "").encode("utf-8")).hexdigest()


def main():
    rev = sys.argv[1] if len(sys.argv) > 1 else "905623d"
    old = json.loads(subprocess.run(["git", "show", f"{rev}:plans/plan-approved/tools/manifest.json"], cwd=ROOT,
                                    capture_output=True, text=True, check=True).stdout)
    new = json.loads((ROOT / "tools/manifest.json").read_text(encoding="utf-8"))
    errs, moves = [], defaultdict(list)
    if old["master_sha256"] != new["master_sha256"]:
        errs.append("the frozen plan's hash changed")
    for key in ("reqs", "tests"):
        a = {x["id"]: x for x in old[key]}
        b = {x["id"]: x for x in new[key]}
        if set(a) != set(b):
            errs.append(f"{key}: IDs added {sorted(set(b) - set(a))}, removed {sorted(set(a) - set(b))}")
        same = 0
        for i in sorted(set(a) & set(b)):
            x, y = a[i], b[i]
            for f in ("kind", "line"):
                if x.get(f) != y.get(f):
                    errs.append(f"{i}: {f} changed")
            for f in ("text", "block"):
                if sha(x.get(f)) != sha(y.get(f)):
                    errs.append(f"{i}: {f} changed (SHA-256 {sha(x.get(f))[:12]} to {sha(y.get(f))[:12]})")
            if x["step"] != y["step"]:
                moves[(x["step"], y["step"])].append(i)
            if all(sha(x.get(f)) == sha(y.get(f)) for f in ("text", "block")):
                same += 1
        print(f"{key}: {len(b)} IDs, {same} with the same text and block hash as at {rev}")
    for (s, t), ids in sorted(moves.items()):
        print(f"moved {s} -> {t}: {len(ids)}: {', '.join(ids)}")
    for e in errs:
        print(e)
    print(f"{sum(len(v) for v in moves.values())} moved, {len(errs)} other changes")
    sys.exit(1 if errs else 0)


if __name__ == "__main__":
    main()
