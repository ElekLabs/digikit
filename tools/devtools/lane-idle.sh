#!/usr/bin/env bash
# Stop the Nx daemon of every idle lane. Run through `tools/devtools/lane.sh --idle`.
#
#   tools/devtools/lane.sh --idle [--dry-run]
#
# A lane is idle when no process other than its own Nx daemon and that daemon's plugin
# workers has the lane in its command line, executable or working directory (an idle shell
# in the lane counts as use). Only worktrees directly under the lanes directory are looked
# at; the main checkout and every other process are never touched. A lane with no daemon
# is skipped. The daemon is stopped with the lane's own `nx daemon --stop`; Nx starts a
# new one on the next command, so this is safe to repeat. Portable to bash 3.2 (macOS).
set -euo pipefail

dry=0
while [[ $# -gt 0 ]]; do
  case $1 in
    --dry-run) dry=1; shift ;;
    *) echo "usage: tools/devtools/lane.sh --idle [--dry-run]" >&2; exit 2 ;;
  esac
done

listing=$(git worktree list --porcelain)
main=$(printf '%s\n' "$listing" | awk '/^worktree / && !n {print substr($0, 10); n=1}')
lanes_dir="$(dirname "$main")/lanes"
if [[ ! -d $lanes_dir ]]; then echo "no lanes directory"; exit 0; fi
lanes_dir=$(cd "$lanes_dir" && pwd -P)

ps_cmd=$(ps -Ao pid,rss,command)
cwd_table=""
if command -v lsof >/dev/null 2>&1; then cwd_table=$(lsof -a -d cwd -Fpn 2>/dev/null </dev/null || true); fi
if [[ -z $cwd_table ]]; then
  echo "lane idle: cannot read working directories (lsof missing or empty); nothing stopped" >&2
  exit 1
fi

# "PID RSS KIND" of every process using the lane; KIND is daemon, worker or proc.
lane_processes() {
  local lane=$1
  {
    printf '%s\n' "$ps_cmd" | awk -v lane="$lane" -v self="$$" '
      NR > 1 && $1 != self {
        i = index($0, lane)
        while (i > 0) {
          c = substr($0, i + length(lane), 1)
          if (c == "" || c == "/" || c == " ") { print $1; break }
          j = index(substr($0, i + 1), lane)
          i = j ? i + j : 0
        }
      }'
    printf '%s\n' "$cwd_table" | awk -v lane="$lane" -v self="$$" '
      /^p/ { pid = substr($0, 2) }
      /^n/ { p = substr($0, 2)
             if (pid != self && (p == lane || index(p, lane "/") == 1)) print pid }'
  } | sort -u | while read -r pid; do
    printf '%s\n' "$ps_cmd" | awk -v pid="$pid" -v lane="$lane" '
      $1 == pid {
        kind = "proc"
        if (index($0, lane "/node_modules/") && $0 ~ /nx\/dist\/src\/daemon\/server\/start\.js/) kind = "daemon"
        else if (index($0, lane "/node_modules/") && $0 ~ /nx\/dist\/src\/project-graph\/plugins\/isolation\/plugin-worker/) kind = "worker"
        print $1, $2, kind
      }'
  done
}

total=0
count=0
while IFS= read -r line; do
  case $line in worktree\ *) ;; *) continue ;; esac
  lane=${line#worktree }
  [[ -d $lane ]] || continue
  lane=$(cd "$lane" && pwd -P)
  [[ $(dirname "$lane") == "$lanes_dir" ]] || continue
  procs=$(lane_processes "$lane")
  [[ -n $procs ]] || continue
  grep -q ' daemon$' <<<"$procs" || continue
  other=$(awk '$3 == "proc" {print $1}' <<<"$procs" | paste -sd, -)
  if [[ -n $other ]]; then echo "kept $(basename "$lane"): in use by pid $other"; continue; fi
  nx=$lane/node_modules/.bin/nx
  if [[ ! -x $nx ]]; then echo "kept $(basename "$lane"): no nx binary to stop its daemon"; continue; fi
  kb=$(awk '{s += $2} END {print s + 0}' <<<"$procs")
  mb=$((kb / 1024))
  if [[ $dry == 1 ]]; then
    echo "would stop $(basename "$lane"): nx daemon, $mb MB"
  else
    if ! (cd "$lane" && "$nx" daemon --stop >/dev/null 2>&1 </dev/null); then
      echo "failed to stop $(basename "$lane"): nx daemon --stop returned an error" >&2
      continue
    fi
    echo "stopped $(basename "$lane"): nx daemon, $mb MB"
  fi
  total=$((total + mb))
  count=$((count + 1))
done <<<"$listing"
if [[ $dry == 1 ]]; then verb="would free"; else verb="freed"; fi
echo "$count lane(s), $verb about $total MB"
