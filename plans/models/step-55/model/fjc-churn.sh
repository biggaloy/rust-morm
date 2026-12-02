#!/bin/bash
# fjc-churn.sh <model binary> [count] [seed0]: the churn of connections old by their <n> alone, and option (c)'s reads and
# closes at a transaction's end, in the settings that reach several servers, under option (c), the procedure, and under
# FJ2_OPT=a (FJ2(b) as written, the open question's option (a)) and FJ2_OPT=b (its option (b))
M=$1
n=${2:-256}
s0=${3:-0}
for o in c a b; do
  for s in "two servers, the function, migrations" "three servers, savepoints, migrations" "two servers, stored text, lowerings" "several, one server" "two servers" "three servers" "(c) two servers, savepoints, stored text and migrations" "(c) two servers, held, migrations"; do
    echo "-- option $o"
    FJ2_OPT=$o V=1 "$M" "$s" 0 "$s0" "$n" straight | grep -E "^==|replacements of connections old by their|most replacements by <n> in an epoch|most replacements and closes by|closes at a transaction|reads of <n> at a transaction|FAIL.*(I8|I4|R-1271)" | grep -v " lit \| ez "
  done
done
