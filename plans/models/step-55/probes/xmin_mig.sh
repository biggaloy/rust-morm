#!/bin/bash
# xmin_mig.sh BIN PORT DB: one migration tx step, as xmin_lib.sh's migrate
BIN=$1; . "$(dirname "$0")/xmin_lib.sh"; migrate $2 $3
