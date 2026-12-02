#!/bin/bash
# xh-churn.sh <model binary> [count] [seed0]: the churn of connections old by their server's comment alone, by a write
# (<n> or xmin), and the horizon's spares, in the settings that reach several servers, under the procedure (h), under
# FJ2_OPT=x (xmin without the horizon) and FJ2_OPT=c (option (c)'s <n> alone, as at d4e23d9)
M=$1
n=${2:-256}
s0=${3:-0}
for o in h x c; do
  for s in "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "several, one server" "two servers" "three servers" "(c) two servers, savepoints, stored text and migrations" "(c) two servers, held, migrations" "(h) two servers, the function, wraparound, lowerings and back" "(h) two servers, stored text, long transactions" "(h) several, one server, wraparound and long transactions" "(h) three servers, savepoints, everything"; do
    echo "-- option $o"
    FJ2_OPT=$o V=1 "$M" "$s" 0 "$s0" "$n" straight | grep -E "^==|replacements of connections old by their|most replacements by <n> in an epoch|most replacements and closes by|closes at a transaction|reads of <n> at a transaction|spare|caught by the horizon|FAIL.*(I8|I4|R-1271)" | grep -v " lit \| ez "
  done
done
