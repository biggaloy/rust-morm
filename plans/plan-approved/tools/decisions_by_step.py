#!/usr/bin/env python3
"""Shows, step by step, that every INDEX Decision binding a step reaches it.

  decisions_by_step.py      writes decisions_by_step.md; exit 1 on a gap

A Decision binds a step when it names the step ("step 14", "steps 13 and 56";
a step split since names its sub-steps too) or names a requirement or test
obligation the step holds. `rules.md` ("Changing the plan") has every approved
change edited into the step file it affects, in the same PR, with its IDs in
the manifest, and every review checks each changed ID against a Decisions entry.
So a Decision reaches a step either through that step's text or through its
"Reads" list. This script checks it two ways:

1. Every code span (`...`) of a Decision binding a step is in the plan text
   (any step file, `contracts.md` or `rules.md`), unless SPANS below says why
   it needn't be: a commit, a review file, a spelling a later decision replaced,
   or a record of how something was tested. A span in neither is a gap.
2. A Decision that names no step and no ID is placed by hand in UNNAMED, with
   the step text that holds it, or the step whose "Reads" list names it.

Decisions a step's "Reads" list names are marked "read"; the rest "in text".
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from budget import decisions, reads  # noqa: E402

# Old step -> the sub-steps its requirements went to, so a Decision naming the
# old number reaches every part.
SPLIT = {"14": ["61", "62"], "20": ["63", "64"], "41": ["65"], "59": ["66"], "50": ["67", "68"]}

HASH = re.compile(r"^[0-9a-f]{7,40}$")
SPANS = {   # spans of Decisions that aren't in the plan text, and why that's right
    "crates-io": "read: step 50 lists the Decisions that hold it",
    "CARGO_REGISTRY_TOKEN": "read: step 50 lists the Decisions that hold it",
    "v*": "read: step 50 lists the Decisions that hold it",
    "contents: write": "read: step 50 lists the Decision that holds it; step 01 built it",
    "github-release": "read: step 50 lists the Decision that holds it; step 01 built it",
    "Decoders<M>": "in `contracts.md` as `Decoders<M: Model>`",
    "migrate --fast": "in the step text as `--fast` on `migrate`",
    "docker logs": "a record of the PR body's PgBouncer line (CJ5)",
    "AsyncFnOnce + Clone": "in step 20 as `AsyncFnOnce(&Tx) -> Result<T> + Clone`",
    "db.transaction(f).retry(n)": "the shape DA replaced",
    "42P18": "a record of the first design's failure, which DH2 replaced",
    "Type::UNKNOWN": "the first design, which DH2 replaced",
    "UNKNOWN": "the first design, which DH2 replaced",
    "unnest($1)": "DG3's untyped lists, which DH2 replaced",
    "array_length($1, 1)": "DG3's untyped lists, which DH2 replaced",
    "{M::F.field}": "in the step text as `${v: M::F.field}`",
    "${v: RustType}": "in the step text as `${v: T}`",
    "1.22.x": "a record of the apt version the fallback named, which DL1 ended",
    "ALTER PROCEDURE ... SECURITY <current>": "the step text writes the no-op `ALTER` in its own words (R-1039)",
    "ALTER FUNCTION ... COST <same>": "the step text writes the no-op `ALTER` in its own words (R-1039)",
    "_morm_retired_<label>": "replaced by `_morm_retired_<random>_<label>` (R-0995)",
    "U&''": "a record of the escaped pragma forms; the step refuses them by its own rule",
    "E''": "a record of the escaped pragma forms; the step refuses them by its own rule",
    "READ_AS_TEXT": "replaced by `READ_AS` in the same Decision",
    "test-hooks": "removed by the tenth review's fix; T-0314 uses `stale_cooldown = \"1s\"`",
    "stale_cooldown = \"off\"": "refused: step 14's settings list `\"off\"` among the refused values",
    "crates/morm-core/morm.example.toml": "replaced by a real `morm.toml` (\"The settings file is a real `morm.toml`\")",
    "morm.example.toml": "replaced by a real `morm.toml` in the same Decision",
    "cargo build -p app": "in step 42 as `cargo build -p <app>`",
    "MORM_DB_<FIELD>": "in step 10 as each field's own variable, such as `MORM_DB_HOST`",
    "\"primary\"": "in step 10's `target_session_attrs` line",
    "servers = \"auto\" | \"one\" | \"several\"": "in step 10 and step 14 (R-1289) as separate values",
    "Tx::transaction": "in `contracts.md` as `impl Tx`'s `transaction`",
    "2 x max": "in step 14 as `2 × max`",
    "4 x max + 4": "in step 20 as `4 × max + 4`",
    "zh_TW": "a record of the name test the next Decision removed",
    "LATIN2": "a record of the name test this Decision removed",
    "pg_upgrade": "a record of the probe; the rule is in R-0981's text",
    "VACUUM FREEZE": "a record of the probe; the rule is in R-0981's text",
    "FREEZE": "a record of the probe; the rule is in R-0981's text",
    "COMMENT ... IS NULL": "in step 14 as `COMMENT ON SCHEMA _morm IS NULL`",
    "FL2_OFF=1": "a model switch, a record",
    "FO_OFF=1": "a model switch, a record",
    "changed()": "in step 14 as `changed`",
    "probes/xmin_probe10.sh": "a probe, a record",
    "model/xid.rs": "the kept model, a record",
    "plans/models/step-55/": "the kept model, a record",
    "actionlint": "moved to later work by the same Decision",
    "coordinator-briefs.md": "the review process binds reviews and the coordinator, not a step's build",
    "archive.ubuntu.com": "a record of where the pooler install failed",
}
UNNAMED = {   # Decisions naming no step and no ID: where each is held
    "`morm-core` added": "`contracts.md` lists `morm-core` and what it holds; step 01 built the crate",
    "Crate names reserved": "step 50's text says the names are reserved at `0.0.0`",
    "Repo settings": "read by step 50 (publishing runs under the `crates-io` environment); step 01 is done",
    "Rust data hooks run from `morm-mgr`": "step 41's text (`--hooks ./morm-mgr`) and steps 28 and 42",
    "`db.upsert_many` named": "step 19's R-0947",
    "`morm::pg_outbox!()` given its own requirement": "step 27's R-0511",
    "Doctor, `lint` and `import` rules gathered": "the moved sentences are in steps 31, 43 and 44",
    "Empty CI suites get test obligations": "the test obligations it added, in their steps",
    "Release tags are limited": "read by step 50; step 01 built the release workflow",
    "Managed enums get full management": "steps 51 to 60's text",
    "Managed enums take new steps": "steps 51 to 60's text; `Error::SchemaChanged` in `contracts.md`",
    "Fallback variants have no label": "step 56's text (\"This variant has no label\")",
    "`import` never writes `TextEnum`": "step 44's text",
    "Changing a domain or composite": "step 57's text",
    "Reviews trace plan changes": "`rules.md`'s review rule",
    "Managed functions are proven by a real call": "steps 38 and 59's text",
    "Function paths are proven statically where it matters": "step 59's text",
    "`plpgsql_check` closing rules": "step 59's text (`morm_plpgsql_check`)",
    "Answering decisions at `migrate` and `rollback`": "steps 32 and 33's text (`--decide`, `_morm.decisions`)",
    "Built-ins that run query text count as code": "step 59's text (`query_to_xml`)",
    "A type change never breaks a running app": "steps 05, 13 and 41's text",
    "The settings file is a real `morm.toml`, not a template": "step 10's text (`crates/morm-core/morm.toml`)",
    "`sslmode` defaults to `require` (EQ1)": "step 10's text",
    "`morm-admin` always carries TLS": "steps 10 and 42's text",
    "The `<n>`-returns case, probed (2026-12-02)": "a probe's record; the rule is in step 14's R-0981",
    "The fortieth review's fix (2026-12-04)": "records only (FR1, FR2 in `proofs-history.md`)",
    "The forty-first review's nits (2026-12-04)": "records only (nits)",
    "A cutover gives way to live transactions": "step 39's text (R-1072)",
    "Repo tooling moved to later work": "`later-defo-build.plan`; nothing for a step to build",
    "Pinned commands and the failure-hiding check": "step 01's text; step 01 is done",
    "`TextEnum` labels keep the Rust spelling": "step 56's text",
}


def main():
    man = json.loads((ROOT / "tools/manifest.json").read_text(encoding="utf-8"))
    files = sorted((ROOT / "steps").glob("*.md"))
    steps = {f.name[:2]: f.read_text(encoding="utf-8") for f in files}
    title = {f.name[:2]: re.match(r"# Step \d+: (.+)", steps[f.name[:2]]).group(1) for f in files}
    by_name = {f.name[3:-3]: f.name[:2] for f in files}
    idstep = {x["id"]: by_name.get(x["step"]) for x in man["reqs"] + man["tests"]}
    plan = "\n".join(steps.values()) + (ROOT / "contracts.md").read_text(encoding="utf-8") \
        + (ROOT / "rules.md").read_text(encoding="utf-8")
    dec = decisions((ROOT / "INDEX.md").read_text(encoding="utf-8"))
    listed = {n: {name for _, kind, name in (reads(t) or []) if kind == "decision"} for n, t in steps.items()}
    gaps, per = [], {n: [] for n in steps}
    for name, text in dec.items():
        named = set()
        for x in re.findall(r"\b[RT]-\d{4}\b", text):
            if idstep.get(x):
                named.add(idstep[x])
        for m in re.finditer(r"\b[Ss]teps? ((?:\d{2}(?:,? (?:and |or |to )?)?)+)", text):
            for n in re.findall(r"\d{2}", m.group(1)):
                named.update([n] + SPLIT.get(n, []))
        named &= set(steps)
        spans = set(re.findall(r"`([^`\n]+)`", text))
        missing = [s for s in spans if s not in plan and not HASH.match(s) and not s.startswith("reviews/")]
        for s in missing:
            if not SPANS.get(s):
                gaps.append(f"{name}: `{s}` is in no step file, `contracts.md` or `rules.md`")
        if not named:
            if name not in UNNAMED:
                gaps.append(f"{name}: names no step and no ID, and isn't placed in UNNAMED")
            for n in sorted(steps):
                if name in listed[n]:
                    per[n].append(f"- read: {name} (names no step; {UNNAMED[name]})")
            continue
        for n in sorted(named | {k for k in steps if name in listed[k]}):
            ids = sorted(x for x in set(re.findall(r"\b[RT]-\d{4}\b", text)) if idstep.get(x) == n)
            how = "read" if name in listed[n] else "in text"
            note = f"IDs here: {', '.join(ids)}" if ids else "names the step"
            per[n].append(f"- {how}: {name} ({note})")
    out = ["# INDEX Decisions, step by step", "",
           "Made by `tools/decisions_by_step.py`, which says how it checks. For each step: every Decision that "
           "names it or one of its IDs, and whether the step reads it through its \"Reads\" list (\"read\") or "
           "holds it in its own text (\"in text\"). Decisions that name no step or ID are placed at the end.", ""]
    for n in sorted(steps):
        rows = per[n]
        r = sum(1 for x in rows if x.startswith("- read"))
        out += [f"## Step {n}: {title[n]}", "",
                f"{len(rows)} Decisions; {r} read, {len(rows) - r} in text.", ""] + rows + [""]
    out += ["## Decisions that name no step and no ID", ""]
    out += [f"- {k}: {v}" for k, v in UNNAMED.items()] + [""]
    out += ["## Code spans in no step file, and why", ""]
    out += [f"- `{k}`: {v}" for k, v in SPANS.items()] + [""]
    for n, names in listed.items():
        for name in names - set(dec):
            gaps.append(f"step {n} reads Decision {name!r}, which isn't in INDEX")
    (ROOT / "tools/decisions_by_step.md").write_text("\n".join(out), encoding="utf-8")
    for g in gaps:
        print(g)
    print(f"{len(dec)} Decisions, {sum(len(v) for v in per.values())} step bindings, {len(gaps)} gaps")
    sys.exit(1 if gaps else 0)


if __name__ == "__main__":
    main()
