#!/usr/bin/env python3
"""Shows, step by step, that every INDEX Decision binding a step reaches it.

  decisions_by_step.py      writes decisions_by_step.md; exit 1 on a gap

A Decision binds a step when it names the step ("step 14", "steps 13 and 56")
or names a requirement or test obligation the step holds. `rules.md`
("Changing the plan") has every approved change edited into the step file it
affects, in the same PR, with its IDs in the manifest, and every review checks
each changed ID against a Decisions entry. So a Decision reaches a step either
through that step's text or through its "Reads" list. A step's reading set is
what `budget.py` measures: `rules.md`, `contracts.md` (or only the sections
of it the step's "Reads" list names, where it names any), its step file and the
sections and other steps' files (or parts) its "Reads" list names. This script
checks, step by step:

1. A Decision the step's "Reads" list names is "read"; nothing more to check.
2. Otherwise ("in text") each code span (`...`) of the Decision must be in the
   step's own reading set; or in the reading set of another step the same
   Decision binds, since one Decision often binds several steps for different
   parts of it, and each such span is listed under the step with the steps
   that hold it; or SPANS or ELSEWHERE below says why it needn't be in any (a
   commit, a review file, a spelling a later decision replaced, a record of how
   something was tested or built). A span in none of these is a gap.
3. A step bound by a Decision with code spans that SPANS and ELSEWHERE don't
   explain must hold at least one of them in its own reading set, or UNHELD
   below says why the binding needs none.
4. A Decision that names no step and no ID is placed by hand in UNNAMED, with
   the step text that holds it, or the step whose "Reads" list names it; its
   spans must be in some step file, `contracts.md` or `rules.md`, or in SPANS.

What it doesn't prove: that a span in a step's reading set carries the whole
rule. Step text that cites a decision code (`SA`, `DK1`, ...) states the rule
in its own words, and a review reads it.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from budget import decisions, item_text, reads  # noqa: E402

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
    "plans/backlog.md": "the review cap binds reviews and the coordinator, not a step's build",
    "plans/tools/autosave.sh": "power-cut safety binds agents and the coordinator, not a step's build",
    "autosave/": "power-cut safety binds agents and the coordinator, not a step's build",
    "autosave/<worktree>": "power-cut safety binds agents and the coordinator, not a step's build",
    "core.fsync=all": "power-cut safety: a setting of the owner's local repo, not a step's build",
    "Db::connect(url).await": "the Decision's example of a plain call; step 10 writes `Db::connect().await` and `connect_to(url)` (R-0333)",
    "Db::options().max_conns(10).connect(url).await": "the Decision's example; step 10 writes it with the plan's option names, `Db::options().min(10).max(90).connect_to(url).await` (R-0333)",
    "connect_to(..)": "in steps 10 to 12 as `connect_to(url)`",
    "impl Into<T>": "S3-2's form for `.set`, which question 16 replaced with the registered `IntoField<T>` "
                    "(`contracts.md`)",
    "tests/tests/workspace.rs": "a record of where PRs #8 and #9 conflict, for the coordinator's merge, "
                                "not a step's build",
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
    "Dependabot PRs merged (2026-12-16)": "a record of dependency bumps merged into main; the lock file holds them",
    "Dependency PRs merged (2026-12-23)": "a record of dependency bumps merged into main; the lock file holds them",
    "serde minimum (2026-12-23)": "a dependency floor in Cargo.toml set by a deps PR; no step text holds it",
    "serde_json minimum (2026-12-23)": "a dependency floor in Cargo.toml set by a deps PR; no step text holds it",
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
    "Power-cut safety (2026-12-04)": "`coordinator-briefs.md`'s common rules and `rules.md`'s \"Commit and push in small "
                                     "steps\"; it binds how agents work, not what a step builds",
}
_PROBE = "a probe's record, which says \"the step text needs nothing\""
_CD = "CD's fallback, built in CI at `f45bb28` (step 01's workflows); step 48 runs `bench.yml` as it is"
ELSEWHERE = {   # (Decision, span): a span no step the Decision binds holds, and why that's right
    ("CB to CD, retiring children, inherited objects and the bench install", "bench.yml"): _CD,
    ("Step 02 review, DF1 to DF10", "varchar(n)"): "a column type in proof 9's matrix, which step 02 ran; it's done",
    ("Twenty-second review fixed (EZ1 to EZ6)", "_morm_retired_a"):
        "an example of what Postgres answers without the reset; the rule is R-1294's, in step 50",
    ("The thirty-ninth review's fix (2026-12-03)", "CLUSTER"): _PROBE,
    ("The thirty-ninth review's fix (2026-12-03)", "wal_level"): _PROBE,
    ("Widening a referenced key is online in 0.1", "later-defo-build.plan"):
        "the file the work moved from; step 60 holds the design",
    **{("Managed type declarations", s):
       "the Decision names step 36 only as relying on them; step 35 declares them (R-0963 and its neighbours)"
       for s in ("#[pg_domain]", "#[pg_composite]", "#[pg_enum]", "morm::pg_sequence!", "OWNED BY", "lossy",
                 "#[pg_type(name = \"...\")]")},
}
UNHELD = {   # (step, Decision): a binding step that holds none of the Decision's spans, and why that's right
    ("01", "Step 02 sixth review, DM1 to DM5"): "step 01 is done; the CI rules DM fixed are in its workflows",
    ("02", "Step 02 seventh review, DN1 to DN4"): "step 02 is done; DN's CI rules are in step 01's workflows",
    ("32", "Stale function search, wider"):
        "step 32 holds T-0209, a refusal and an open decision together, not the search's rules",
}


def main():
    man = json.loads((ROOT / "tools/manifest.json").read_text(encoding="utf-8"))
    files = sorted((ROOT / "steps").glob("*.md"))
    steps = {f.name[:2]: f.read_text(encoding="utf-8") for f in files}
    title = {f.name[:2]: re.match(r"# Step \d+: (.+)", steps[f.name[:2]]).group(1) for f in files}
    by_name = {f.name[3:-3]: f.name[:2] for f in files}
    idstep = {x["id"]: by_name.get(x["step"]) for x in man["reqs"] + man["tests"]}
    common = (ROOT / "contracts.md").read_text(encoding="utf-8") + (ROOT / "rules.md").read_text(encoding="utf-8")
    plan = "\n".join(steps.values()) + common
    proofs = (ROOT / "proofs.md").read_text(encoding="utf-8")
    index = (ROOT / "INDEX.md").read_text(encoding="utf-8")
    dec = decisions(index)
    listed = {n: {name for _, kind, name in (reads(t) or []) if kind == "decision"} for n, t in steps.items()}

    def reading_set(n):
        items = reads(steps[n]) or []
        # a step whose "Reads" list names sections of contracts.md reads those, not the whole file
        out = [steps[n], (ROOT / "rules.md").read_text(encoding="utf-8")]
        if not any(kind in ("contract", "skip") for _, kind, _ in items):
            out.append((ROOT / "contracts.md").read_text(encoding="utf-8"))
        for item in items:   # a skipped section adds nothing
            out.append(item_text(item, proofs, index, ROOT / "steps", dec) or "")
        return "\n".join(out)

    hay = {n: reading_set(n) for n in steps}
    gaps, per, used = [], {n: [] for n in steps}, set()
    for name, text in dec.items():
        named = set()
        for x in re.findall(r"\b[RT]-\d{4}\b", text):
            if idstep.get(x):
                named.add(idstep[x])
        for m in re.finditer(r"\b[Ss]teps? ((?:\d{2}(?:,? (?:and |or |to )?)?)+)", text):
            named.update(re.findall(r"\d{2}", m.group(1)))
        named &= set(steps)
        spans = {s for s in re.findall(r"`([^`\n]+)`", text) if not HASH.match(s) and not s.startswith("reviews/")}
        if not named:
            for s in sorted(spans):
                if s not in plan and not SPANS.get(s):
                    gaps.append(f"{name}: `{s}` is in no step file, `contracts.md` or `rules.md`")
            if name not in UNNAMED:
                gaps.append(f"{name}: names no step and no ID, and isn't placed in UNNAMED")
            for n in sorted(steps):
                if name in listed[n]:
                    per[n].append(f"- read: {name} (names no step; {UNNAMED[name]})")
            continue
        for n in sorted(named | {k for k in steps if name in listed[k]}):
            ids = sorted(x for x in set(re.findall(r"\b[RT]-\d{4}\b", text)) if idstep.get(x) == n)
            note = f"IDs here: {', '.join(ids)}" if ids else "names the step"
            if name in listed[n]:
                per[n].append(f"- read: {name} ({note})")
                continue
            here = sorted(s for s in spans if s in hay[n])
            others, explained = {}, 0
            for s in sorted(spans - set(here)):
                by = sorted(m for m in named if m != n and s in hay[m])
                if by:
                    others[s] = by
                elif (name, s) in ELSEWHERE:
                    used.add((name, s))
                    explained += 1
                elif SPANS.get(s):
                    explained += 1
                else:
                    gaps.append(f"step {n}, {name}: `{s}` is in the reading set of no step the Decision binds")
            if not here and any(not SPANS.get(s) and (name, s) not in ELSEWHERE for s in spans):
                if (n, name) in UNHELD:
                    used.add((n, name))
                    note += f"; holds none of its spans: {UNHELD[(n, name)]}"
                else:
                    gaps.append(f"step {n}, {name}: holds none of the Decision's {len(spans)} code spans")
            line = f"- in text: {name} ({note}"
            if spans:
                line += f"; spans: {len(here)} here"
                if others:
                    line += "; " + "; ".join(f"`{s}` in {', '.join(by)}" for s, by in others.items())
                if explained:
                    line += f"; {explained} explained below"
            per[n].append(line + ")")
    out = ["# INDEX Decisions, step by step", "",
           "Made by `tools/decisions_by_step.py`, which says how it checks. For each step: every Decision that "
           "names it or one of its IDs, and whether the step reads it through its \"Reads\" list (\"read\") or "
           "holds it in its own text (\"in text\"). For \"in text\": how many of the Decision's code spans are in "
           "this step's reading set (\"here\"), and each other span with the steps the Decision also binds that "
           "hold it. Decisions that name no step or ID are placed at the end.", ""]
    for n in sorted(steps):
        rows = per[n]
        r = sum(1 for x in rows if x.startswith("- read"))
        out += [f"## Step {n}: {title[n]}", "",
                f"{len(rows)} Decisions; {r} read, {len(rows) - r} in text.", ""] + rows + [""]
    out += ["## Decisions that name no step and no ID", ""]
    out += [f"- {k}: {v}" for k, v in UNNAMED.items()] + [""]
    out += ["## Code spans in no step file, and why", ""]
    out += [f"- `{k}`: {v}" for k, v in SPANS.items()] + [""]
    out += ["## Code spans in no step the Decision binds, and why", ""]
    out += [f"- {d}, `{s}`: {v}" for (d, s), v in ELSEWHERE.items()] + [""]
    out += ["## Bindings that hold none of the Decision's code spans, and why", ""]
    out += [f"- step {n}, {d}: {v}" for (n, d), v in UNHELD.items()] + [""]
    for n, names in listed.items():
        for name in names - set(dec):
            gaps.append(f"step {n} reads Decision {name!r}, which isn't in INDEX")
    for k in sorted(set(ELSEWHERE) | set(UNHELD)):
        if k not in used:
            gaps.append(f"{k} is explained, but the check no longer needs it")
    (ROOT / "tools/decisions_by_step.md").write_text("\n".join(out), encoding="utf-8")
    for g in gaps:
        print(g)
    print(f"{len(dec)} Decisions, {sum(len(v) for v in per.values())} step bindings, {len(gaps)} gaps")
    sys.exit(1 if gaps else 0)


if __name__ == "__main__":
    main()
