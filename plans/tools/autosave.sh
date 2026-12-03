#!/usr/bin/env bash
# Snapshot every agent worktree's unpushed work to GitHub, without touching the
# worktree, its index or its branch. Run by the coordinator's heartbeat.
# For each worktree under .claude/worktrees/ with uncommitted changes (tracked or
# new, .gitignore respected, so scratch folders stay out) or unpushed commits, it
# builds a commit of the working tree on a private index and pushes it to
# autosave/<worktree-name> on origin. Each snapshot's parents are the worktree's
# HEAD and the previous snapshot, so every push is a fast-forward (no force).
set -u
repo=$(git -C "$(dirname "$0")/../.." rev-parse --show-toplevel) || exit 1
scratch="$repo/.claude/scratch/autosave"; mkdir -p "$scratch"
export TMPDIR="$scratch"
git -C "$repo" fetch -q origin 'refs/heads/autosave/*:refs/remotes/origin/autosave/*' 2>/dev/null
for wt in "$repo"/.claude/worktrees/*/; do
  [ -e "$wt/.git" ] || continue
  name=$(basename "$wt"); ref="autosave/$name"
  head=$(git -C "$wt" rev-parse HEAD 2>/dev/null) || continue
  dirty=$(git -C "$wt" status --porcelain 2>/dev/null | head -1)
  unpushed=$(git -C "$wt" branch -r --contains "$head" 2>/dev/null | grep -v 'origin/autosave/' | head -1)
  [ -z "$dirty" ] && [ -n "$unpushed" ] && continue
  idx="$scratch/$name.index"; rm -f "$idx"
  GIT_INDEX_FILE="$idx" git -C "$wt" read-tree "$head" &&
  GIT_INDEX_FILE="$idx" git -C "$wt" add -A . 2>/dev/null &&
  tree=$(GIT_INDEX_FILE="$idx" git -C "$wt" write-tree) || { echo "$name: snapshot failed"; continue; }
  rm -f "$idx"
  prev=$(git -C "$repo" rev-parse -q --verify "refs/remotes/origin/$ref" 2>/dev/null)
  if [ -n "$prev" ] && [ "$(git -C "$repo" rev-parse "$prev^{tree}")" = "$tree" ]; then continue; fi
  parents=(-p "$head"); [ -n "$prev" ] && parents+=(-p "$prev")
  c=$(GIT_AUTHOR_NAME="Biggo Dev" GIT_AUTHOR_EMAIL=biggodev@gmail.com GIT_COMMITTER_NAME="Biggo Dev" GIT_COMMITTER_EMAIL=biggodev@gmail.com \
      git -C "$wt" commit-tree "$tree" "${parents[@]}" -m "autosave: $name at $(date -u +%FT%TZ)") || continue
  if git -C "$wt" push -q origin "$c:refs/heads/$ref" 2>/dev/null; then echo "$name: saved $(git -C "$repo" rev-parse --short "$c")"; else echo "$name: push failed"; fi
done
