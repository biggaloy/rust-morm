#!/bin/bash
# fk-churn.sh <model binary> [count] [seed0]: the churn in this round's settings, a database with no `_morm` comment
# at the start and the comment removed by hand: replacements and closes by a write and the spares, spare (iii) (no
# row at the open) among them, under the procedure (fault 0) and under switch 52, C as for an xmin of 0 with no row
M=$1
n=${2:-256}
s0=${3:-0}
for f in 0 52; do
  for s in "(k) two servers, the function, no comment, removals" "(k) two servers, stored text, no comment, removals" "(k) several, one server, no comment, removals" "(k) three servers, savepoints, no comment, everything"; do
    echo "-- fault $f"
    V=1 "$M" "$s" "$f" "$s0" "$n" straight | grep -E "^==|replacements of connections old by their|most replacements and closes by|closes at a transaction|spare|caught by|FAIL.*(I8|I4|R-1271)" | grep -v " lit \| ez "
  done
done
