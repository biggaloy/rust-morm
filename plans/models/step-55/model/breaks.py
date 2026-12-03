"""Deliberate breaks of the clauses no switch breaks: python3 breaks.py <model binary>"""
import subprocess, sys

M = sys.argv[1]
RUNS = [("straight", x, "defaults") for x in (101, 102, 103, 107, 42, 45)]
RUNS += [("pooled", x, "defaults") for x in (101, 103, 105, 106, 107, 42, 44, 46)]
RUNS += [(m, 41, "old labels copied") for m in ("straight", "pooled")]
RUNS += [("straight", x, "hand relabels without the reset, casts") for x in (4, 5)]
RUNS += [("pooled", 105, "hand relabels without the reset"), ("pooled", 106, "hand relabels without the reset, casts")]
RUNS += [("pooled", 35, "max 1"), ("pooled", 35, "defaults")]
# the answer (2026-11-26): every cached statement's 22P02 from enum_in takes the second row. 120: only a statement
# that casts a parameter takes it; 123: the procedure before the answer, the name test reading a statement that casts
# one parameter, the conversion case among them (switch 36 reads every one)
RUNS += [(m, f, "set") for f in (120, 123) for m in ("straight", "pooled")]
RUNS += [(m, f, "defaults") for f in (120, 123) for m in ("straight", "pooled")]
RUNS += [(m, 123, "every call a cast beside a second type") for m in ("straight", "pooled")]
# I14, the second row's cost: a pending entry ignored, so a bad text's Error::SchemaChanged recurs while its entry lasts
RUNS += [(m, 107, "transactions without retry") for m in ("straight", "pooled")]
# I14 with pending entries off (twenty-third review, FA2). 124: entries off still keeping an entry, so a bad text's
# 22P02 comes back as it is from a cached attempt; switch 28 (a later attempt running cached) against I14's later half
RUNS += [(m, 124, s) for s in ("entries off", "transactions without retry, entries off") for m in ("straight", "pooled")]
RUNS += [(m, 28, "entries off") for m in ("straight", "pooled")]
# the twenty-fourth review's FB1: 124 against I8's entries-off clause, a statement under a per-transaction search_path
RUNS += [(m, 124, "search_path only, no retry, entries off") for m in ("straight", "pooled")]
# the twenty-seventh review's FE1: row D2's cool-down, against I8's new clause, behind PgBouncer. 125: D2 never enters
# the cool-down inside a transaction; 126: it enters it a step after its failure; 127: an entry lasting half of W
RUNS += [("pooled", b, s) for b in (125, 126, 127) for s in ("defaults", "transactions without retry")]
# the twenty-ninth review's FG2: 128, the *replace* action sparing the connection whose own confirming run requested
# it, straight to Postgres, against "FG2 a checkout kept a connection behind the connection generation"
RUNS += [("straight", 128, s) for s in ("defaults", "stored text only, no schema change", "transactions without retry")]
# the thirtieth review's FH1: 129, a stored-text function's run ending in another 22P02, another bad label or bad
# text for a number, taken for a confirmation, straight to Postgres, against "FH1 a run ending in another 22P02
# brought a replace"
RUNS += [("straight", 129, s) for s in ("defaults", "stored text only, no schema change", "transactions without retry")]
# the thirty-seventh review's FO1: 130, the crossing's condition as worded before the fix ("before" the last xid with
# the comment row's 32 bits), so a connection opened while a transaction holding that xid itself runs is in no class,
# against "(o) spare (i) with C below the open's next xid"
# (the second script's crossing is held by a transaction before the alias too, so it stays in its class)
RUNS += [("straight", 130, s) for s in ("(o) the alias held", "(o) the crossing, first read unchanged", "(h) several, one server, wraparound and long transactions")]
# the thirty-eighth review's FP1: 131, a replacement of a connection a spare (ii) made count as changed keeping the old
# connection's read at open, so connections opened after the transaction ended count as changed too, against
# "(p) spare (ii) after it ended of a connection opened after that end"
RUNS += [("straight", 131, s) for s in ("(h) long transaction", "(p) the alias held, quiet", "(h) two servers, stored text, long transactions", "(h) several, one server, wraparound and long transactions")]
for mode, b, s in RUNS:
    out = subprocess.run([M, f"set{b}" if s == "set" else s, str(b), "0", "256", mode], capture_output=True, text=True).stdout
    print(f"-- break {b} [{mode}] {s}")
    for l in out.split("\n"):
        if (("FAIL" in l) if s != "set" else l) and not any(x in l for x in (" lit ", " ez ", " mid ", "ANY")):
            print("  ", l.strip())
