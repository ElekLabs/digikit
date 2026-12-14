#!/usr/bin/env bash
# Remove finished lanes. Run through `tools/devtools/lane.sh --prune`.
#
#   tools/devtools/lane.sh --prune [--days N] [--trim-idle DAYS] [--dry-run] [--only NAME]...
#
# A lane is removed at once when it is under the lanes directory, clean (no
# untracked files either), unused, and its work is merged into origin/main: its
# HEAD is an ancestor of origin/main and some commit of its own (a non-merge commit after the
# lane-base lane.sh recorded, not on main's first-parent chain) has landed. A lane with no landed commits of its own (fresh, refreshed from main), or no
# lane-base file (made before it existed), looks merged while empty, so it stays
# until untouched for N days (--days, default 1; newest mtime of its HEAD, index and
# logs). Removal also takes out/runs/lanes/NAME and closes the lane's Herdr space.
# A lane whose branch has commits not in origin/main is never removed, locally (HEAD) or pushed
# (a remote-tracking origin/<branch> that is not an ancestor of origin/main). A detached HEAD has
# no branch: only the HEAD check applies.
# When unsure the lane is kept: a closed Herdr space kills every terminal in it, so a lane
# stays while a process other than a childless idle shell has it as cwd or in its command
# line, while any Herdr terminal of its space runs an agent or program (or cannot be
# classified), and while the pruner itself (or an ancestor process) runs inside it.
# A failed space close prints a WARNING and makes the run exit 1 after all lanes.
# Every other lane is listed with the reason it was kept. Lanes that are kept and not in use also
# get their build output trimmed (docs/DEVELOPMENT.md "Disk hygiene"):
#   - cargo-sweep 0.8.0 (through mise exec) removes artifacts of dist/native-target unused for 7 days;
#   - --trim-idle DAYS deletes dist/native-target whole when its newest build
#     output is older than DAYS;
#   - a stray top-level target/ and .nx/target/ are deleted (real builds go to dist/native-target).
# --dry-run prints each step with its size and deletes nothing. Portable to
# bash 3.2 (macOS).
set -euo pipefail

days=1
trim_idle=""
sweep_days=7
dry=0
only=()
while [[ $# -gt 0 ]]; do
  case $1 in
    --days) days=${2:?--days needs a number}; shift 2 ;;
    --trim-idle) trim_idle=${2:?--trim-idle needs a number of days}; shift 2 ;;
    --dry-run) dry=1; shift ;;
    --only) only+=("${2:?--only needs a lane name}"); shift 2 ;;
    *) echo "usage: tools/devtools/lane.sh --prune [--days N] [--trim-idle DAYS] [--dry-run] [--only NAME]..." >&2; exit 2 ;;
  esac
done
case $days in '' | *[!0-9]*) echo "error: --days must be a whole number" >&2; exit 2 ;; esac
case $trim_idle in *[!0-9]*) echo "error: --trim-idle must be a whole number" >&2; exit 2 ;; esac

# Read the whole listing (see tools/devtools/worktree-setup.sh about SIGPIPE).
listing=$(git worktree list --porcelain)
main=$(printf '%s\n' "$listing" | awk '/^worktree / && !n {print substr($0, 10); n=1}')
lanes_dir="$(dirname "$main")/lanes"
if [[ -d $lanes_dir ]]; then lanes_dir=$(cd "$lanes_dir" && pwd -P); fi
if ! git -C "$main" fetch -q origin main; then
  echo "lane prune: git fetch origin failed; nothing removed" >&2
  exit 1
fi
now=$(date +%s)

if [[ $(uname -s) == Darwin ]]; then
  mtime() { stat -f %m "$1" 2>/dev/null; }
else
  mtime() { stat -c %Y "$1" 2>/dev/null; }
fi

# Resolve a listed worktree path the same way as lanes_dir.
resolve() {
  local d b
  d=$(dirname "$1"); b=$(basename "$1")
  if [[ -d $d ]]; then echo "$(cd "$d" && pwd -P)/$b"; else echo "$1"; fi
}

# Newest of the worktree's gitdir index, HEAD and logs/HEAD, and the lane
# directory's own mtime.
newest_mtime() {
  local lane=$1 gitdir best=0 t f
  gitdir=$(git -C "$lane" rev-parse --absolute-git-dir)
  for f in "$gitdir/index" "$gitdir/HEAD" "$gitdir/logs/HEAD" "$lane"; do
    if [[ -e $f ]]; then
      t=$(mtime "$f") || return 1
      if ((t > best)); then best=$t; fi
    fi
  done
  echo "$best"
}

# Every process's working directory, read once per run (lsof takes over a second).
cwd_table=""
# LANE_PRUNE_NO_PROC_SCAN=1 skips this and the other process scans: tests only. It makes every lane
# look unused, so a real (non --dry-run) prune refuses it unless LANE_PRUNE_TEST=1 (set by the tests).
if [[ -n ${LANE_PRUNE_NO_PROC_SCAN:-} ]]; then
  echo "WARNING: LANE_PRUNE_NO_PROC_SCAN is set: process checks are off (tests only)" >&2
  if [[ $dry == 0 && -z ${LANE_PRUNE_TEST:-} ]]; then
    echo "lane prune: refusing a real prune with LANE_PRUNE_NO_PROC_SCAN set (tests only)" >&2
    exit 2
  fi
fi
if [[ -z ${LANE_PRUNE_NO_PROC_SCAN:-} ]] && command -v lsof >/dev/null 2>&1; then cwd_table=$(lsof -a -d cwd -Fpn 2>/dev/null </dev/null || true); fi

ps_cmd=""
ps_comm=""
if [[ -z ${LANE_PRUNE_NO_PROC_SCAN:-} ]]; then ps_cmd=$(ps -Ao pid,command); ps_comm=$(ps -Ao pid,comm); fi

# Print "PID KIND" for processes whose command line, executable or cwd is inside the lane;
# KIND is "daemon" for an Nx daemon of any kind, else "proc".
lane_processes() {
  local lane=$1 psout=$ps_cmd
  {
    # The executable itself (a binary started by a relative or shadowed argv[0] has no lane path in its command line).
    printf '%s\n' "$ps_comm" | awk -v lane="$lane" -v self="$$" '
      NR > 1 && $1 != self {
        p = substr($0, index($0, $1) + length($1)); sub(/^ +/, "", p)
        if (p == lane || index(p, lane "/") == 1) print $1
      }'
    printf '%s\n' "$psout" | awk -v lane="$lane" -v self="$$" '
      NR > 1 && $1 != self {
        i = index($0, lane)
        while (i > 0) {
          c = substr($0, i + length(lane), 1)
          if (c == "" || c == "/" || c == " ") { print $1; break }
          j = index(substr($0, i + 1), lane)
          i = j ? i + j : 0
        }
      }'
    if [[ -n ${LANE_PRUNE_NO_PROC_SCAN:-} ]]; then
      :
    elif command -v lsof >/dev/null 2>&1; then
      printf '%s\n' "$cwd_table" | awk -v lane="$lane" -v self="$$" '
        /^p/ { pid = substr($0, 2) }
        /^n/ { p = substr($0, 2)
               if (pid != self && (p == lane || index(p, lane "/") == 1)) print pid }'
    else
      local d p
      for d in /proc/[0-9]*; do
        p=$(readlink "$d/cwd" 2>/dev/null || true)
        if [[ $p == "$lane" || $p == "$lane"/* ]]; then echo "${d#/proc/}"; fi
      done
    fi
  } | sort -u | while read -r pid; do
    if printf '%s\n' "$psout" | awk -v pid="$pid" '$1 == pid' | grep -Eq 'nx.*(start-daemon|daemon)|daemon.*nx'; then
      echo "$pid daemon"
    else
      echo "$pid proc"
    fi
  done
}

# First-parent chain of origin/main, read once: fast-forwarded and merged-in main commits are on it;
# a PR's own commits land through a merge commit and are not.
main_chain=$(git -C "$main" rev-list --first-parent origin/main)

# True when the lane has a commit of its own that has landed in origin/main: lane-base (written by
# lane.sh) exists and some non-merge commit on the LANE's first-parent chain (lane-base..HEAD) is not
# on main's first-parent chain (callers check that HEAD is an ancestor of origin/main). PR commits
# that came in through `git merge origin/main` are on a second parent of the lane, so they are not
# its own; a lane only refreshed from main has none.
lane_has_own_commits() {
  local gitdir base c
  gitdir=$(git -C "$1" rev-parse --absolute-git-dir)
  [[ -s $gitdir/lane-base ]] || return 1
  base=$(cat "$gitdir/lane-base")
  while read -r c; do
    case $'\n'$main_chain$'\n' in *$'\n'"$c"$'\n'*) ;; *) return 0 ;; esac
  done < <(git -C "$1" rev-list --first-parent --no-merges "$base..HEAD")
  return 1
}

# Working directories of this process and its ancestors, one "PID PATH" per line.
caller_dirs() {
  local p=$$ n=0 d
  echo "$$ $(pwd -P)"
  while [[ -n $p && $p -gt 1 && $n -lt 64 ]]; do
    p=$(ps -o ppid= -p "$p" 2>/dev/null | tr -d ' ') || break
    [[ -n $p && $p -gt 1 ]] || break
    n=$((n + 1))
    if command -v lsof >/dev/null 2>&1; then
      d=$(lsof -a -p "$p" -d cwd -Fn 2>/dev/null | sed -n 's/^n//p' | head -1)
    else
      d=$(readlink "/proc/$p/cwd" 2>/dev/null || true)
    fi
    [[ -z $d ]] || echo "$p $d"
  done
}
caller_cwds=""
if [[ -z ${LANE_PRUNE_NO_PROC_SCAN:-} ]]; then caller_cwds=$(caller_dirs); fi

# The pid whose cwd (the pruner's own or an ancestor's) is inside the lane, if any.
caller_inside() {
  printf '%s\n' "$caller_cwds" | awk -v lane="$1" '{ p = substr($0, index($0, " ") + 1); if (p == lane || index(p, lane "/") == 1) { print $1; exit } }'
}

# Why a lane is kept ("" when it may go).
keep_reason() {
  local lane=$1 head newest users busy idle_days st
  if ! st=$(git --no-optional-locks -C "$lane" status --porcelain </dev/null 2>/dev/null); then echo "git status failed"; return; fi
  if [[ -n $st ]]; then echo "uncommitted or untracked files"; return; fi
  users=$(caller_inside "$lane")
  if [[ -n $users ]]; then echo "the pruner runs inside this lane (pid $users has it as working directory)"; return; fi
  head=$(git -C "$lane" rev-parse HEAD)
  if ! git -C "$main" merge-base --is-ancestor "$head" origin/main; then echo "not merged into origin/main"; return; fi
  # Commits pushed to origin/<branch> count as unmerged work too, whatever the local branch says.
  branch=$(git -C "$lane" symbolic-ref -q --short HEAD || true)
  if [[ -n $branch ]] && git -C "$main" rev-parse -q --verify "refs/remotes/origin/$branch" >/dev/null \
    && ! git -C "$main" merge-base --is-ancestor "refs/remotes/origin/$branch" origin/main; then
    echo "unmerged commits on origin/$branch"; return
  fi
  if ! newest=$(newest_mtime "$lane"); then echo "cannot read idle time"; return; fi
  idle_days=$(((now - newest) / 86400))
  if ! lane_has_own_commits "$lane" && ((now - newest < days * 86400)); then echo "no commits of its own, idle ${idle_days}d, under ${days}d"; return; fi
  users=$(lane_processes "$lane")
  if [[ -x $lane/node_modules/.bin/nx && $dry == 0 && $users == *daemon* ]]; then
    (cd "$lane" && ./node_modules/.bin/nx daemon --stop >/dev/null 2>&1 </dev/null) || true
    sleep 1
  fi
  # A daemon the real run can stop does not count as use; without an nx binary nothing can stop it.
  if [[ ! -x $lane/node_modules/.bin/nx ]]; then
    local dpid
    dpid=$(lane_processes "$lane" | awk '$2 == "daemon" {print $1; exit}')
    if [[ -n $dpid ]]; then echo "in use by pid $dpid (nx daemon, no nx binary to stop it)"; return; fi
  fi
  busy=$(lane_busy "$lane")
  if [[ -n $busy ]]; then echo "in use by pid $busy"; return; fi
  herdr_inspect "$lane" "$lane"
  if [[ -n $HERDR_BLOCK ]]; then echo "$HERDR_BLOCK"; fi
}

# True for the name of an interactive shell (login dash and path stripped).
is_shell() {
  local n=${1##*/}
  n=${n#-}
  case $n in zsh | bash | sh | dash | fish) return 0 ;; *) return 1 ;; esac
}

# True when the process has a child process.
has_children() { [[ -n $(ps -Ao pid,ppid | awk -v p="$1" '$2 == p {print $1; exit}') ]]; }

# Processes using the lane, as a comma list. An Nx daemon (stopped on demand) and an idle
# shell (no child process) that only has the lane as its working directory do not count.
lane_busy() {
  local pid kind comm out=""
  while read -r pid kind; do
    [[ -n $pid && $kind != daemon ]] || continue
    comm=$(ps -o comm= -p "$pid" 2>/dev/null | sed 's|.*/||; s|^-||' || true)
    if is_shell "$comm" && ! has_children "$pid"; then continue; fi
    out="$out${out:+,}$pid"
  done < <(lane_processes "$1")
  printf '%s' "$out"
}

# Size of a path in KiB (0 when absent).
size_kb() {
  if [[ -e $1 ]]; then du -sk "$1" 2>/dev/null | awk '{print $1}'; else echo 0; fi
}

gb() { awk -v k="$1" 'BEGIN { printf "%.1f GB", k / 1048576 }'; }

# Newest mtime of the build outputs under a native-target dir (profile dirs and
# their fingerprint dirs; walking every file of 100 GB would be slow).
newest_build_mtime() {
  local root=$1 best t d
  best=$(mtime "$root") || best=0
  while IFS= read -r d; do
    t=$(mtime "$d") || continue
    if ((t > best)); then best=$t; fi
  done < <(find "$root" -maxdepth 6 -type d \( -name .fingerprint -o -name debug -o -name release \) 2>/dev/null)
  echo "$best"
}

# cargo-sweep command: pinned here and run through mise, so no global tool or mise.toml entry changes.
sweep_cmd() {
  if command -v mise >/dev/null 2>&1; then echo "mise exec cargo:cargo-sweep@0.8.0 -- cargo sweep"; fi
}

# KiB cargo-sweep reports in its "Would clean"/"Cleaned" lines.
sweep_kb() {
  awk '/(Would clean|Cleaned):? / {
         for (i = 1; i <= NF; i++) if ($i ~ /^[0-9.]+$/ && $(i + 1) ~ /^(B|KiB|MiB|GiB|TiB)$/) {
           m = ($(i + 1) == "B") ? 1 / 1024 : ($(i + 1) == "KiB") ? 1 : ($(i + 1) == "MiB") ? 1024 : ($(i + 1) == "GiB") ? 1048576 : 1073741824
           t += $i * m; break
         }
       } END { printf "%d", t }'
}

stray_kb=0
sweep_total_kb=0
trim_kb=0

# Build-output hygiene of a lane that is kept. Skipped while the lane is in use.
lane_hygiene() {
  local lane=$1 name=$2 busy kb nt newest idle d out sw flag
  busy=$(lane_busy "$lane")
  if [[ -n $busy ]]; then echo "  $name: build output untouched, in use by pid $busy"; return; fi
  # A top-level target/ is a stray cargo build (plain `cargo` without a target dir).
  if [[ -d $lane/target && -z $(git -C "$lane" ls-files -- target) ]]; then
    kb=$(size_kb "$lane/target")
    stray_kb=$((stray_kb + kb))
    if [[ $dry == 1 ]]; then echo "  $name: would delete stray target/ ($(gb "$kb"))"
    else rm -rf "$lane/target"; echo "  $name: deleted stray target/ ($(gb "$kb"))"; fi
  fi
  # .nx/target held an old check-desktop-clean build; nothing writes there now.
  if [[ -d $lane/.nx/target ]]; then
    kb=$(size_kb "$lane/.nx/target")
    stray_kb=$((stray_kb + kb))
    if [[ $dry == 1 ]]; then echo "  $name: would delete stray .nx/target/ ($(gb "$kb"))"
    else rm -rf "$lane/.nx/target"; echo "  $name: deleted stray .nx/target/ ($(gb "$kb"))"; fi
  fi
  nt=$lane/dist/native-target
  [[ -d $nt ]] || return 0
  if [[ -n $trim_idle ]]; then
    newest=$(newest_build_mtime "$nt")
    idle=$(((now - newest) / 86400))
    if ((idle >= trim_idle)); then
      kb=$(size_kb "$nt")
      trim_kb=$((trim_kb + kb))
      if [[ $dry == 1 ]]; then echo "  $name: would delete dist/native-target, idle ${idle}d ($(gb "$kb"))"
      else rm -rf "$nt"; echo "  $name: deleted dist/native-target, idle ${idle}d ($(gb "$kb"))"; fi
      return 0
    fi
  fi
  sw=$(sweep_cmd)
  if [[ -z $sw ]]; then echo "  $name: mise not found, no sweep"; return 0; fi
  flag=""
  if [[ $dry == 1 ]]; then flag="--dry-run"; fi
  kb=0
  # Each cargo target dir (one per generated core and variant) holds .rustc_info.json.
  while IFS= read -r d; do
    d=$(dirname "$d")
    out=$(cd "$lane" && CARGO_TARGET_DIR=$d $sw --time "$sweep_days" $flag . </dev/null 2>&1) || true
    kb=$((kb + $(printf '%s\n' "$out" | sweep_kb)))
  done < <(find "$nt" -maxdepth 4 -name .rustc_info.json 2>/dev/null)
  sweep_total_kb=$((sweep_total_kb + kb))
  if [[ $dry == 1 ]]; then echo "  $name: would sweep $(gb "$kb") unused for ${sweep_days}d from dist/native-target"
  else echo "  $name: swept $(gb "$kb") unused for ${sweep_days}d from dist/native-target"; fi
}

# Look at the Herdr spaces whose folder is the lane or inside it (herdr-app ls; never by name or prefix).
# Sets HERDR_SPACES (their ids) and HERDR_BLOCK (why the lane must stay, "" when every terminal is an
# idle shell). Closing a space kills all its terminals, so a terminal that runs an agent or program
# (app set, sub-agents, a foreground that is no shell, a shell with a child) blocks, and so does one
# that cannot be classified (`hc get` is the only source of a plain terminal's foreground process).
HERDR_SPACES=""
HERDR_BLOCK=""
herdr_inspect() {
  local a=$1 b=$2 ls rows sp t app sub got name pid
  HERDR_SPACES=""; HERDR_BLOCK=""
  command -v herdr-app >/dev/null 2>&1 || return 0
  # Installed but unreadable: the space state is unknown, and a closed space kills live sessions.
  local unknown="Herdr state unknown (herdr-app ls failed or gave nothing parseable)" tmo=""
  if command -v timeout >/dev/null 2>&1; then tmo="timeout 20"; elif command -v gtimeout >/dev/null 2>&1; then tmo="gtimeout 20"; fi
  if ! ls=$($tmo herdr-app ls </dev/null 2>/dev/null) || [[ -z $ls ]]; then HERDR_BLOCK=$unknown; return 0; fi
  if command -v jq >/dev/null 2>&1 && ! printf '%s' "$ls" | jq -e 'type == "object"' >/dev/null 2>&1; then
    HERDR_BLOCK=$unknown; return 0
  fi
  if ! command -v jq >/dev/null 2>&1 || ! rows=$(printf '%s' "$ls" | jq -r --arg a "$a" --arg b "$b" '
      .spaces[]? | select(.machine == null and (.folder | type) == "string"
        and (.folder == $a or .folder == $b or (.folder | startswith($a + "/")) or (.folder | startswith($b + "/"))))
      | .id as $s | [.tabs[]?.terminals[]?] as $t
      | if ($t | length) == 0 then [$s, "-", "-", "0"]
        else $t[] | [$s, .terminal, (.app // "-"), ((.sub_agents // []) | length | tostring)] end | @tsv' 2>/dev/null); then
    HERDR_BLOCK="open Herdr space; close it to let prune remove the lane (cannot read the Herdr listing)"
    return 0
  fi
  while IFS=$'\t' read -r sp t app sub; do
    [[ -n $sp ]] || continue
    case " $HERDR_SPACES " in *" $sp "*) ;; *) HERDR_SPACES="$HERDR_SPACES${HERDR_SPACES:+ }$sp" ;; esac
    [[ $t != - ]] || continue
    [[ -z $HERDR_BLOCK ]] || continue
    if [[ $app != - ]]; then HERDR_BLOCK="in use: Herdr terminal $t runs $app"; continue; fi
    if [[ $sub != 0 ]]; then HERDR_BLOCK="in use: Herdr terminal $t has sub-agents"; continue; fi
    got=""
    if command -v hc >/dev/null 2>&1; then
      got=$(hc get "$t" </dev/null 2>/dev/null | jq -r '[.foreground.name // "", (.foreground.pid // "" | tostring)] | @tsv' 2>/dev/null) || got=""
    fi
    name=${got%%$'\t'*}; pid=${got#*$'\t'}
    if [[ -z $name || -z $pid || $pid == *[!0-9]* ]]; then
      HERDR_BLOCK="open Herdr space; close it to let prune remove the lane (terminal $t cannot be classified)"
    elif ! is_shell "$name"; then
      HERDR_BLOCK="in use: Herdr terminal $t runs $name"
    elif has_children "$pid"; then
      HERDR_BLOCK="in use: Herdr terminal $t has a shell with a running child process"
    fi
  done <<<"$rows"
}

# The lane's run directory in the shared out/ (created by lane.sh).
lane_run_dir() { echo "$main/out/runs/lanes/$1"; }

removed=0
kept=0
close_failed=0
seen=" "
while IFS= read -r lane <&3; do
  [[ -n $lane ]] || continue
  lane_listed=$lane
  lane=$(resolve "$lane")
  # Only direct children of the lanes directory.
  [[ $lane == "$lanes_dir"/* ]] || continue
  name=${lane#"$lanes_dir"/}
  [[ $name != */* ]] || continue
  if [[ ${#only[@]} -gt 0 ]]; then
    hit=0
    for o in "${only[@]}"; do if [[ $o == "$name" ]]; then hit=1; fi; done
    if [[ $hit == 0 ]]; then continue; fi
  fi
  seen="$seen$name "
  if [[ ! -d $lane ]]; then
    echo "kept $name: directory is missing (run git worktree prune)"; kept=$((kept + 1)); continue
  fi
  branch=$(git -C "$lane" symbolic-ref -q --short HEAD || true)
  reason=$(keep_reason "$lane")
  if [[ -n $reason ]]; then
    echo "kept $name: $reason"; kept=$((kept + 1))
    lane_hygiene "$lane" "$name"
    continue
  fi
  idle_days=$(((now - $(newest_mtime "$lane")) / 86400))
  herdr_inspect "$lane" "$lane_listed"
  spaces=$HERDR_SPACES
  if [[ -n $HERDR_BLOCK ]]; then echo "kept $name: $HERDR_BLOCK"; kept=$((kept + 1)); continue; fi
  rundir=$(lane_run_dir "$name")
  if [[ $dry == 1 ]]; then
    echo "would remove $name (branch ${branch:-none}, idle ${idle_days}d)"
    if [[ -d $rundir ]]; then echo "  would delete $rundir"; fi
    for sp in $spaces; do echo "  would close Herdr space $sp"; done
    removed=$((removed + 1)); continue
  fi
  if ! git -C "$main" worktree remove "$lane" </dev/null; then
    echo "kept $name: git worktree remove failed"; kept=$((kept + 1)); continue
  fi
  note=""
  if [[ -n $branch ]]; then
    if ! git -C "$main" branch -d "$branch" >/dev/null 2>&1 </dev/null; then note="; branch $branch kept: git refuses a safe delete"; fi
  fi
  git -C "$main" worktree prune </dev/null || true
  rm -rf "$rundir"
  for sp in $spaces; do
    if ! herdr-app do space.close --id "$sp" --confirmed true </dev/null >/dev/null 2>&1; then
      note="$note; Herdr space $sp not closed"
      echo "WARNING: could not close Herdr space $sp of removed lane $name; close it by hand"
      close_failed=1
    fi
  done
  echo "removed $name (branch ${branch:-none}, idle ${idle_days}d)$note"
  removed=$((removed + 1))
done 3< <(printf '%s\n' "$listing" | awk '/^worktree / { print substr($0, 10) }')

for o in ${only[@]+"${only[@]}"}; do
  case $seen in *" $o "*) ;; *) echo "kept $o: no such lane"; kept=$((kept + 1)) ;; esac
done
if [[ $dry == 1 ]]; then verb="would remove"; else verb="removed"; fi
echo "$verb $removed, kept $kept"
if [[ $dry == 1 ]]; then verb="would free"; else verb="freed"; fi
echo "$verb: stray target/ $(gb "$stray_kb"), sweep $(gb "$sweep_total_kb"), trim-idle $(gb "$trim_kb")"

# The shared out/ run stores (tools/devtools/clean_runs.py; docs/LANES.md "Run directories and stores in out/"):
# old dated run dirs, run-devreload-* dirs, cells/ files and dead-process image dirs. --dry-run only lists.
if [[ ${#only[@]} -eq 0 ]]; then
  clean_args=(--runs-days 14)
  if [[ $dry == 0 ]]; then clean_args+=(--yes); fi
  # Its stderr stays visible; a refusal or failure is a warning in the summary and does not abort the prune.
  clean_rc=0
  (cd "$main" && uv run python -m tools.devtools.clean_runs "${clean_args[@]}") || clean_rc=$?
  if [[ $clean_rc != 0 ]]; then
    echo "WARNING: clean_runs refused or failed (exit $clean_rc, see stderr above); the out/ stores were not cleaned" >&2
    echo "warnings: 1 (out/ cleanup skipped)"
  fi
fi
if [[ $close_failed == 1 ]]; then exit 1; fi
