set -e
cd /run/media/jahid/lincom/homecom/Git/Github/neurobin/rust-morm/.claude/worktrees/agent-ad0f85d69e06461e6
if git rev-parse -q --verify wip/cached-types-design >/dev/null; then git checkout -q wip/cached-types-design; else git checkout -q -b wip/cached-types-design 2f623d95; fi
for f in describe connect tls pool exec lookup lib; do cp .claude/scratch/proto/crates/morm/src/$f.rs crates/morm/src/; done
cp .claude/scratch/proto/tests/tests/probe36*.rs tests/tests/
mkdir -p wip-notes; cp .claude/scratch/NOTES.md .claude/scratch/*.sh .claude/scratch/out-*.txt wip-notes/ 2>/dev/null || true
[ -f .claude/scratch/cached-types-design.md ] && cp .claude/scratch/cached-types-design.md wip-notes/
for p in proto4 proto5; do diff -ruN .claude/scratch/s15f4/crates .claude/scratch/$p/crates > wip-notes/$p-onto-b834826c.patch || true; done; rm -f wip-notes/onto-b834826c.patch
cp .claude/scratch/probe36*.rs .claude/scratch/casts.sql .claude/scratch/casts-18.txt .claude/scratch/bench-*.txt wip-notes/ 2>/dev/null || true
git add -A crates tests wip-notes
git -c user.name="Biggo Dev" -c user.email=biggodev@gmail.com commit -q -m "WIP: prototype for S15-36, each run describes its result

Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCpuXTa51hGGFidTrDY" || true
git push -q origin wip/cached-types-design
git checkout -q cached-types-design; git log --oneline -1 origin/wip/cached-types-design
