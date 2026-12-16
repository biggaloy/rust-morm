#!/usr/bin/env python3
"""Measures each step's reading set against the context budget.

  budget.py                 the table, today's files; exit 1 if a step is over,
                            its "Reads" list names a section that isn't there,
                            or it reads `contracts.md` in sections and a heading
                            of it is neither read nor skipped
  budget.py --before REV    adds the reading set each step had at REV, when a
                            session read rules.md, contracts.md, the whole of
                            proofs.md, INDEX's "Decisions since the split" and
                            its step file
  budget.py --step NN       one step's reading set, section by section

A step's reading set is `rules.md`, `contracts.md`, its step file and what its
"## Reads" list names. Where the list names sections of `contracts.md`
(- `../contracts.md` › Crates), the step reads those sections of it instead of
the whole file (INDEX Decisions, "S10-24 and step 14's budget"). Such a list
also names each section it skips, in the same form, marked
(- `../contracts.md` › `morm-admin` layout (skipped: why)), and every heading
of `contracts.md` must be read or skipped, so a heading added later stops this
until it's one or the other (INDEX Decisions, "S10-27 and S10-28"). An
untitled heading is named "(untitled, after <the heading before it>)". The list also
names sections of `proofs.md` and `INDEX.md`, each from its
heading to the next heading of any level, or for an INDEX Decisions entry, that
entry's bullet; and other step files, whole (- `20-transactions.md`) or by
part, each from its heading to the next (- `41-rolling.md` › Migrations / Rolling
deploys), one item per part, which a step names where its text relies on that step's text (INDEX
Decisions, "Cross-step reads (2026-12-04)"; `check_step_refs.py` checks it).
A review reads the same plus the diff.

Tokens are estimated, not counted: UTF-8 bytes / BYTES_PER_TOKEN, rounded up.
No tokenizer runs offline here; Claude's tokenizers give about 3.3 to 4 bytes
a token on this kind of text (English with code spans, IDs and tables), so 3.3
errs on the high side. Step 03's session, the first to run under this budget,
calibrates it: the coordinator compares the tokens that session really used
with `budget.py --step 03` and the size of its brief, and sets BYTES_PER_TOKEN
from that in the next plan PR.

The budget is SHARE of WINDOW; the reading set may use all of it but MARGIN.
The margin is left for the code, tests, command output and, in a review, the
diff, and for what a session spends before it reads the plan: the system
prompt, the tool definitions, CLAUDE.md and memory, and the agent's brief.
That overhead isn't measured here (it isn't in the repo); the margin covers it.

WINDOW is 1M tokens: the owner withdrew the step splits after PR #5's first
review and confirmed that agent sessions have a 1M-token window (INDEX
Decisions, "The context budget, after PR #5's review").
"""
import math
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WINDOW = 1_000_000        # tokens; the owner confirmed it (see above)
SHARE = 0.30              # rules.md: "under about 30% of the context window"
MARGIN = 0.40             # of the budget, kept for code, tests, output and diffs
BYTES_PER_TOKEN = 3.3
BUDGET = int(WINDOW * SHARE)
CAP = int(BUDGET * (1 - MARGIN))
ITEM = re.compile(r"^- `\.\./(proofs\.md|INDEX\.md|contracts\.md)`( Decisions)? › (.+)$")
STEP_ITEM = re.compile(r"^- `(\d{2}-[a-z0-9-]+\.md)`(?: › (.+))?$")
SKIP = re.compile(r"^(.+?) \(skipped: .+\)$")   # a `contracts.md` section a step doesn't read


def tokens(text):
    return math.ceil(len(text.encode("utf-8")) / BYTES_PER_TOKEN)


def headings(text):
    """(line number, name) of every heading: its text, or "(untitled, after <the heading before it>)"."""
    out, prev = [], None
    for i, line in enumerate(text.split("\n")):
        if line.startswith("#"):
            t = line.lstrip("#").strip()
            out.append((i, t or f"(untitled, after {prev})"))
            prev = t or prev
    return out


def heading_hits(text, heading):
    """The names of the headings that start with `heading`."""
    return [name for _, name in headings(text) if name.startswith(heading)]


def section(text, heading):
    """The text under the one heading that starts with `heading`, to the next heading of any level.

    A list names a heading by its start, so no requirement or test ID in a heading
    lands in a step file, where the coverage checker would count it as placed."""
    lines = text.split("\n")
    hits = [i for i, name in headings(text) if name.startswith(heading)]
    if len(hits) != 1:
        return None
    i = hits[0]
    j = i + 1
    while j < len(lines) and not lines[j].startswith("#"):
        j += 1
    return "\n".join(lines[i:j])


def decisions(index):
    part = index.split("## Decisions since the split\n", 1)[1].split("\n## ", 1)[0]
    out, cur = {}, None
    for line in part.split("\n"):
        m = re.match(r"^- \*\*(.+?)[:,]?\*\*", line)
        if m:
            cur = m.group(1)
            out[cur] = line
        elif cur and line.strip():
            out[cur] += "\n" + line
    return out


def reads(step_text):
    """The (file, kind, name) items of a step's "Reads" list.

    kind is "section" or "decision" for `proofs.md` and `INDEX.md`, "contract" for
    a section of `contracts.md`, "skip" for one it skips, "step" for another
    step's whole file (name None) and "part" for one part of it."""
    part = step_text.split("\n## Reads\n", 1)
    if len(part) < 2:
        return None
    body = part[1].split("\n## ", 1)[0]
    out = []
    for line in body.split("\n"):
        m = ITEM.match(line)
        if m:
            s = SKIP.match(m[3]) if m[1] == "contracts.md" and not m[2] else None
            if s:
                out.append((m[1], "skip", s[1]))
                continue
            out.append((m[1], "decision" if m[2] else "contract" if m[1] == "contracts.md" else "section", m[3]))
            continue
        m = STEP_ITEM.match(line)
        if m:
            out.append((m[1], "part" if m[2] else "step", m[2]))
    return out


def item_text(item, proofs, index, steps_dir, dec):
    """The text a "Reads" item names, or None when it isn't there; "" for a skipped section."""
    file, kind, name = item
    if kind == "skip":
        return ""
    if kind == "decision":
        return dec.get(name)
    if kind == "contract":
        return section((steps_dir.parent / "contracts.md").read_text(encoding="utf-8"), name)
    if kind == "section":
        return section(proofs if file == "proofs.md" else index, name)
    f = steps_dir / file
    if not f.is_file():
        return None
    text = f.read_text(encoding="utf-8")
    return text if kind == "step" else section(text, name)


def item_label(item):
    file, kind, name = item
    if kind in ("step", "part", "contract"):
        return file + (f" › {name}" if name else "")
    return f"{file}{' Decisions' if kind == 'decision' else ''} › {name}"


def measure(root):
    rules = (root / "rules.md").read_text(encoding="utf-8")
    contracts = (root / "contracts.md").read_text(encoding="utf-8")
    proofs = (root / "proofs.md").read_text(encoding="utf-8")
    index = (root / "INDEX.md").read_text(encoding="utf-8")
    dec = decisions(index)
    out, errs = {}, []
    for f in sorted((root / "steps").glob("*.md")):
        t = f.read_text(encoding="utf-8")
        items = reads(t)
        if items is None:
            errs.append(f"{f.name}: no \"## Reads\" section")
            items = []
        named = [x for x in items if x[1] == "contract"]
        skipped = [x for x in items if x[1] == "skip"]
        part = ("contracts.md", tokens(contracts))
        if named or skipped:   # every heading of contracts.md read or skipped, by one item each
            how = {}
            for item in named + skipped:
                hits = heading_hits(contracts, item[2])
                if item[1] == "skip" and len(hits) != 1:
                    errs.append(f"{f.name}: skips {item[2]!r}, which starts {len(hits)} headings of contracts.md, not one")
                for h in hits if len(hits) == 1 else ():
                    if h in how:
                        errs.append(f"{f.name}: names contracts.md's {h!r} twice")
                    how[h] = item[1]
            for _, h in headings(contracts):
                if h not in how:
                    errs.append(f"{f.name}: reads contracts.md in sections, but neither reads nor skips {h!r}; "
                                f"add it to the step's \"Reads\" list in write_reads.py")
        if named:   # only the sections of contracts.md it names
            n = 0
            for item in named:
                body = item_text(item, proofs, index, root / "steps", dec)
                if body is None:
                    errs.append(f"{f.name}: no {item_label(item)!r}")
                    continue
                n += tokens(body)
            part = (f"contracts.md, {len(named)} sections", n)
        parts = [("rules.md", tokens(rules)), part, (f.name, tokens(t))]
        for item in items:
            if item[1] in ("contract", "skip"):
                continue
            if item[0] == f.name:
                errs.append(f"{f.name}: its \"Reads\" list names its own file")
                continue
            body = item_text(item, proofs, index, root / "steps", dec)
            if body is None:
                errs.append(f"{f.name}: no {item_label(item)!r}")
                continue
            parts.append((item_label(item), tokens(body)))
        out[f.name[:2]] = (f.name, parts)
    return out, errs


def before(rev):
    def show(path):
        return subprocess.run(["git", "show", f"{rev}:plans/plan-approved/{path}"], cwd=ROOT,
                              capture_output=True, text=True, check=True).stdout
    names = subprocess.run(["git", "ls-tree", "--full-tree", "--name-only", f"{rev}:plans/plan-approved/steps"], cwd=ROOT,
                           capture_output=True, text=True, check=True).stdout.split()
    index = show("INDEX.md")
    fixed = tokens(show("rules.md")) + tokens(show("contracts.md")) + tokens(show("proofs.md")) \
        + tokens(index.split("## Decisions since the split\n", 1)[1].split("\n## ", 1)[0])
    return {n[:2]: fixed + tokens(show(f"steps/{n}")) for n in names}


def main():
    argv = sys.argv[1:]
    old = before(argv[argv.index("--before") + 1]) if "--before" in argv else None
    only = argv[argv.index("--step") + 1] if "--step" in argv else None
    now, errs = measure(ROOT)
    print(f"Window {WINDOW:,} tokens; budget {SHARE:.0%} = {BUDGET:,}; margin {MARGIN:.0%} = "
          f"{BUDGET - CAP:,} for code, tests and output; reading cap {CAP:,}; tokens = bytes / {BYTES_PER_TOKEN}, rounded up.")
    print()
    if only:
        name, parts = now[only]
        for p, n in parts:
            print(f"{n:7,}  {p}")
        print(f"{sum(n for _, n in parts):7,}  total, cap {CAP:,}")
    else:
        print("| Step | Before | Step file | Reads: proofs, INDEX | Reads: other steps | Total | Of cap | |")
        print("|---|---:|---:|---:|---:|---:|---:|---|")
        for num, (name, parts) in sorted(now.items()):
            total = sum(n for _, n in parts)
            steps_n = sum(n for p, n in parts[3:] if re.match(r"\d{2}-", p))   # another step's file or part
            reads_n = sum(n for _, n in parts[3:]) - steps_n
            b = f"{old[num]:,}" if old and num in old else "new"
            print(f"| {name[:-3]} | {b if old else ''} | {parts[2][1]:,} | {reads_n:,} | {steps_n:,} | {total:,} | "
                  f"{total / CAP:.0%} | {'over' if total > CAP else ''} |")
        over = [num for num, (_, parts) in now.items() if sum(n for _, n in parts) > CAP]
        print()
        print(f"{len(now)} steps, {len(over)} over the cap{': ' + ', '.join(sorted(over)) if over else ''}.")
        if old:
            print(f"Before: {len(old)} steps, {sum(1 for v in old.values() if v > CAP)} over the cap, "
                  f"{sum(1 for v in old.values() if v > BUDGET)} over the whole budget.")
        errs += [f"step {n} is over the cap" for n in over]
    for e in errs:
        print(e)
    sys.exit(1 if errs else 0)


if __name__ == "__main__":
    main()
