#!/usr/bin/env python3
"""Shows that a plan change only moved requirements and test obligations.

  check_moves.py [REV]

Compares `tools/manifest.json` at REV (default 905623d, before the context-budget
split) with today's: every ID must be there with the same kind, plan line and a
text and block whose SHA-256 is unchanged, and the frozen plan's hash must be
the same. The manifest's `frame`, the lines each step file has among its
requirements besides the requirement blocks, must be the same step by step,
apart from headings added, which are listed (a step gaining subheadings that
group its requirements); unless a step moved: then each frame line must still
be in some step's frame, and every line a step's frame gained is listed. Each
step file that exists at REV and now must have the IDs that start its blocks
and rows, those in both, in the same order. What may differ is the step an ID
sits in; each move is listed by the step it left and the step it joined.
Exit 0 when nothing but moves and added headings changed.
"""
import hashlib
import json
import re
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def sha(x):
    return hashlib.sha256((x or "").encode("utf-8")).hexdigest()


BLOCK_ID = re.compile(r"^(?:- )?\*\*([RT]-\d{4})\*\*|^\| ([RT]-\d{4}) \|", re.M)


def step_files(rev):
    """For each step file at REV and now, the IDs whose blocks start a line, in file order."""
    def ids(text):
        return [m.group(1) or m.group(2) for m in BLOCK_ID.finditer(text)]
    names = subprocess.run(["git", "ls-tree", "--full-tree", "--name-only", f"{rev}:plans/plan-approved/steps"],
                           cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
    out = {}
    for n in names:
        f = ROOT / "steps" / n
        if f.is_file():
            old = subprocess.run(["git", "show", f"{rev}:plans/plan-approved/steps/{n}"], cwd=ROOT,
                                 capture_output=True, text=True, check=True).stdout
            out[n[:2]] = (ids(old), ids(f.read_text(encoding="utf-8")))
    return out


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
    fa, fb = old.get("frame", {}), new.get("frame", {})
    if not moves:
        if set(fa) != set(fb):
            errs.append(f"frame: steps added {sorted(set(fb) - set(fa))}, removed {sorted(set(fa) - set(fb))}")
        for s in sorted(set(fa) & set(fb)):
            if fa[s] != fb[s]:
                lost, gained = Counter(fa[s]) - Counter(fb[s]), Counter(fb[s]) - Counter(fa[s])
                for x in sorted(lost):
                    errs.append(f"frame of {s}: line lost: {x[:100]}")
                for x in sorted(gained):
                    if x.startswith("#"):
                        print(f"frame of {s}: heading added: {x}")
                    else:
                        errs.append(f"frame of {s}: line added that isn't a heading: {x[:100]}")
        same_frame = sum(1 for s in set(fa) & set(fb) if fa[s] == fb[s])
        print(f"frame: {len(fb)} steps, {same_frame} with the same lines as at {rev}")
    else:
        la = Counter(x for v in fa.values() for x in v)
        lb = Counter(x for v in fb.values() for x in v)
        for x in sorted(la - lb):
            errs.append(f"frame line lost: {x[:100]}")
        for x in sorted(lb - la):
            print(f"frame line added: {x[:100]}")
        print(f"frame: {sum(la.values())} lines at {rev}, {sum(lb.values())} now, {sum((la - lb).values())} lost")
    order_same = 0
    for s, (a_ids, b_ids) in sorted(step_files(rev).items()):
        common = set(a_ids) & set(b_ids)
        if [i for i in a_ids if i in common] != [i for i in b_ids if i in common]:
            errs.append(f"step {s}: its IDs are in another order than at {rev}")
        else:
            order_same += 1
    print(f"order: {order_same} step files with their IDs in the same order as at {rev}")
    for (s, t), ids in sorted(moves.items()):
        print(f"moved {s} -> {t}: {len(ids)}: {', '.join(ids)}")
    for e in errs:
        print(e)
    print(f"{sum(len(v) for v in moves.values())} moved, {len(errs)} other changes")
    sys.exit(1 if errs else 0)


if __name__ == "__main__":
    main()
