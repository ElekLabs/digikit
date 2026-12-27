# test-support

The device-test harness (`packages/test-support/src`: `emulator/`, `rig/`, `card/`, `safety/`, `guest/`, `session.ts`, `fakes/`). Writing and running device tests: [docs/TESTING.md](../../docs/TESTING.md).

## Session, snapshot and card caches of device tests

The patchkit harness shares boot snapshot pairs in `out/runs/.cache/patched`. The first harness call of a process
caps it at 30 GB (`DIGI_PATCHED_CACHE_MAX_GB`): it removes the oldest entries first by last write time and never an
entry written in the last 2 hours, so concurrent runs and lanes keep what they use. The harness cannot tell which
entry the daemon restored, so a reused but old entry can go and is rebuilt on its next use (about 13 s). `cards-store`
(a few entries) has no cap.

Device sessions run in a claimed `dist/session-cache/<key12>/<device>-<n>` (per worktree, gitignored).
`<key12>` is the first 12 characters of the daemon build key (the directory name of the binary in
`<git dir>/emud-cache/<dev>/<key>/`): a boot snapshot has no version, so a new daemon build must not read the
snapshots of an older one. A daemon from another place (a custom `DIGI_EMUD_<DEV>`) uses
`dist/session-cache/<device>-<n>`, or for the card and fx fixtures a fresh temp dir. A vitest worker process
claims the first free `<n>` with a pid lock file (`<device>-<n>.lock`) and keeps it until it exits; later
processes reuse the dir. The boot snapshots are not in the run dir: all run dirs of a daemon build and device, in all
worktrees, share `<git dir>/snap-cache/<store key>/<device>` (the daemon's `DIGI_SNAPSHOT_DIR`; `DIGI_SNAP_STORE` replaces
`<git dir>/snap-cache` for host tests). An entry is named by its content key (firmware, card identity, DSP state). The card identity
is the card's content id (`card.key` next to `card.img`, written by `cachedCard`), its length and the sha256 of its `overlay.bin`: no path
and no mtime, so the same card gives the same key in every worktree. A card without `card.key` falls back to path and mtime and can
only miss. The store key is `guest-<guest key>-f<snapshot format>` (`snapshot-key.ts`): the guest key is `dist/bytes/daemon-guest-<device>.key` of the daemon listed in `dist/daemons.json` (the daemon key without host plumbing), the format is `snapshot.version` of `packages/emulator/control/contract-pins.json` (`SNAPSHOT_FORMAT`). So a build that changed only host plumbing restores the snapshots of the build before it. Without either, or for a daemon that is not the listed one, the store key is the daemon build key. A card boots cold once per store key and any later file, run or worktree restores it (about 0.2 s). Concurrent loads of one entry boot it once too: a cold boot that will publish takes a boot lock (`.<entry>.booting` in the store, written with pid, host and start time); another process finds the lock, waits for the entry and restores it, and its load report says `boot_wait`. The holder touches the lock file as its boot advances (every 3 s at most, from the boot's progress report); a waiter keeps waiting while the file's mtime is fresh and takes the lock over when it has not changed for 60 s (`STALE_S`) or at once when the pid is gone. `DIGI_SNAPSHOT_BOOT_WAIT_S` (unset: no cap) only caps a whole wait, which then boots without the lock; `start: cold` takes none. A coupled cold boot
writes its pair into a `.tmp-*` dir of the store and publishes it with one directory rename; the first writer of a stem wins. A claim
prunes the whole `snap-cache` to 20 GiB (`SNAPSHOT_CAP_GIB_DEFAULT` in `packages/test-support/src/emulator-config.ts`; env `DIGI_SNAP_CAP_GIB` overrides it), oldest entries
first (a hit touches its entry), at most every 10 minutes. An entry used in the last 2 hours is never pruned. Entries are removed by
renaming them aside first. A file that fails removes the entries of its own cold boots that had not passed the post-boot checks of a baseline reload (`Session.unverifiedSnapshots`); a boot that passed them stays published, whatever fails in a test or hook after it. The setup hooks of a rig are bounded by emulator progress (the no-progress watchdog, 120 s without progress), not wall time; Vitest's hook timeout is a high backstop. Migration: `rm -rf dist/session-cache/*/snapshots`
frees the old per-worktree stores. The card
and fx fixtures claim a dir when their daemon starts (not at collection), empty everything but `cards/`, and release it when the session closes. A file with a failed test or a failed post-close safety check
renames its dir to `<dir>.failed-<time>` (the newest 2 per device stay), so the next claim boots cold: a snapshot
of a boot that failed a check would otherwise pass the next run. A `.dirty` marker, written at the claim and removed by a clean release, does the same for a killed or timed-out run. Only the newest 2 `<key12>` dirs of each device stay.
Cards that the fixtures build (`cardRig`, the fx presets) are content-named: `dist/session-cache/cards/<key>/`
holds `card.img` and `overlay.bin`, read-only. The key is a hash of the spec, the bytes of every input file
(`.dkm`, `.syx`, the settings tool), the plusdrive binary, the system package, `devices/*.toml` and a format version in
`packages/test-support/src/card/card-cache.ts`. Regression fixtures and the Workbench reference CLI use the same [base-image builder](../workbench-core/src/node/card-image.ts). It assembles the seed and invokes PlusDrive, which writes the verified filesystem superblock. The regression wrapper owns its selection overlays, injected sectors and alternate boot paths. Every card carries the system package `digikit/system.dksp` (built by the Nx target `core/runtime:package`, a dependency of every device target). `buildCard` installs it, including on a copied `folder` card. `systemPackage: false` leaves it off for a test of a card without it. The FX seed cards use the same installer. A changed package or builder changes the card key and boot snapshot identity. A test that lists the store expects the package in the listing (`SYSTEM_PACKAGE_STORE_PATH`, `systemPackageFiles()`). `card.key` holds this key. Equal inputs give the same content id, so the daemon's
snapshot key matches and a baseline reload restores the snapshot (0.2 to 1.5 s) instead of a cold boot
(14 s DT2, 38 s DN2). A card built on a `base` outside the cache (a card after the guest's writes) is built in a
fresh dir and always boots cold. Eviction runs when a fixture claims its run dir: only the newest 32 card dirs
stay (a load touches a dir; one used in the last 2 hours stays). Fx presets with a `seed-card` settings step are built in the run dir, not cached. Delete `dist/session-cache/cards` to rebuild.
A fresh rig with `fresh: true` or `mirror` uses a fresh temp dir (`packages/test-support/src/device/live-session.ts`).
Live patched sessions (`liveSessionFiles`, used by the fresh rig of `runtimeTests`, the conformance loads and the input adapter) that boot start on a cached card of `live-card.ts`: the empty store, the sample folder `out/runs/patchkit/samples` with the boot project (a device whose `[capabilities] card` is `path-fs`; the folder goes to `plusdrive build` as it is, the scan `card.load` uses; it is a folder for the sounds that all lanes share, and `buildCard` puts the system package of this checkout over any package in it, [testing](../../docs/TESTING.md) "Card folders"), and a selection record whose `stable_blocks` is 1500 (1 s of DSP blocks, `LIVE_STABLE_BLOCKS`). The runtime's default stable period is 30 s, so a test that boots three times quickly (transfer, lfo) would otherwise reach the safe-mode threshold. The period counts from the first UI-loop pass and the record keeps it through every later selection (`next_record`). Tests of the real 30 s rule build their own cards (`safe-mode`, `boot-restart`). `stableBlocks: 0` gives a test of the boot counter the runtime's 30 s (fault-trace-dt2). `blankCard: true` (the card-guard test of the stock initialisation) leaves the card to the daemon. Sessions with `runtime.reuse` return before the card step and restore a booted snapshot, so they keep the card of that snapshot. `SessionOptions.cardImage` hands the daemon a built image at `firmware.load` (instead of `card.load` of a folder).
A file whose rig has `lifecycle: 'reusable'` (the FX suites, `cardRig`) shares one session between its tests. A failure stays local: the failed test closes the session (diagnostics kept), and the next test starts a fresh session (one extra boot, only after a failure).
