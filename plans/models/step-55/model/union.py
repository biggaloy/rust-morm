"""union.py <model> <setting|setNN> <fault> <seed0> <count> <mode> <prefix>: how many seeds fail any check whose name
starts with <prefix>, one run per seed"""
import subprocess, sys

M, s, f, s0, n, mode, pre = sys.argv[1:8]
hit = 0
for k in range(int(s0), int(s0) + int(n)):
    out = subprocess.run([M, s, f, str(k), "1", mode], capture_output=True, text=True, env={**__import__("os").environ, "V": "1", "T": "1"}).stdout
    names = [l.split("/1 ", 1)[-1] for l in out.splitlines() if "FAIL" in l and "/1 " in l]
    names += [l.split(" ", 1)[-1] for l in out.splitlines() if l[:1].isdigit()]  # setNN's form: "<count> <check> e.g. ..."
    if any(x.startswith(pre) for x in names):
        hit += 1
print(f"{s} fault {f} [{mode}] seeds {s0}..{int(s0) + int(n)}: {hit} fail a check starting {pre!r}")
