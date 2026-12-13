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

## Removing finished lanes

`tools/devtools/lane.sh --prune [--days N] [--trim-idle DAYS] [--dry-run] [--only NAME]...` removes
lanes that are finished and lists every other lane with the reason it was kept.
`--only NAME` (repeatable) limits the run to these lanes. A lane goes only when
all five rules hold:

1. It is a worktree directly under the lanes directory (next to the main tree);
   the main worktree, `.claude/worktrees/*` and `/private/tmp/*` are never touched.
2. It is clean: `git status --porcelain` is empty (no untracked files that are not ignored).
3. It is merged: after `git fetch origin main`, its HEAD is an ancestor of `origin/main`.
4. It is idle for at least N days (default 7): the newest mtime of the worktree
   gitdir's `index`, `HEAD` and `logs/HEAD` and of the lane directory itself.
5. It is not in use: no process has the lane in its command line or working
   directory. An Nx daemon of the lane does not count; it is stopped first
   (`node_modules/.bin/nx daemon --stop`) and the check runs again.

A pruned lane loses its ignored files too (`dist/`, and `out/` run results and
logs): copy anything you need out of `out/runs/` first. A warm lane reset to main
and untouched for N days is pruned by design; it costs a cold build when the
name is used again. Use a larger `--days` to keep warm lanes longer.

Removal runs `git worktree remove` (never `--force`), `git branch -d` on the
lane branch (kept with a note when git refuses) and `git worktree prune`. Remote
branches stay. Run `--dry-run` first; it changes nothing:

```text
$ tools/devtools/lane.sh --prune --dry-run
kept bootscreen-transfer: not merged into origin/main
kept cap-fix: idle 1d, under 7d
kept deps: uncommitted or untracked files
...
would remove 0, kept 40
```

A real run prints `removed NAME (branch B, idle Nd)` per lane. A pruned lane
costs a cold build (about 25 minutes) when its name is used again.

### Disk hygiene of kept lanes

A lane that is kept is not left to grow. For every kept lane that no process
uses (the same check as rule 5, without stopping an Nx daemon), `--prune`:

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

## Run directories and stores in `out/`

`out/` is shared by all lanes (a lane's `out/` is a symlink to the main tree's).
`mise run clean:runs` (`tools/devtools/clean_runs.py`) cleans the temp dir as
described in [TESTING.md](TESTING.md#commands); with `-- --runs-days N` it also lists the
dated run directories (`YYYYMMDD-...`, one or two levels below `out/runs` and
`out/native/runs`) not modified for N days, and `-- --yes` deletes them. The
age option is off by default and a directory a running `digi-emud` or node
process uses is skipped. With `--runs-days N` the pass also lists the undated
tool output of `out/runs/patchkit`: `run-devreload-*` directories and `cells/*` files not modified for N days,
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
`run-devreload-*`, a `cells/*` file, a temp `digi-*` directory, a dead-pid image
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
