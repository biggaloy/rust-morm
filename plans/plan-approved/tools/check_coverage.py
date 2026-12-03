#!/usr/bin/env python3
"""Coverage checks for plan-approved.

  check_coverage.py                    plan level: every requirement and test
                                       obligation is in exactly one place, with
                                       its text intact
  check_coverage.py --code DIR...      also: each done step has every code
                                       requirement and obligation tagged
  check_coverage.py --step NN --code DIR...
                                       the same for one step, whatever its
                                       status, so a step can check itself

A tag is any line holding `covers:` followed by IDs, in any comment style.
"""
import hashlib
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
man = json.loads((ROOT / "tools/manifest.json").read_text(encoding="utf-8"))
errs = []
ids = re.compile(r"\b[RT]-\d{4}\b")
SUFFIXES = {".rs", ".stderr", ".py", ".sh", ".yml", ".yaml", ".toml", ".md", ".sql"}
STATUSES = {"todo", "in progress", "in review", "done"}
known = {x["id"] for x in man["reqs"] + man["tests"]}

argv = sys.argv[1:]
only = None
if "--step" in argv:
    i = argv.index("--step")
    only = argv[i + 1] if i + 1 < len(argv) else ""
    del argv[i:i + 2]
    if "--code" not in argv:
        sys.exit("--step needs --code")
for a in argv:
    if a.startswith("-") and a != "--code":
        sys.exit(f"unknown argument {a}")
if argv and argv[0] != "--code":
    sys.exit(f"unknown argument {argv[0]}")

master = (ROOT.parent / "rust-morm-plan.md").read_bytes()
if hashlib.sha256(master).hexdigest() != man["master_sha256"]:
    errs.append("rust-morm-plan.md has changed, but it's frozen")

# An item is placed where it's defined: a line that starts with its bold ID, as a
# requirement block does, or a table row that starts with its ID. Any other
# mention, such as a requirement naming one that a sub-step split from the same
# step holds, is a reference, and only has to be a known ID.
defined = re.compile(r"^(?:- )?\*\*([RT]-\d{4})\*\*|^\| ([RT]-\d{4}) \|", re.M)
texts, placed = {}, defaultdict(list)
for f in sorted((ROOT / "steps").glob("*.md")):
    t = f.read_text(encoding="utf-8")
    texts[f.name] = t
    for i in set(ids.findall(t)):
        if i not in known:
            errs.append(f"{i}: in {f.name} but not in the manifest")
    for i in {a or b for a, b in defined.findall(t)}:
        placed[i].append(f.name)
contracts = (ROOT / "contracts.md").read_text(encoding="utf-8")
index = (ROOT / "INDEX.md").read_text(encoding="utf-8")
coverage = (ROOT / "coverage.md").read_text(encoding="utf-8")


def exact(block, hay):
    """The block appears whole on its own lines."""
    return ("\n" + block + "\n") in ("\n" + hay + "\n")


stem = {f: f[3:-3] for f in texts}
for f, t in texts.items():
    # nothing may sit among the requirements unless the manifest knows it
    sec = t.split("## Requirements\n", 1)[-1].split("## Test obligations\n", 1)[0]
    for r in man["reqs"]:
        if r["step"] == stem[f]:
            sec = ("\n" + sec + "\n").replace("\n" + r["block"] + "\n", "\n", 1)
    if sorted(x for x in sec.splitlines() if x.strip()) != man["frame"].get(stem[f]):
        errs.append(f"{f}: unexpected lines among requirements")
    sec = t.split("## Test obligations\n", 1)[-1]
    for line in sec.splitlines():
        if line.startswith("| T-") and not any(line == f"| {x['id']} | {x['kind']} | {x['text']} |" for x in man["tests"] if x["step"] == stem[f]):
            errs.append(f"{f}: test row doesn't match the manifest: {line[:70]}")


for r in man["reqs"]:
    n = r["id"]
    if not re.search(rf"^\| {n} \|", coverage, re.M):
        errs.append(f"{n}: missing from coverage.md")
    if r["step"] in ("contracts", "index"):
        if placed[n]:
            errs.append(f"{n}: belongs in {r['step']}, but it's in {placed[n]}")
        hay = contracts if r["step"] == "contracts" else index
        if not exact(r["block"], hay):
            errs.append(f"{n}: missing or changed in {'contracts.md' if r['step'] == 'contracts' else 'INDEX.md'}")
        continue
    if len(placed[n]) != 1:
        errs.append(f"{n}: expected in one step, found {placed[n]}")
    elif stem[placed[n][0]] != r["step"]:
        errs.append(f"{n}: in {placed[n][0]}, but the manifest says {r['step']}")
    elif not exact(r["block"], texts[placed[n][0]]):
        errs.append(f"{n}: changed in {placed[n][0]}; an approved edit must update tools/manifest.json too")
for t in man["tests"]:
    n = t["id"]
    if not re.search(rf"^\| {n} \|", coverage, re.M):
        errs.append(f"{n}: missing from coverage.md")
    if len(placed[n]) != 1:
        errs.append(f"{n}: expected in one step, found {placed[n]}")
    elif stem[placed[n][0]] != t["step"]:
        errs.append(f"{n}: in {placed[n][0]}, but the manifest says {t['step']}")
    elif f"| {n} | {t['kind']} | {t['text']} |" not in texts[placed[n][0]]:
        errs.append(f"{n}: changed in {placed[n][0]}; an approved edit must update tools/manifest.json too")

for item in man["reqs"] + man["tests"]:
    if item["step"] not in ("contracts", "index") and item["step"] not in stem.values():
        errs.append(f"{item['id']}: no step file named {item['step']}")

m = re.search(r"^Totals: (\d+) requirements, (\d+) test obligations\.$", coverage, re.M)
if not m or (int(m[1]), int(m[2])) != (len(man["reqs"]), len(man["tests"])):
    errs.append("coverage.md totals don't match the manifest")
for prefix, items in (("R", man["reqs"]), ("T", man["tests"])):
    if [x["id"] for x in items] != [f"{prefix}-{i:04d}" for i in range(1, len(items) + 1)]:
        errs.append(f"{prefix} IDs aren't contiguous")
for r in man["reqs"]:
    st = {v: k for k, v in {f[:2]: f[3:-3] for f in texts}.items()}.get(r["step"], r["step"])
    if not re.search(rf"^\| {r['id']} \| {r['kind']} \| {st} \|", coverage, re.M):
        errs.append(f"{r['id']}: kind or step differs between coverage.md and the manifest")
for t in man["tests"]:
    st = {v: k for k, v in {f[:2]: f[3:-3] for f in texts}.items()}.get(t["step"], t["step"])
    if not re.search(rf"^\| {t['id']} \| {t['kind']} \| {st} \|", coverage, re.M):
        errs.append(f"{t['id']}: type or step differs between coverage.md and the manifest")

rows = re.findall(r"^\| (\d{2}) \|.*\|\s*([^|]*?)\s*\|\s*$", index, re.M)
if len(rows) != len(texts):
    errs.append(f"INDEX.md lists {len(rows)} steps, steps/ has {len(texts)}")
for num, st in rows:
    if st not in STATUSES:
        errs.append(f"INDEX.md: step {num} has unknown status {st!r}")
done = {n for n, st in rows if st == "done"}

if "--code" in argv:
    dirs = argv[argv.index("--code") + 1:]
    nums = {f[:2] for f in texts}
    if only is not None and only not in nums:
        sys.exit(f"unknown step {only!r}: use two digits, 01 to {max(nums)}")
    tags = set()
    for d in dirs:
        if not Path(d).exists():
            continue
        for p in Path(d).rglob("*"):
            if p.is_file() and p.suffix in SUFFIXES:
                for line in p.read_text(encoding="utf-8", errors="ignore").splitlines():
                    if "covers:" in line:
                        tags.update(ids.findall(line.split("covers:", 1)[1]))
    for t in sorted(tags - known):
        errs.append(f"{t}: tagged in code but unknown")
    names = {f[3:-3]: f[:2] for f in texts}
    wanted = {only} if only else done
    for item in man["reqs"] + man["tests"]:
        if item.get("kind") in ("info", "doc"):
            continue
        st = names.get(item["step"])
        if st in wanted and item["id"] not in tags:
            errs.append(f"{item['id']}: step {st} has no test tagged with it")

for e in errs[:300]:
    print(e)
print(f"{len(man['reqs'])} requirements, {len(man['tests'])} test obligations, {len(errs)} problems")
sys.exit(1 if errs else 0)
