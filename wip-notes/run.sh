#!/bin/bash
# run.sh tree version test [args]
W=/run/media/jahid/lincom/homecom/Git/Github/neurobin/rust-morm/.claude/worktrees/agent-ad0f85d69e06461e6/.claude/scratch
export RUST_MIN_STACK=67108864 TMPDIR=$W/tmp CARGO_TARGET_DIR=$W/target-$1
t=$1 v=$2 f=$3; shift 3
cd $W/$t && P36_OFF=563$v P36_DIRECT=561$v P36_POOL=${PORT:-562$v} cargo test --offline -q -p morm-tests $REL --test ${T:-probe36} $f -- --nocapture --test-threads=1 "$@" 2>&1
