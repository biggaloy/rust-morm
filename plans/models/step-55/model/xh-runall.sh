#!/bin/bash
# the round's full runs into results/: every setting, switch and break, then xh.sh at 256 and 2,048, the churn, and
# FJ2_OPT=c over option (c)'s scripts to show it reproduces d4e23d9's output
S="$(cd "$(dirname "$0")" && pwd)"
M="$S/bin/model"
W="$S/wip/plans/wip/step-55"
R="$S/runs"; mkdir -p "$R"
export TMPDIR="$S/tmp"
bash "$W/model/run-all.sh" "$M" "$R"
bash "$W/model/xh.sh" "$M" 256 0 > "$R/xh.txt"
bash "$W/model/xh.sh" "$M" 2048 1000 > "$R/xh2048.txt"
bash "$W/model/xh-churn.sh" "$M" 256 0 > "$R/xh-churn.txt"
FJ2_OPT=c bash "$W/model/fjc.sh" "$M" 256 0 > "$R/fjc-optc.txt"
echo alldone > "$R/all.done"
