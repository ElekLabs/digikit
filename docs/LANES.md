# Lanes: disk use and cleanup

How to retire idle lane builds, remove finished lanes and keep the disk from filling (`tools/devtools/lane.sh`, `mise run clean:runs`). Creating a lane and working in one: AGENTS.md "Worktrees".

## Retiring idle lane builds

Use `git worktree list` to choose a lane that is not in use. From that
worktree, list its build output and find the concrete Cargo targets:

```sh
du -sh dist/native-target
find dist/native-target -name CACHEDIR.TAG -print
```

Choose a target directory from that list. For example, if the Workbench
ColdFire-profile build has a tag in `dist/native-target/nogen/cfprof`:

```sh
cargo clean --dry-run --target-dir dist/native-target/nogen/cfprof
# Once the lane is idle and the preview matches what you want:
cargo clean --target-dir dist/native-target/nogen/cfprof
```

Cargo requires the tag. The `dist/native-target` parent groups several Cargo
targets and is not itself a target directory. Cleaning a selected target leaves
the worktree, sources, plain `target/`, and the shared core, daemon and Nx stores
in place. The next local build may be cold on a shared-artifact miss. APFS
snapshots and clones can make the gain in free disk space smaller than the
reported output size.

## Stopping idle Nx daemons

Every lane runs its own Nx daemon (200 to 740 MB, plus file watching). It speeds up commands
in a lane in use (about 0.7 s CPU a command instead of 7.5 s) but outlives its agent.
`tools/devtools/lane.sh --idle [--dry-run]` stops the daemon of each lane under the lanes
directory that has no other user: no process besides that lane's Nx daemon and its plugin workers
has the lane in its command line, executable or working directory (an idle shell in the lane
counts as use). It prints one line per lane (`stopped`, `would stop` or `kept` with the pids)
and the memory freed. The main checkout and other processes are never touched. Nx starts a new
daemon on the next command, so it is safe to repeat. `--prune` also stops a daemon of a lane it
removes, so a daemon alone never keeps a merged lane. A `lane-worker` agent stops its lane's
daemon when it finishes.

## Removing finished lanes

`tools/devtools/lane.sh --prune [--days N] [--trim-idle DAYS] [--dry-run] [--only NAME]...` removes
lanes that are finished and lists every other lane with the reason it was kept.
`--only NAME` (repeatable) limits the run to these lanes. A lane goes at once,
with no idle wait, when all of these hold:

1. It is a worktree directly under the lanes directory (next to the main tree);
   the main worktree, `.claude/worktrees/*` and `/private/tmp/*` are never touched.
2. It is clean: `git status --porcelain` is empty (no untracked files that are not ignored).
3. It is merged: after `git fetch origin main`, its HEAD is an ancestor of `origin/main`.
4. It is not in use: no process other than an idle shell (one with no child process)
   has the lane in its command line, executable or working directory. An Nx daemon
   of the lane does not count; it is stopped first (`node_modules/.bin/nx daemon --stop`)
   and the check runs again. The pruner never removes a lane that is its own working
   directory or that of any ancestor process.
5. Its Herdr terminals are idle: every terminal of a space whose folder is the lane
   (or inside it) is a plain shell without a child process. A terminal with an `app`
   (claude-code, ...), sub-agents, a foreground program such as `node`, `cargo` or an
   editor, or a shell with a child keeps the lane. The foreground comes from `hc get`;
   a terminal it cannot classify keeps the lane too ("open Herdr space; close it to let
   prune remove the lane"). Closing a space kills every terminal in it.
6. It has work of its own: `lane.sh` records the commit it created or reset the lane at
   in `<worktree gitdir>/lane-base`. Prompt removal needs HEAD to differ from it. A lane
   with no commits of its own, or with no `lane-base` (made before it existed), is
   an empty branch at some commit of `origin/main`, so rule 3 holds before any work
   starts. It stays until untouched `--days` days (default 1), measured by the newest
   mtime of the worktree gitdir's `index`, `HEAD` and `logs/HEAD` and of the lane
   directory.

Own commits (rule 6) are non-merge commits on the lane's own first-parent chain after
`lane-base` that are not on `origin/main`'s first-parent chain. PR commits that arrive
by merging `origin/main` into the lane are not the lane's own. This repo lands PRs as
merge commits, so a branch that was squash- or rebase-merged is never selected by the
merged rule (its commits are not in `origin/main`); remove such lanes by hand.

The rules in short:

- Only direct children of the lanes directory; clean; not in use; HEAD an ancestor of
  `origin/main`.
- Never with unmerged commits: HEAD an ancestor of `origin/main` (both rules), and a
  remote-tracking `origin/<branch>`, when one exists, also an ancestor ("unmerged commits
  on origin/<branch>"). A detached HEAD has no branch, so only the HEAD check applies.
- At least one own commit has landed, else the lane waits `--days` idle days.
- Any Herdr terminal running an agent or program, or one that cannot be classified,
  keeps the lane. If `herdr-app` is installed but `herdr-app ls` fails, times out or
  is unparseable, every lane is kept ("Herdr state unknown"). Without `herdr-app`
  there are no spaces.
- A failed `git fetch origin main` aborts the run with nothing removed (exit 1).
- `LANE_PRUNE_NO_PROC_SCAN=1` is for the tests only: it turns the process checks off,
  prints a warning, and a real (non `--dry-run`) prune refuses it unless
  `LANE_PRUNE_TEST=1` (set by `tests/devtools/test_lane_prune.py`).

When unsure the lane is kept. A failed space close prints a `WARNING` line and makes
the run exit 1 after the other lanes are done.

A new lane per branch is the normal way: compiled crates come from kache and the
Nx cache, so nothing is lost by removing a lane. Removal takes the lane's own
leftovers and nothing shared:

- `git worktree remove` (never `--force`), which deletes its ignored files
  (`dist/`, `node_modules/`); `git branch -d` on the lane branch (kept with a
  note when git refuses); `git worktree prune`. Remote branches stay.
- `out/runs/lanes/NAME` in the shared main-tree `out/` (the run directory
  `lane.sh` makes). `out/` inside the lane is a symlink to the main tree's, so
  other run results are not the lane's and stay.
- The lane's Herdr spaces (rule 5), when `herdr-app` and `jq` are on `PATH`: the local
  spaces whose folder is the lane path or inside it are closed with
  `herdr-app do space.close`. No match, no `herdr-app`: skipped silently.

Run `--dry-run` first; it changes nothing and lists the run directory and Herdr
spaces it would remove:

```text
$ tools/devtools/lane.sh --prune --dry-run
kept bootscreen-transfer: not merged into origin/main
kept deps: uncommitted or untracked files
would remove old-fix (branch lane/old-fix, idle 2d)
  would delete /path/to/out/runs/lanes/old-fix
  would close Herdr space sp7c87f0...
...
would remove 1, kept 40
```

A real run prints `removed NAME (branch B, idle Nd)` per lane.

### Disk hygiene of kept lanes

A lane that is kept is not left to grow. For every kept lane that no process
uses (the same check as rule 4, without stopping an Nx daemon), `--prune`:

- **Sweeps** `dist/native-target`: `cargo sweep --time 7` runs on each Cargo
  target directory in it (every directory with a `.rustc_info.json`: one per
  generated core and variant) and removes artifacts not used for 7 days. The
  warm build stays, so no cold rebuild. The script runs
  `mise exec cargo:cargo-sweep@0.8.0` (installed on first use; no `mise.toml`
  entry).
- **Trims idle builds** with `--trim-idle DAYS`: when the newest build output
  of the lane (profile and fingerprint directories under `dist/native-target`)
  is older than DAYS, the whole `dist/native-target` is deleted; the lane's next
  build is cold.
- **Deletes a stray top-level `target/`**. Real builds go to
  `dist/native-target` (`node tools/nx/rust-env.mjs`); run plain `cargo`
  through it or with `--target-dir`. A stray `.nx/target/` (an old
  `check-desktop-clean` build dir; that target now builds into the
  shared `prod` dir of `rust-env.mjs --gen`) is deleted the same way.

`--dry-run` prints each step with its size and deletes nothing; a lane in use is
reported and skipped. The last line totals the space per category:

```text
$ tools/devtools/lane.sh --prune --dry-run --trim-idle 7
kept cap-fix: idle 1d, under 7d
  cap-fix: would sweep 1.6 GB unused for 7d from dist/native-target
...
would remove 0, kept 40
would free: stray target/ 16.0 GB, sweep 40.2 GB, trim-idle 120.3 GB
```

## Core object sidecars in a lane

The `build/*.dko.prov.json` sidecars of the core objects are ignored build output, not committed, so a lane has none to commit and merging
main never conflicts on them ([objects store](LAYOUT.md#the-objects-store)). The objects and sidecars in a lane's tree come from its own
`patchkit build` or from the store, by the objects index of the lane's merge base with `origin/main`: after `git fetch origin main`,
`patchkit objects fetch` fills the tree without toolchains, and fails loudly when the lane changed a source that can change an object
(build it, or take the CI artifact of the pull request). A lane created before this change that still tracks sidecars merges main, then runs
`tools/devtools/drop-sidecars.sh` (`--dry-run` lists them; repeating it does nothing), and commits.

## Run directories and stores in `out/`

`out/` is shared by all lanes (a lane's `out/` is a symlink to the main tree's).
`mise run clean:runs` (`tools/devtools/clean_runs.py`) cleans the temp dir as
described in [TESTING.md](TESTING.md#commands); with `-- --runs-days N` it also lists the
dated run directories (`YYYYMMDD-...`, one or two levels below `out/runs` and
`out/native/runs`) not modified for N days, and `-- --yes` deletes them. The
age option is off by default and a directory a running `digi-emud` or node
process uses is skipped. With `--runs-days N` the pass also lists the undated
tool output of `out/runs/patchkit`: `run-devreload-*` directories, `cells/*` files and `card-content/*` entries (the
[card folders](TESTING.md#card-folders); their time is the last use) not modified for N days,
and the dead-process directories of `out/runs/.cache/images/<pid>` (process
gone, a day old; the current process's own is never listed). `samples/` is read
back by tests and stays. `lane.sh --prune` runs
`clean_runs --runs-days 14 --yes` at its end (`--dry-run` omits `--yes`; not
with `--only`).

The caches of the patchkit harness have caps, kept by `tools/devtools/size_cap.py`
(least recently used first by newest mtime, entries newer than a grace period
stay):

| Store | Variable | Default | Grace |
| --- | --- | --- | --- |
| `out/cache/digikit/cards/*.img` (`DIGIKIT_CACHE`) | `DIGI_DIGIKIT_CACHE_MAX_GB` | 8 | 6 h, and the card just written |
| `out/runs/.cache/patched/<key>` | `DIGI_PATCHED_CACHE_MAX_GB` | 30 | 2 h |

`0` turns a cap off; a value that is not a number prints one warning on stderr
and the default applies. Sizes count allocated blocks (`st_blocks`; the patched
cache counts file sizes, as before), so an APFS clone counts at its full size
and a cap may evict more than the space really held. The digikit cards are
capped after a new card is written; the patched cache once per harness process.

The age rule is the guarantee of `clean_runs`: an entry (a dated run directory,
`run-devreload-*`, a `cells/*` file, a `card-content/*` entry, a temp `digi-*` directory, a dead-pid image
directory) is deleted only when the newest mtime anywhere inside it, files and
directories, links not followed, is older than the limit. The scan of running
`digi-emud`, node and python processes (command line and working directory,
resolved through symlinks, a relative token against the process's own working
directory; with an unknown one only absolute tokens count) is best effort on top:
a match skips the entry, `lsof` gaps are tolerated, and `--yes` refuses (exit 2)
only when `ps` lists nothing, not even the process itself. The remaining risk is
a process that holds a run directory without changing anything in it for the whole
limit. `lane.sh --prune` shows a refusal or failure of this pass as a warning in
its summary and goes on.

The patched-image snapshot store (`out/native/run/patched`, or
`DIGI_SNAPSHOT_DIR`) has a size cap: the daemon marks an entry used when it
restores it and, after it publishes a new entry, deletes the least recently used
ones until the store is under `DIGI_SNAPSHOT_MAX_GB` (default 5, `0` for no cap).
The new entry is never deleted.
