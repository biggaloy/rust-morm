#!/usr/bin/env python3
"""One-time: splits the steps whose reading set is over the context budget.

  split_steps.py

Run once, on the files as they were before it. For each step in SPLITS, the
requirements and test obligations named for a new sub-step move there, word for
word, under the same subsection headings and table headers they had; the rest
stay. Each sub-step gets its own header, goal, deliverables, check and scope,
written below. The first part keeps the old number, so its file and every ID
left in it keep their names; the parts that follow it take new numbers, each
depending on the one before, and every step that depended on the old number
now depends on the last part, so nothing starts before the whole of the old
step is done. Step 50's release comes last, so its parts run before it instead.

It updates `tools/manifest.json` (each moved ID's step, and each step's frame),
`coverage.md` (each moved ID's step), every step file's "Depends on" and "Can
run beside" lines, and INDEX's step table and order.
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFINED = re.compile(r"^(?:- )?\*\*([RT]-\d{4})\*\*|^\| ([RT]-\d{4}) \|")

S14_CONTEXT_NOTE = (
    "Owned by the parts of step 14 before this one, and quoted so this step needs no other file. "
    "Nothing here needs a test in this step.")

SPLITS = {
    "14": {
        "last": "62",
        "parts": [
            {
                "num": "14", "slug": "statements", "title": "Statement caches and fragments",
                "note": "Steps 61 and 62 were split from this step for the context budget; a mention of step 14 in another step's text means steps 14, 61 and 62 together.",
                "goal": "The two bounded caches, shape tracking, `query_typed` fallback, fragment renumbering "
                        "and the error mapping every query uses.",
                "deliverables": [
                    "`statement_cache`, `shape_cache`, prepare on second use, built-SQL map, each parameter's "
                    "carrier and `($n::cast)`, the scanner's casts in fragments, `$n` renumbering, `.tag()` "
                    "text, typed error mapping, with an online swap's shadow unique index mapped to its field",
                ],
                "check": "A load test with random and repeated shapes shows fixed statements staying cached.",
                "out": [
                    "The query APIs that use the caches (steps 15, 17)",
                    "`0A000` and stale type handling, the decoder choice per statement, and the stale-session "
                    "machine (step 61)",
                    "The stale-session settings and the stale-statement and stale-session tests (step 62)",
                    "The stale-session machine's rows inside a transaction, B and D, and its randomised "
                    "simulation (step 20 and the steps split from it, 63 and 64)",
                ],
            },
            {
                "num": "61", "slug": "stale-machine", "title": "The stale-session machine",
                "ids": ["R-0764", "R-1104", "R-1245", "R-1270", "R-0718", "R-0981", "R-0982", "R-0983",
                        "R-1246", "R-1289", "T-0222"],
                "goal": "Recovery from stale statements and stale sessions outside a transaction, built as one "
                        "pure state machine.",
                "deliverables": [
                    "`0A000` and stale type handling, and the decoder choice per statement",
                    "The stale-session machine as one pure module: its state, the signals, rows A and C outside "
                    "a transaction, the gate and the events, wired into the query path step 14 built",
                    "The `servers` pool setting",
                ],
                "check": "A change to a table's result type or an enum type swap recovers outside a "
                         "transaction, straight to Postgres and behind PgBouncer.",
                "out": [
                    "The stale-session settings, and the stale-statement and stale-session test obligations "
                    "(step 62)",
                    "The machine's rows inside a transaction, B and D, and its randomised simulation (step 20 "
                    "and the steps split from it, 63 and 64)",
                ],
                "note": "Split from step 14 for the context budget; a mention of step 14 in another step's "
                        "text means steps 14, 61 and 62 together. R-1245's text names two of step 62's test "
                        "obligations, which that step writes.",
            },
            {
                "num": "62", "slug": "stale-tests", "title": "Stale-session settings and tests",
                "ids": ["R-1262", "T-0151", "T-0152", "T-0153", "T-0306", "T-0311", "T-0314", "T-0317",
                        "T-0318", "T-0329"],
                "goal": "The stale-session machine's settings, and its test obligations against real "
                        "Postgres and PgBouncer and as a unit.",
                "deliverables": [
                    "The four stale-session settings in `[pool]` and `[pools.<name>]`, with their bounds",
                    "Every test obligation below, against the machine step 61 built",
                ],
                "check": "Every test obligation below passes on Postgres 15–18 and in the `pooler` job, each "
                         "tagged, and a pool started with a setting out of its bounds stops with "
                         "`Error::Config`.",
                "out": [
                    "The machine itself (step 61)",
                    "The machine's rows inside a transaction (steps 20, 63 and 64)",
                ],
                "note": "Split from step 14 for the context budget; the requirements these tests name are "
                        "built by step 61, whose code this step tests.",
            },
        ],
    },
    "20": {
        "last": "64",
        "parts": [
            {
                "num": "20", "slug": "transactions", "title": "Transactions",
                "note": "Steps 63 and 64 were split from this step for the context budget; a mention of step 20 in another step's text means steps 20, 63 and 64 together.",
                "goal": "Transactions whose commit is confirmed, never assumed.",
                "deliverables": [
                    "`db.transaction`, `tx` with `db`'s query calls, savepoints through `tx.transaction`, "
                    "`.isolation` and `.retry(n)` on `db` only, per-transaction settings, immediate settings on "
                    "`tx`, `tx.set_local`, `tx.get_for_update`, confirmed commit, `TransactionAborted`, "
                    "`CommitUnknown`, pipelining on `tx`",
                    "`.retry(n)` retrying `Error::SchemaChanged`, and a hot standby's recovery conflict inside a "
                    "transaction",
                ],
                "check": "A swallowed error can never report a commit, a lost connection during `COMMIT` "
                         "returns `CommitUnknown`, and a deadlock retried with `.retry(3)` succeeds with fresh "
                         "rows.",
                "out": [
                    "Lock helpers (step 22)",
                    "The stale-session machine's rows inside a transaction, B and D, and what the machine "
                    "guarantees (step 63)",
                    "Its randomised simulation (step 64)",
                ],
            },
            {
                "num": "63", "slug": "stale-in-tx", "title": "Stale state inside a transaction",
                "ids": ["R-0984", "R-1271", "T-0312"],
                "goal": "The stale-session machine's rows inside a transaction, and the bounds the machine "
                        "keeps per pool.",
                "deliverables": [
                    "The stale-session machine's rows inside a transaction, B and D, in step 14's module "
                    "(built by step 61)",
                    "What the machine guarantees per pool, as R-1271 states it",
                ],
                "check": "A stale statement or session met inside a transaction fails the whole transaction "
                         "with `Error::SchemaChanged`, and `.retry(n)` runs it again on fresh state, straight to "
                         "Postgres and behind PgBouncer.",
                "out": [
                    "The randomised simulation (step 64)",
                ],
                "note": "Split from step 20 for the context budget; a mention of step 20 in another step's "
                        "text means steps 20, 63 and 64 together.",
            },
            {
                "num": "64", "slug": "stale-simulation", "title": "The stale-session simulation",
                "ids": ["T-0319"],
                "goal": "The randomised simulation of the stale-session machine.",
                "deliverables": [
                    "The simulation T-0319 describes, with `proptest` as a dev-dependency of `morm`, driving "
                    "the module that ships",
                ],
                "check": "The simulation passes at the CI case count, and each fault switch it names is "
                         "caught.",
                "out": [
                    "Changes to the machine itself (steps 61 and 63), unless the simulation finds the plan "
                    "wrong, which stops for the owner",
                ],
                "note": "Split from step 20 for the context budget; the requirements this test names are "
                        "built by steps 20, 61 and 63, whose code it drives.",
            },
        ],
    },
    "41": {
        "last": "65",
        "parts": [
            {
                "num": "41", "slug": "rolling", "title": "Rolling deploys",
                "note": "Step 65 was split from this step for the context budget, and holds all but three of its test obligations; a mention of step 41 in another step's text means steps 41 and 65 together.",
                "keep_context": True,
                "out": ["New features", "Its test obligations (step 65), apart from the three below"],
            },
            {
                "num": "65", "slug": "rolling-tests", "title": "Rolling deploys: tests",
                "ids": ["T-0220", "T-0221", "T-0224", "T-0225", "T-0226", "T-0227", "T-0228", "T-0229",
                        "T-0268", "T-0271", "T-0272", "T-0273", "T-0293", "T-0297", "T-0313"],
                "goal": "The test obligations of step 41's rolling deploys, narrowings and startup check, on "
                        "Postgres 15–18.",
                "deliverables": [
                    "Every test obligation below, against the code step 41 built",
                ],
                "check": "Every test obligation below passes on Postgres 15–18, and in the `pooler` job where "
                         "it says so, each tagged.",
                "out": [
                    "The features themselves (step 41)",
                ],
                "keep_context": True,
                "note": "Split from step 41 for the context budget; the requirements these tests name are "
                        "built by step 41, whose code this step tests. A mention of step 41 in another step's "
                        "text means steps 41 and 65 together.",
            },
        ],
    },
    "59": {
        "last": "66",
        "parts": [
            {
                "num": "59", "slug": "enum-stale", "title": "Managed enums: stale functions and standbys",
                "note": "Step 66 was split from this step for the context budget, and holds its test obligations; a mention of step 59 in another step's text means steps 59 and 66 together.",
                "keep_context": True,
                "edit": [("tests in the `standby` job step 12 adds, ", "")],
                "out": [
                    "Dependents the catalog shows (step 53)",
                    "The online form (step 52), which runs this refresh at cutover",
                    "Changing a composite type (step 57) and carrying its dependents (step 37)",
                    "Changing a column's type and carrying what depends on it (steps 37 and 39)",
                    "Its test obligations, including the tests in the `standby` job step 12 adds (step 66)",
                ],
            },
            {
                "num": "66", "slug": "enum-stale-tests", "title": "Stale functions and standbys: tests",
                "ids": ["T-0168", "T-0171", "T-0172", "T-0184", "T-0192", "T-0193", "T-0198", "T-0199",
                        "T-0200", "T-0201", "T-0202", "T-0203", "T-0204", "T-0205", "T-0206", "T-0207",
                        "T-0208", "T-0214", "T-0215", "T-0216", "T-0218", "T-0219", "T-0310", "T-0316"],
                "goal": "The test obligations of step 59's walk, refresh, real call, `plpgsql_check` and "
                        "recovery behind PgBouncer and on a standby.",
                "deliverables": [
                    "Every test obligation below, against the code step 59 built, including the tests in "
                    "the `standby` job step 12 adds and in the `no-plpgsql-check` job",
                ],
                "check": "Every test obligation below passes on Postgres 15–18, and in the `pooler`, "
                         "`standby` and `no-plpgsql-check` jobs where it says so, each tagged.",
                "out": [
                    "The features themselves (step 59)",
                ],
                "keep_context": True,
                "note": "Split from step 59 for the context budget; the requirements these tests name are "
                        "built by step 59, whose code this step tests. A mention of step 59 in another step's "
                        "text means steps 59 and 66 together.",
            },
        ],
    },
    "50": {
        "first": "67",
        "parts": [
            {
                "num": "67", "slug": "readme-start", "title": "README: the guide, its tables and the settings notices",
                "until": "R-1288",
                "goal": "The first part of the README: what morm is, the quick start, every table, and the "
                        "notices beside the settings and `pooler`.",
                "deliverables": [
                    "The README from its opening to the notices beside the pool settings, with every table",
                    "CI check comparing the Extra calls table with the public API",
                ],
                "check": "The README part this step writes reads on its own, and the Extra calls check passes.",
                "out": [
                    "The notices from `read_only` and host lists on (steps 68 and 50)",
                ],
                "note": "Split from step 50 for the context budget; steps 67, 68 and 50 write one README in "
                        "that order, and a mention of step 50 in another step's text means all three.",
            },
            {
                "num": "68", "slug": "readme-notices", "title": "README: notices on sessions, SQL, transactions and enums",
                "until": "R-1085",
                "goal": "The README's notices from `read_only` and host lists to the managed function rows.",
                "deliverables": [
                    "The README's notices from `read_only`, host lists and `servers` to the managed function "
                    "rows, each beside what it explains",
                ],
                "check": "Each notice below is in the README beside what it explains, and every example in it "
                         "compiles and runs.",
                "out": [
                    "The README's earlier parts (step 67) and its later notices and the release (step 50)",
                ],
                "note": "Split from step 50 for the context budget; steps 67, 68 and 50 write one README in "
                        "that order.",
            },
            {
                "num": "50", "slug": "readme-release", "title": "README notices on migrations, and 0.1.0",
                "note": "Steps 67 and 68 were split from this step for the context budget, and write the README's earlier parts before it; a mention of step 50 in another step's text means steps 67, 68 and 50 together.",
                "goal": "The README's last notices, then the release.",
                "deliverables": [
                    "The README's notices from the managed function rows to the end",
                    "Every doc example compiled and run",
                    "`--code` coverage clean",
                    "A check that no `unimplemented!` from step 03 remains",
                    "`0.1.0` published, after the owner says so",
                ],
                "check": "A new project built only from the README works, `check_coverage.py --code` passes "
                         "for every step, and CI is green on `main`.",
                "out": [
                    "Features in `later-defo-build.plan`",
                    "The README's earlier parts (steps 67 and 68)",
                ],
            },
        ],
    },
}


def parse_step(t):
    head, rest = t.split("\n## Requirements\n", 1)
    reqs, tests = rest.split("\n## Test obligations\n", 1)
    return head, reqs, tests


def sections(head):
    """The header's parts: the opening (title, bullets, reading line) and each ## section by name."""
    parts = re.split(r"\n(?=## )", head)
    out = {"_open": parts[0]}
    for p in parts[1:]:
        name = p.split("\n", 1)[0][3:].strip()
        out[name] = p
    return out


def segments(sec, items):
    """Cut a requirements section into frame text and blocks, in order."""
    s = "\n" + sec + "\n"
    found = []
    for it in items:
        k = s.find("\n" + it["block"] + "\n")
        if k < 0:
            raise SystemExit(f"{it['id']}: block not found")
        found.append((k + 1, k + 1 + len(it["block"]), it["id"]))
    found.sort()
    segs, at = [], 0
    for a, b, i in found:
        segs.append(("frame", s[at:a]))
        segs.append((i, s[a:b]))
        at = b
    segs.append(("frame", s[at:]))
    return segs


def build_reqs(segs, keep):
    # a kept block becomes one placeholder line; a dropped one goes with one of the
    # two line breaks around it, as the coverage checker takes it out
    parts, blocks = [], {}
    for kind, text in segs:
        if kind == "frame":
            parts.append(text)
        elif kind in keep:
            parts.append("\x00" + kind)
            blocks[kind] = text
        else:
            parts.append("\x01")
    joined = "".join(parts)
    while "\n\x01\n" in joined:
        joined = joined.replace("\n\x01\n", "\n")
    lines = joined.split("\n")
    # drop headings with no block before the next heading
    out = []
    for i, line in enumerate(lines):
        if line.startswith("#"):
            j = i + 1
            while j < len(lines) and not lines[j].startswith("#") and not lines[j].startswith("\x00"):
                j += 1
            if j >= len(lines) or lines[j].startswith("#"):
                continue
        out.append(line)
    # drop table headers whose table lost every row
    res, i = [], 0
    while i < len(out):
        if out[i].startswith("|") or (out[i].startswith("\x00") and blocks[out[i][1:]].startswith("|")):
            j = i
            while j < len(out) and (out[j].startswith("|") or (out[j].startswith("\x00") and blocks[out[j][1:]].startswith("|"))):
                j += 1
            group = out[i:j]
            if any(x.startswith("\x00") for x in group):
                res += group
            i = j
        else:
            res.append(out[i])
            i += 1
    text = "\n".join(blocks[x[1:]] if x.startswith("\x00") else x for x in res)
    text = re.sub(r"\n{3,}", "\n\n", text).strip("\n")
    return text


def build_tests(tests, keep):
    lines = tests.strip("\n").split("\n")
    rows = [x for x in lines if DEFINED.match(x) and (DEFINED.match(x).group(2) in keep)]
    if not rows:
        return "None beyond one tagged test per requirement."
    hdr = [x for x in lines if x.startswith("|") and not DEFINED.match(x)]
    return "\n".join(hdr + rows)


def frame_of(reqs_text, items):
    sec = "\n" + reqs_text + "\n"
    for it in items:
        sec = sec.replace("\n" + it["block"] + "\n", "\n", 1)
    return sorted(x for x in sec.splitlines() if x.strip())


def bullets(xs):
    return "\n".join(f"- {x}" for x in xs)


def main():
    man = json.loads((ROOT / "tools/manifest.json").read_text(encoding="utf-8"))
    files = {f.name[:2]: f for f in (ROOT / "steps").glob("*.md")}
    newdeps = {}      # step -> its new "Depends on" list
    beside_add = {}   # old step -> new numbers to add wherever it's listed as runnable beside
    index_rows = {}   # new step -> (title, slug, phase)
    for old, spec in SPLITS.items():
        f = files[old]
        t = f.read_text(encoding="utf-8")
        head, reqs, tests = parse_step(t)
        sec = sections(head)
        oslug = f.name[3:-3]
        items = [x for x in man["reqs"] if x["step"] == oslug]
        tests_items = [x for x in man["tests"] if x["step"] == oslug]
        segs = segments(reqs, items)
        order = [i for k, i in [(k, k) for k, _ in segs] if k != "frame"]
        parts = spec["parts"]
        # decide which IDs go where
        taken = set()
        for p in parts:
            if "ids" in p:
                p["_ids"] = set(p["ids"])
            elif "until" in p:
                ids_in_order = [i for i in order if i not in taken]
                stop = ids_in_order.index(p["until"])
                p["_ids"] = set(ids_in_order[:stop])
            else:
                continue
            taken |= p["_ids"]
        for p in parts:
            if "_ids" not in p:
                p["_ids"] = ({x["id"] for x in items} | {x["id"] for x in tests_items}) - taken
        opening = sec["_open"]
        deps_line = re.search(r"^- \*\*Depends on:\*\* (.*)$", opening, re.M).group(1)
        beside_line = re.search(r"^- \*\*Can run beside:\*\* (.*)$", opening, re.M).group(1)
        crates_line = re.search(r"^- \*\*Crates:\*\* (.*)$", opening, re.M).group(1)
        approval = re.search(r"^- \*\*PR approval:\*\* (.*)$", opening, re.M).group(1)
        phase = re.search(r"^- \*\*Phase:\*\* (.*)$", opening, re.M).group(1)
        read_line = [x for x in opening.split("\n") if x.startswith("Read `")][0]
        nums = [p["num"] for p in parts]
        beside_add[old] = [n for n in nums if n != old]
        for k, p in enumerate(parts):
            n = p["num"]
            deps = deps_line if k == 0 else nums[k - 1]
            newdeps[n] = deps
            title = p["title"]
            op = (f"# Step {n}: {title}\n\n- **Phase:** {phase}\n- **Depends on:** {deps}\n"
                  f"- **Can run beside:** {beside_line}\n- **Crates:** {crates_line}\n"
                  f"- **PR approval:** {approval}\n\n{read_line}\n")
            if p.get("note"):
                op += f"\n{p['note']}\n"
            body = []
            for name in ("Goal", "Deliverables", "End-to-end check"):
                if name == "Goal" and "goal" in p:
                    body.append(f"## Goal\n\n{p['goal']}\n")
                elif name == "Deliverables" and "deliverables" in p:
                    body.append(f"## Deliverables\n\n{bullets(p['deliverables'])}\n")
                elif name == "End-to-end check" and "check" in p:
                    body.append(f"## End-to-end check\n\n{p['check']}\n")
                else:
                    body.append(sec[name].rstrip("\n") + "\n")
            if "Context from other steps" in sec and (p.get("keep_context") or n == old):
                body.append(sec["Context from other steps"].rstrip("\n") + "\n")
            for a, b in p.get("edit", []):
                if not any(a in x for x in body):
                    raise SystemExit(f"step {n}: no {a!r} to edit")
                body = [x.replace(a, b) for x in body]
            if "out" in p:
                body.append(f"## Out of scope\n\n{bullets(p['out'])}\n")
            else:
                body.append(sec["Out of scope"].rstrip("\n") + "\n")
            rq = build_reqs(segs, p["_ids"])
            ts = build_tests(tests, p["_ids"])
            text = op + "\n" + "\n".join(body) + "\n## Requirements\n\n" + rq + "\n\n## Test obligations\n\n" + ts + "\n"
            text = re.sub(r"\n{3,}", "\n\n", text)
            slug = p["slug"]
            path = ROOT / "steps" / f"{n}-{slug}.md"
            if n != old and path.exists():
                raise SystemExit(f"{path.name} exists")
            if n == old and slug != oslug:
                raise SystemExit("the old number keeps its slug")
            path.write_text(text, encoding="utf-8")
            if n != old:
                for x in man["reqs"] + man["tests"]:
                    if x["id"] in p["_ids"]:
                        x["step"] = slug
                index_rows[n] = (title, slug, phase)
            mine = [x for x in man["reqs"] if x["id"] in p["_ids"]]
            man["frame"][slug] = frame_of(text.split("## Requirements\n", 1)[1].split("## Test obligations\n", 1)[0], mine)
        if spec.get("last"):
            for g, ff in files.items():
                if g in SPLITS and g == old:
                    continue
                tt = ff.read_text(encoding="utf-8")
                m = re.search(r"^- \*\*Depends on:\*\* (.*)$", tt, re.M)
                ds = [d.strip() for d in m.group(1).split(",")]
                if old in ds and g not in nums:
                    ds = [spec["last"] if d == old else d for d in ds]
                    tt = tt.replace(m.group(0), f"- **Depends on:** {', '.join(ds)}", 1)
                    ff.write_text(tt, encoding="utf-8")
                    newdeps[g] = ", ".join(ds)
    # "Can run beside": wherever an old step is listed, its parts are too
    for ff in sorted((ROOT / "steps").glob("*.md")):
        tt = ff.read_text(encoding="utf-8")
        m = re.search(r"^- \*\*Can run beside:\*\* (.*)$", tt, re.M)
        if m.group(1) == "nothing":
            continue
        xs = [d.strip() for d in m.group(1).split(",")]
        add = [y for x in xs for y in beside_add.get(x, [])]
        mine = ff.name[:2]
        grp = next((v + [k] for k, v in beside_add.items() if mine == k or mine in v), [])
        ys = sorted(set(xs + add) - set(grp) - {mine}, key=int)
        if ys != xs:
            tt = tt.replace(m.group(0), f"- **Can run beside:** {', '.join(ys) if ys else 'nothing'}", 1)
            ff.write_text(tt, encoding="utf-8")
    (ROOT / "tools/manifest.json").write_text(json.dumps(man, indent=0) + "\n", encoding="utf-8")
    # coverage.md: each moved ID's step number
    files = {f.name[3:-3]: f.name[:2] for f in (ROOT / "steps").glob("*.md")}
    where = {x["id"]: files.get(x["step"], x["step"]) for x in man["reqs"] + man["tests"]}
    cov = (ROOT / "coverage.md").read_text(encoding="utf-8")
    cov = re.sub(r"^\| ([RT]-\d{4}) \| (\w+) \| ([^|]+?) \|",
                 lambda m: f"| {m[1]} | {m[2]} | {where[m[1]]} |", cov, flags=re.M)
    (ROOT / "coverage.md").write_text(cov, encoding="utf-8")
    # INDEX: rows and order
    idx = (ROOT / "INDEX.md").read_text(encoding="utf-8")
    for n, deps in newdeps.items():
        idx = re.sub(rf"^(\| {n} \| .*? \| .*? \| )(.*?)( \| \S+ \|)$", lambda m: m[1] + deps + m[3], idx, flags=re.M)
    rows = idx.split("\n")
    last = max(i for i, x in enumerate(rows) if re.match(r"^\| \d\d \|", x))
    for n in sorted(index_rows, key=int):
        title, slug, phase = index_rows[n]
        rows.insert(last + 1, f"| {n} | [{title}](steps/{n}-{slug}.md) | {phase} | {newdeps[n]} | todo |")
        last += 1
    idx = "\n".join(rows)
    # titles of the old numbers that changed
    for old, spec in SPLITS.items():
        for p in spec["parts"]:
            if p["num"] == old:
                idx = re.sub(rf"^(\| {old} \| \[)[^\]]*(\]\(steps/{old}-)", lambda m: m[1] + p["title"] + m[2], idx, flags=re.M)
    deps = {m[1]: [] if m[2] == "none" else [x.strip() for x in m[2].split(",")]
            for m in re.finditer(r"^\| (\d\d) \| .*? \| .*? \| (.*?) \| \S+ \|$", idx, re.M)}
    lvl = {}

    def level(n):
        if n not in lvl:
            lvl[n] = 1 + max((level(d) for d in deps[n]), default=0)
        return lvl[n]
    waves = {}
    for n in deps:
        waves.setdefault(level(n), []).append(n)
    order = "\n".join(f"{k}. {', '.join(sorted(waves[k], key=int))}" for k in sorted(waves))
    idx = re.sub(r"(## Order\n\n[^\n]*\n\n)(?:\d+\. [^\n]*\n)+", lambda m: m[1] + order + "\n", idx, count=1)
    (ROOT / "INDEX.md").write_text(idx, encoding="utf-8")


if __name__ == "__main__":
    main()
