#!/usr/bin/env bash
# A lane worktree for parallel agent work: one new lane per branch. Compiled
# crates come from the shared kache and Nx caches, so only what the lane
# changes rebuilds. `--prune` removes merged lanes and their leftovers.
#
#   tools/devtools/lane.sh NAME [BASE]     # prints the lane's path
#   tools/devtools/lane.sh --prune [--days N] [--trim-idle DAYS] [--dry-run] [--only NAME]...
#                                          # removes finished lanes (lane-prune.sh)
#   tools/devtools/lane.sh --idle [--dry-run]
#                                          # stops the Nx daemon of idle lanes (lane-idle.sh)
#
# The lane lives at ../lanes/NAME next to the main tree, on branch lane/NAME.
# On reuse it is reset to BASE (default: the main tree's current branch) when it
# has no uncommitted changes and no commits that BASE lacks.
set -euo pipefail

if [[ ${1:-} == --prune ]]; then
  shift
  exec "$(dirname "${BASH_SOURCE[0]}")/lane-prune.sh" "$@"
fi

if [[ ${1:-} == --idle ]]; then
  shift
  exec "$(dirname "${BASH_SOURCE[0]}")/lane-idle.sh" "$@"
fi

name=${1:?usage: tools/devtools/lane.sh NAME [BASE]}
# Read the whole listing (see tools/devtools/worktree-setup.sh about SIGPIPE).
main=$(git worktree list --porcelain | awk '/^worktree / && !n {print substr($0, 10); n=1}')
base=${2:-$(git -C "$main" rev-parse --abbrev-ref HEAD)}
lane="$(dirname "$main")/lanes/$name"

if [[ ! -d $lane ]]; then
  mkdir -p "$(dirname "$lane")"
  git -C "$main" worktree add -q -B "lane/$name" "$lane" "$base"
else
  if [[ -n $(git -C "$lane" status --porcelain --untracked-files=no) ]]; then
    echo "error: lane $name has uncommitted changes" >&2
    exit 2
  fi
  if ! git -C "$main" merge-base --is-ancestor "lane/$name" "$base"; then
    echo "error: lane/$name has commits that $base lacks; merge them first" >&2
    exit 2
  fi
  git -C "$lane" checkout -q -B "lane/$name" "$base"
fi
# The commit the lane starts from: lane-prune counts only commits past it as the lane's own work.
git -C "$lane" rev-parse HEAD >"$(git -C "$lane" rev-parse --absolute-git-dir)/lane-base"
(cd "$lane" && "$lane/tools/devtools/worktree-setup.sh" "$base" >&2)
mkdir -p "$main/out/runs/lanes/$name"
echo "$lane"
