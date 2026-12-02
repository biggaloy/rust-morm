#!/bin/bash
# the round's full runs into an output dir: every setting, switch and break (run-all.sh), then fk.sh at 256 and 2,048,
# the churn, FK1_OPT=n0 against the procedure over the two scripts, and the last round's xh.sh again
# usage: bash fk-runall.sh <model binary> <out dir>
M=$1; R=$2; mkdir -p "$R"
H="$(cd "$(dirname "$0")" && pwd)"
bash "$H/run-all.sh" "$M" "$R"
bash "$H/fk.sh" "$M" 256 0 > "$R/fk.txt"
bash "$H/fk.sh" "$M" 2048 1000 > "$R/fk2048.txt"
bash "$H/fk-churn.sh" "$M" 256 0 > "$R/fk-churn.txt"
for s in "(k) removal" "(k) removal, writers before the open"; do
  for o in h n0; do
    echo "-- FK1_OPT=$o"
    FK1_OPT=$o V=1 "$M" "$s" 0 0 256 straight | grep -E "^==|FAIL|\(k\)" | grep -v " lit \| ez \| mid "
    FK1_OPT=$o V=1 "$M" "$s" 0 1000 2048 straight | grep -E "^==|FAIL|\(k\)" | grep -v " lit \| ez \| mid "
  done
done > "$R/fk-opt.txt"
bash "$H/xh.sh" "$M" 256 0 > "$R/xh.txt"
echo alldone > "$R/all.done"
