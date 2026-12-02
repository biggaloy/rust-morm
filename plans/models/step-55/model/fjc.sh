#!/bin/bash
# fjc.sh: the owner's option (c) on the read at open's leftovers; usage: bash fjc.sh <model binary> [count] [seed0] [faults]
# Option (c) is the procedure: where a read of <n> on the failing connection exists, read or not applied, a connection
# is old by its <n> only when that read found its server's <n> changed since it opened; where none exists (inside a
# savepoint, on a held connection inside the app's transaction, after a failed read), by its open time alone, and its
# transaction's end reads <n> on it and closes it if that <n> changed or the read fails. FJ2_OPT=a, or switch 48, is
# FJ2(b) as written at 74ff319, the open question's option (a); switch 49 leaves out the read at a transaction's end;
# switch 47 ignores the <n> a connection opened under. "(c) savepoints first" and "(c) lowering and back" are the two
# scripts (world::fj2c_driver).
M=$1
n=${2:-256}
s0=${3:-0}
fs=${4:-0 47 48 49}
for f in $fs; do
  for s in "FJ2 the review's trace" "(c) savepoints first" "(c) lowering and back" "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "two servers" "three servers" "two servers, landing always, heavy" "several, one server" "(c) two servers, savepoints, stored text and migrations" "(c) two servers, held, migrations"; do
    V=1 "$M" "$s" "$f" "$s0" "$n" straight | grep -E "^==|FAIL|FJ2|\(c\)" | grep -v " ez \| mid \|lit I[0-9]\|lit R-\|lit F[A-I]"
  done
done
