#!/bin/bash
# fj.sh: the thirty-second review's FJ2(b); usage: bash fj.sh <model binary> [count] [seed0]
# Straight to Postgres with several servers each connection is on one server, chosen as it opens, every change
# replays there at its own delay, and in a pool that reaches several servers each connection reads <n> as it opens;
# a connection opened under an <n> below the epoch's is old (switch 47 ignores that <n>, the procedure before FJ2(b)).
# "FJ2 the review's trace" is the review's sequence scripted (world::fj2_driver), which switch 47 fails by I8 and the
# procedure passes. The "lit FJ2b" checks read I8's times from the commit with none of the cases R-1271 now states
# apart, to show those cases occur; the FJ2 counters give the replacements of connections old by their <n> alone,
# which R-0981 and I4 count apart, and the most in one epoch.
M=$1
n=${2:-256}
s0=${3:-0}
for f in 0 47; do
  for s in "FJ2 the review's trace" "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "two servers" "three servers" "two servers, landing always, heavy" "several, one server"; do
    V=1 "$M" "$s" "$f" "$s0" "$n" straight | grep -E "^==|FAIL|FJ2" | grep -v " ez \| mid \|lit I[0-9]\|lit R-\|lit F[A-I]"
  done
done
