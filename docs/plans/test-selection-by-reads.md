# Plan: select and key device tests by what they load

Status: draft for Em's decision, 2026-12-03 (updated 2026-12-05). Written by the workbench-lifecycle session
(digitakt2-f3) from three read-only investigations and the test-architecture session's own issue list. A fresh
session actions it; read this file, AGENTS.md "Checks", and docs/TESTING.md before changing anything.
Note, deleted 2026-12-14 (chore/test-plan-finish): the rotation slice and the rotating extra runs mentioned below no longer exist; the milestone full run is the safety net.
Updated 2026-12-05 by the test-speed session (digitakt2-e1), which actions it. Em agreed the order in section 7a.

## 1. Goal

Device tests are selected and cached by what they actually load, derived by tools, with nothing hand-maintained.
A change runs exactly the device tests it can reach on the devices it can reach, and everything else replays from the
Nx cache.

Done means:

- The device-half cache-hit rate is measured per week and rises from the 5.5% baseline (section 3).
- Over-selection cases stop being patched by hand in other sessions (section 9).
- No hand-maintained selection maps remain: `tools/nx/runtime-areas.json`, hand-written `implicitDependencies` used
  for selection, `READ_BY_TESTS` / `DRIVER_SUBJECT_FILES` / `SHARED_READS` and the fixed 25 constant are retired or
  replaced by derived data.

## 2. Vocabulary

- **Device half**: one device test file on one device, an Nx target `test-device--<file>--<dev>` (dev = dn2, dt2, st).
- **Gate**: `mise run test:all` = `node tools/nx/gate.mjs --level all`. It runs `nx affected` over the tier targets,
  then the device subset (`tools/nx/test-subset.mjs --gate`) for the changed areas plus the smoke set.
- **Smoke set**: the `gate-device-smoke` project's fixed halves (about 17).
- **Primary device**: the gate runs most halves on DN2 only, plus a rotation slice of other devices
  (`tools/nx/primary-device.mjs`). It's a cost choice and unrelated to the target being an emulator or hardware.
- **Full tier**: `mise run test:full` or `test:all -- --all-affected`: every affected half.
- **Read audit**: `tests/regression/read-audit-setup.ts`, switched on by `DIGI_READ_AUDIT=<dir>` (the gate sets it
  per run). It wraps Node `fs` in the test process and writes one JSON per test file to
  `out/runs/gate/<stamp>/reads/`: `{testFile, project, target, device, reads: [repo paths]}`.
  `tools/nx/read-audit.mjs` compares those reads with the declared inputs and reports (`warn`, the default; `fail`
  via `DIGI_GATE_READ_AUDIT=fail`). It records file paths only: not artifact bytes, and not what child processes
  read. The emulator daemon (`digi-emud`, Rust) is a child process. Device tests reach both the emulator and real
  hardware through `DkSession` in the same Node process, so host-side reads are recorded alike for both.
- **Recording / recorded read set**: in this plan, the read audit's per-test list of files, plus (new) the content
  digests of the artifacts behind them, stored per test and device and used for selection.
- **Guest key**: the test-architecture session's split of the daemon key (`tools/devtools/emud_key.py`
  `guest_key_of`, the engine's file list: digi-engine against digi-control) into what the emulated firmware can
  observe (guest) and host plumbing. A plumbing-only daemon edit then keeps device-test keys. Files:
  `dist/bytes/daemon-guest-<dev>.key`, `daemon-nodsp-guest.key`, full keys under `DIGI_DAEMON_KEY=full`.

## 3. Evidence (7 days, 2026-11-26 to 12-03, all worktrees)

Sources: the Nx task history of 41 worktree DBs (120,916 task rows), `out/runs/gate/*` (289 of 1,281 dirs have
`slots-trace.json`), per-test `tests.jsonl`, and one saved gate log.

| Measure | Value |
| --- | --- |
| Device task-minutes, share of all executed task-minutes | 77,240 of 98,309 (79%) |
| Device half executions | 4,991 (69,984 task-min) |
| Device-half cache-hit rate | 5.5% (291 replays) |
| Half minutes re-running the same half in the same lane | 51,019 (73%) |
| Failed half executions | 541 (3,358 task-min) |
| Emulator slot time waiting vs running | 19,376 vs 5,201 min (79% waiting) |
| Per-test records' coverage of device minutes | about 1% |

| Halves per run (one lane's cluster) | Runs | Task-min |
| --- | --- | --- |
| 1–4 | 62 | 1,010 |
| 5–16 | 50 | 4,852 |
| 17–40 | 25 | 7,786 |
| 41–100 | 14 | 16,995 |
| over 100 | 16 | 39,341 |

- **Distinct input hashes almost equal runs** for nearly every half (equiv--dt2: 67 runs, 63 hashes), so a half's
  inputs change almost every run. The top boot, settings, transfer and equiv halves stay at a 12–19% hit rate,
  because their keys hold shared runtime objects, firmware images and device-images.
- **One saved gate log** (lane usb-winusb, 2026-11-27, 78 changed files including core/runtime build objects): every
  owner line said "selects none", yet about 100 projects' halves ran (55 min). The change reached them through
  committed objects, not ownership.
- **Repeat failers**: lfo-reload--dn2 (42), shot-dn2-audio--dn2 (20), lfo-shape-output--dn2 (18), shot-peer st
  (18), project-reload--dn2 (13).
- **Producers that never cache**: patchkit:device-images (1,062 runs, 316 hashes, 0% hits) and patchkit:device-bytes
  (660 runs, 0%).
- **Longest single tests**: fx-routes-persist DN2 679 s, fx-kit-persist DT2 663 s, fx-bipolar DN2 613 s, shot-picker
  DT2 492 s.

The 7-day numbers are the baseline. Recompute them for every phase.

### Refresh, 2026-11-28 to 12-05 (all 109 worktrees)

- Executed total 88.9k task-min; `test-device` targets 51.2k (58%), cache hits 7.4%.
- Uncached or never-hitting producers and checks, minutes (hit rate): patchkit:cli 1,226 (0%), digi-control:daemons
  1,055 (0%), patchkit:device-images 744 (0%), tools:python-checks 885 (0%), workspace:fmt-check 862 (0%),
  tools:python-tests 695 (0%), digi-control:rust-tests 760 (0%), patchkit:rust-tests-integration 1,384 (1%),
  @digi/web:test-wasm 726 (9%), core/runtime:test-assembly 1,863 (60%).
- Per-test reporter sample (about 11% of device minutes): sharc 66%, zero 26%, cold 8% of test minutes. 10% of
  minutes are sharc-declared tests with no DSP use; `gate-history --tests` lists 16 such files.
- SHARC cost (from findings 07, 18, 39; not re-measured): coupled runs at about 0.94x real time, zero-DSP at 2.2x,
  ColdFire-only without SSI at about 17x; the DSP thread uses 1.4 to 2.0 host CPU-s per audio s (estimate: 60 to
  70% of a coupled run's host CPU).
- About 20% of slot run time is outside test bodies (boot, hooks, upload), estimate from 245 matched tasks.

## 4. How selection and caching work today (origin/main, 2026-12-03)

Three selectors combine:

1. **Nx affected**: every device-test project has implicit edges to patchkit, digi-control and devices, plus every
   module in its records (`tools/nx/module-dependencies.mjs:50-60`). An edit to patchkit, devices or digi-control
   makes 48–49 of 49 device projects affected; core/runtime makes 41. The gate runs `nx affected` for everything
   except `test-device` / `test-conformance` (`tools/nx/gate.mjs:70-75, 325`), and affected still decides `smoke`,
   `pins` and whether the smoke set joins (`smokeSelected`, `tools/nx/test-subset.mjs` ~142).
2. **`test:subset --gate`** (`baseSelection`, `tools/nx/test-subset.mjs` ~318), in order:
   - drop docs, provenance-only `.dko.json` diffs (`tools/nx/object-hash.mjs`), and files that only feed unchanged
     committed objects (`tools/nx/object-feeds.mjs`, now `explain.mjs`);
   - area selection (runtime-areas.json);
   - ownership (`tools/nx/device-owners.mjs`): owner project → its records and projects naming it in
     `implicitDependencies`; records listing a changed fixture; test files whose TypeScript import closure holds
     the file; `ports/fw` users and `devices/*.toml` → per-device halves.
   - Hub rule: a changed `.ts` imported by more than 25 device test files selects the smoke set plus the projects
     naming its owner (`device-owners.mjs:30, 187-205`). It fires even on additive exports.
   - Fan-out guard: more than 25 selected files stops the gate unless `--wide`. That's the same constant as the hub
     rule, with no relation to cost.
   - `narrowToPrimary` keeps DN2 halves, plus devices with changed port entries, `everyDevice` records, and the
     rotation slice (merge-base sha mod 4).
3. **`tools/nx/runtime-areas.json`**: a hand-kept glob → tests map for runtime/core, checked by a host test.

The cache key of every device half is one narrow key (`cache: true`, one target per file and device;
`tools/nx/device-tests.mjs:84, 120-150`; `deviceInputs` in `tools/nx/device-test-keys.mjs` ~385-516). A DN2 half
hashes:

- the JS toolchain (`device-test-keys.mjs:106`);
- `node tools/nx/device-inputs.mjs` (:107). It loops over all `CELLS` (`device-inputs.mjs:101`), so **DT2's firmware
  and ready-dir hashes are in DN2 keys**;
- `config/emulator.json` and about 12 env vars;
- `devices/**/*.toml`, `ports/*.toml` and **`ports/fw/**/*.toml`** (`SHARED_READS`, :41-45). Other devices' files
  are excluded by `OTHER_DEVICE_FILES`, but `ports/fw` is shared by all devices and stays in;
- `dist/bytes/images-dn2.sha256` and the daemon test key (`MERGE_BYTES`, :150). The daemon key
  (`tools/devtools/emud_key.py:41-74`) hashes, as **source text**: all of `packages/emulator/**`, the dk* crates,
  `ports/*.toml`, `ports/fw/**`, `runtime/core/abi.toml`, `runtime/core/abi/src`, `sdk/sdk.toml`, `sdk/proto/**`
  and `tests/scenarios/*.json`. The guest key work changes this (section 8);
- declared packs and ports, as `dependentTasksOutputFiles` on dist outputs;
- the import closure of the test plus `setup-temp.ts`, `HARNESS_DIRS` and 13 `DRIVER_SUBJECT_FILES`;
- `patchkit-test-<dev>.key` when the test is patchkit-live.

Every device target `dependsOn` the same producers (`device-tests.mjs:52`): `patchkit:cli`, the daemons,
`build-objects` of `tag:acceptance-image`, `device-images`, `device-bytes`, `pack-verdicts` and
`core/runtime:package`. `pack` is `cache: false` (`tools/nx/module-build.mjs:118, 191, 237`), as are
`device-images` and `device-bytes`, so they rebuild on every run even when their bytes stay the same.

Nx limit to respect (from the test-architecture session): a dependent is marked affected through any affected
dependency, so "a cached binary task plus a separate key task" doesn't narrow anything. Split tasks only where the
dependency edge itself narrows.

### Recent selection fixes and their kind

- **Structural:**
  - #929: docs, tests and `project.json` are not inputs.
  - #920: device-scoped inputs for device files.
  - Object-gated selection (02ee67c9c).
  - The hub rule (608318db4).
  - Primary device plus rotation (3265de132, 74e1d1b24).
  - One narrow key per test, no twins (#905).
  - #935: concern projects; ownership with no leaf is an error.
  - #936: build-objects cached.
  - #933: feature-gated tests built.
- **One-off patches:**
  - #909: two false edges.
  - #922: smoke names.
  - #942: a full-tier-only record is skipped.
  - b328e9343: "no comment edits in patchkit".
  - 12d3d9281: host C inputs added.
  - ce257675a: `ports/fw` declarations added as inputs.

## 5. Root causes

1. **Hand-maintained selection maps**: runtime-areas.json; `implicitDependencies` plus records' subjects;
   `READ_BY_TESTS`, `DRIVER_SUBJECT_FILES` and `SHARED_READS`. Each drifts, needs its own audit, and is widened by
   hand when a gap bites.
2. **Keys hash sources, not built bytes.** The daemon and patchkit keys hash source text: a comment or refactor
   re-keys every device test. A byte-identical regenerated artifact still reruns its uncached producers.
3. **Inputs shared by all devices sit in every device key**: `ports/fw/**`, the non-scoped `device-inputs.mjs`, the
   ABI and SDK via the daemon key. A Syntakt-only edit re-keys DN2 tests. Selection (`portEntries`) is more precise
   than the key, so the two disagree.
4. **Coarse nodes fan out**:
   - one runtime package object (`runtime/core/build/package.dko.json`, 38 device files);
   - the ABI (`runtime/core/abi`, which every service links);
   - every device project's edges to patchkit, digi-control and devices.
5. **Uncached heavy producers** (pack, device-images, device-bytes) turn over-selection into real minutes and slot
   queueing.
6. **No record of decisions**: the gate prints changed files, owner, hub and selection lines to stdout only.
   Nothing persists them, so no fix can be measured.
7. **SHARC where it isn't needed.** Many device tests declare `dsp: 'sharc'` only because they load a module with a
   DSP part (the zero peer never acknowledges a DSP transfer, docs/TESTING.md 'zero'), or by habit. They pay the
   coupled speed without asserting audio.
8. **Graph edges wider than the code.** Every device-test project has implicit edges to patchkit, digi-control and
   devices (a patchkit edit reaches 99 projects); core/runtime lists every dkrt-* crate, so a services/samples edit
   reaches 13 unrelated test-host suites and other machines' rig tests. About 1,000 plain Rust unit cases
   (core/runtime, runtime-package, runtime-storage, project-tests) run at the integration level because their
   crates are not marked hermetic, so `test:changed` skips them.

## 6. Target model

- **Key = bytes, per device.** A device half's key holds:
  - the toolchain;
  - the test's own code and import closure;
  - the content digests of the per-device artifacts it loads: the firmware image for that device, that device's
    runtime package, the service and module packs, the generated per-device port bindings, and the daemon guest key
    (section 8).

  It holds no sources and no other device's files. A byte-identical regenerated artifact changes no key.
- **Producers are content-addressed and cached**: pack, device-images, device-bytes and the bindings generator. They
  reach consumers through `dependentTasksOutputFiles`, so identical outputs mean downstream replays.
- **Selection = recorded read sets.** (Superseded 2026-12-23 by folder placement, see [test-structure-conventions](test-structure-conventions.md).) The read audit's per-test reads, extended with the digests of the artifacts
  read, are stored per test and device outside git, beside the snapshot store (`out/` or a shared local store). A
  change selects the tests whose recorded set contains a changed file or a changed artifact digest.
- **A fallback only for the unknown**: a test with no recording yet, or a changed file no recording has seen.
  The fallback is derived from the import closure and the build graph, never a hand map. That run records its
  reads for next time. CI (Linux, no toolchains or firmware) uses the fallback.
- **A test's own declarations are checked, not trusted.** A test still names the fixture or module it installs and
  why it needs firmware (its record). The recorded reads verify that, and the read audit enforces it (`fail`).
- **Cost, not count.** The fan-out guard uses estimated device-minutes from the history, not a fixed 25.
- **Every gate records its decisions**, in the trace dir, with lane, commit, base and tier.

What recordings can't see is what the daemon child process reads or does internally (the SHARC core library,
emulator code paths). The daemon guest key and the core library digest in every key cover that.

## 7. Phases

Each phase is one PR through the merge queue, with before/after numbers from the P0 report in the PR text. Measure
against section 3 before starting the next phase. Commits and PR titles follow Conventional Commits
(docs/COMMITS.md).

### P0: Record decisions (about 1 day, high confidence)

- `tools/nx/gate.mjs` and `test-subset.mjs` write `selection.json` to the gate's trace dir. It holds:
  - changed files;
  - for each selected half, the rule that picked it (owner, hub, smoke, area, ports, objects, devices, wide,
    rotation, affected) and the file that triggered it;
  - skipped halves and why;
  - lane (worktree name), commit, base and tier.
- Slot wait and run time per half, joined from the slot trace.
- Per-test durations for all device files (today `tests.jsonl` covers about 1% of device minutes): make the per-test
  reporter (the test-performance session's #925) run in every device run, and keep each failure's assertion or
  error text. Today a flake can't be diagnosed from history, because only pass or fail is kept.
- A report command (extend `mise run status` or `tools/devtools/gate-history`) that prints the section 3 tables and
  minutes by selection rule for a date range.
- Acceptance: one gate run writes `selection.json`, and the report shows minutes by rule for it. Unit tests cover
  the record and the report.

### P1: Bytes, per device (3–4 days, high confidence)

- Keep the guest key (section 8). The daemon component of each key is the guest key. The scheduled full-key run is
  the full tier.
- Make `tools/nx/device-inputs.mjs` per device: a DN2 key holds only DN2 cells.
- Take `ports/fw/**` and `ports/*.toml` out of device keys and the smoke/pins inputs. Tests reach ports only through
  the per-device generated bindings as `dependentTasksOutputFiles`. Selection by `portEntries` must use the same
  per-device outputs.
- Cache pack, device-images and device-bytes on their inputs. Keep outputs byte-reproducible (`objects-check`
  already guards committed objects).
- Allow-list inputs per kind (Rust, modules, TS) instead of `default` minus X. Python per-file keys. This is held
  in the test-architecture session's queue for this plan.
- Acceptance: three paired measurements on the P0 report.
  - A comment-only edit in packages/emulator re-keys no device half.
  - A Syntakt-only ports or device edit re-keys no DN2 or DT2 half.
  - A rebuilt, byte-identical pack replays every consumer.
  - The cache-hit rate is reported before and after.

### P2: Recorded read sets (4–6 days, medium confidence)

Superseded in part (2026-12-23): selection by folder placement, in [test-structure-conventions](test-structure-conventions.md), replaces the selection and the retirement of `runtime-areas.json` and the hub rule below; the read audit as `fail` and the cost guard stay here.

- Extend the read audit to store, per test and device: the files read plus the content digest of every artifact
  read (packs, images, bindings, runtime packages). Put the store outside git and key it by test id and device.
- Selection: a change selects the halves whose stored set intersects the changed files or artifacts. A half with no
  recording yet uses the derived fallback, and so does a changed file no recording has seen.
- Shadow week first: run recorded selection beside today's rules, act on today's, and log every disagreement to
  `selection.json`. Where recorded selection would have missed a failure today's rules caught, add a declared
  dependency to that test's record (for example on the SHARC core library) and say why.
- Then switch, and retire:
  - runtime-areas.json;
  - the hub rule;
  - hand-written `implicitDependencies` used for selection;
  - `READ_BY_TESTS`, `DRIVER_SUBJECT_FILES` and `SHARED_READS`;
  - the fixed 25 (replaced by a cost guard on estimated minutes).
- The read audit becomes enforcing (`fail`) for declared-but-unread and read-but-undeclared fixtures and modules.
- Acceptance: a shadow-week report with zero unexplained misses. After switching, the median halves per gate and
  device minutes per gate drop on the P0 report.

### P3: Structure, by measured cost (ongoing)

Use the P0 report to pick, in order of minutes saved:

- Split the runtime package object per concern, if it still fans out after P2.
- c0's emulator crate split (design step 5), so the guest part of the daemon key comes from built bytes.
- Split long mixed device files by feature (#931 did part).
- Add a desktop device proof, through NodeHost.
- Fix the repeat failers to wait on events: lfo-reload, shot-dn2-audio, lfo-shape-output, shot-peer st,
  project-reload.
- Settle the conformance and stock -all twins (4c).

Running alongside, not part of this plan: emulator slot admission (#932, #939 merged) and PGO freshness. 79% of slot
time is queueing.

## 7a. Agreed order (Em, 2026-12-05)

1. **DSP mode audit.** Move device files that declare `sharc` but never use DSP to `zero`, and the runtime/core files
   whose assertions are UI, storage or boot facts. Each move is proven by one run of that half in `zero`. About 1
   day, high confidence. Result: 5 files moved (usb-bulk, usb-bulk-audio, system-package-restart, crash-capture, debug-observers). The two bootscreen files stay on sharc: empty startup needs a reusable coupled session (packages/test-support/src/session.ts:331). Measured: debug-observers 29 s → 6 s, system-package-restart 148 s → 75 s per test.
2. **P0** as in section 7, including the per-test reporter in every device run with failure text.
3. **Nx hygiene, the cheap half of P1:** cache the producers (cli, daemons, device-images, device-bytes, pack) on
   their inputs; replace the blanket implicit edges with edges to the artifacts a test loads; mark hermetic Rust
   crates so their unit cases run at the `test` level; remove `rust-tests` targets with no tests
   (`--no-tests=pass` on core/services/*, test/local-*, dkrt-fixture-local-count) and the duplicate
   elektron-native-boot run in gate-rust-modules; cache fmt-check, python-checks and python-tests on their inputs.
   3 to 4 days, high confidence. The daemon targets, `emud_key.py` and `device-test-keys.mjs` wait for, or are agreed with, c0's guest/plumbing crate split (step 3), which changes them.
4. **SHARC link replay spike** (section 7b). 1 to 2 days on its own lane, measurement only, not merged.
5. **Device assertions down a level** in services/fx: the persistence logic in fx-routes-persist, fx-kit-persist and
   the kit part of fx-bipolar moves to NodeHost or a Rust fake; the device test keeps the firmware-memory and page
   facts. fx-routes-persist and fx-routes-popup declare the same modules and can share one boot. About 2 days,
   medium confidence.
6. **P2**, then the replay itself if the spike's numbers hold.
7. **Key device tests on emulator semantics** (owner: test-speed session; c0 reviews; starts after c0's crate split step 3). Device-test keys hash the guest closure with the SHARC implementation crates replaced by their reference. An equivalence gate check covers those crates. A fast-tier-only change (such as #984) then selects that check plus the smoke set; any other guest change selects as today. A digest of sample scenarios is never itself the key: a path the scenarios don't reach would replay green from the cache.
   - Implementation behind the sharc_core reference (db, 2026-12-05): packages/emulator/sharc (including src/fast), sharc-fast-cl, sharc-fast-wasm, sharc-gen, sharc-core-lib, sharc-rt (hand-written float and FZ helpers).
   - Not implementation, still keyed as today: sharc-peer (DSP patches, DSPI2 peer, cold boot, core selection), tools/sharc_dev/sharc_core and the generator (sharc_transpile, sharc_rsgen), since a change there changes the reference.
   - The equivalence check is state parity at fixed audio times (PCM, DSP state and CF state), not PCM alone. The engine's cycle accounting sets interrupt and DMA timing. Checks: sharc_cells and sharc_matrix parity, rig conformance cases, and a scripted-scenario digest as a third, broader check.

Items 1 to 3 ship as one PR through the merge queue; the spike stays on its lane.

## 7b. SHARC link replay (spike)

- Seam: `trait Peer` in packages/emulator/periph/src/dspi.rs (exchange of one 2,748-byte frame per 32-sample block,
  about 1,500 per emulated second). `ZeroPeer` is the zero mode; the coupled SHARC companion is in
  packages/emulator/coupled/src/companion.rs.
- A recording peer wraps the SHARC companion and logs, per frame: index, tx digest, rx bytes and link bytes. A replay
  peer answers rx by frame index and checks the tx digest.
- On the first tx mismatch, the replay switches to the real SHARC: start it from the boot snapshot pair and feed the
  recorded tx frames to catch up (the SHARC is instruction-paced and deterministic), then continue live. A miss
  costs about today's time and never gives a wrong answer.
- The recordings are an accelerator outside Nx, like the snapshot store, and are never part of a cache key. A
  recording is keyed on the firmware image, the DSP image, the DSP parts of the loaded modules, `CORE_FINGERPRINT`
  and the snapshot pair.
- Tests that assert PCM keep the live SHARC.
- Questions the spike answers before any build: are frames bit-identical run to run; after a typical ColdFire-only
  change, how many frames match before the tx diverges; how large is a recording after compression (about 4 MB per
  emulated second raw); what speed does a replayed run reach (ceiling: zero-mode speed, 2 to 5x on emulation time).
- The existing DkSession trace replay (`DIGI_TRACE` / `DIGI_REPLAY`, packages/dk-session/src/trace-recorder.ts,
  tests/regression/runtime/trace-replay.ts) is a different cut: it replaces the whole emulator and suits helper
  refactors, not the DSP.

### Spike result (2026-12-05, branch spike/sharc-link-record, lane led-restore, not merged)

- Host commands are not applied at fixed instruction counts. The controller takes a command between 250k-instruction chunks (packages/emulator/control/src/controller/run_loop.rs:27-44), so the landing point depends on wall time. Only scheduled inputs (`at_instr`) and `until`/`steps` jobs are exact. Two runs of the same test diverge in tx by frame 54. Replay first needs every request queued at a frame boundary keyed by a sequence number (a medium change to the controller and the test host). That would also remove one source of timing flakes.
- Beyond that noise, traffic is stable: an extra read in the test added no divergence (one session matched over 15,898 frames).
- Size: 4.19 MB per emulated second raw, about 36 KB gzipped (rx about 12 KB/s). No rx frame equals the previous one.
- The CF waits on the SHARC reply in only 15 to 16% of frame wall time, but zero mode runs 2 to 5x faster per test. A read of the code found no real-time pacing (audio pacing needs a playback sink, which tests don't enable). The likely rest of the cost is CF slowdown from the SHARC worker's contention, plus per-frame poll, drain, commit and pcm.tap on the CF thread. Every sharc-mode test record shows `pcm.tap`, including tests that assert no audio.
- Next: time the CF thread split (step, poll/drain, sync, exchange wait) on one scenario in sharc and zero mode on a quiet machine. Then decide between quantised injection plus a replay peer, and a cheaper cut of per-frame CF work (for example pcm.tap only when a test asserts audio).

## 8. Work in flight that this plan builds on (as of 2026-12-03)

- **test-architecture session (digitakt2-3c; owns the gate and merge queue):**
  - `tools/guest-key`: `guest_key_of` in emud_key.py, the engine file list, and guest key files in dist/bytes. Daemons and daemon-nodsp are uncached,
    with guest-only file inputs. **Decision: keep it.** A raw daemon-binary key would re-run every device test on
    plumbing edits. The engine/control crate split replaced the reviewed plumbing list: nothing is hand-maintained. Byte keys for the guest part come with the crate split.
  - Owned by the test-architecture session, not by this plan: the scheduled full-key run (the safety net, agreed
    with Em as its step 4, built after the guest key merges), and moving test-support's header reader onto
    patchkit.wasm (after #944). The safety net was removed with the plumbing list (engine split).
  - Held for this plan, so do them here: port files per device, allow-list inputs, Python per-file keys, hub
    additions.
- **test-performance session (digitakt2-c0):**
  - #939 merged: emu-slot admission; scheduling only.
  - #941: the contract suite `emulator-daemon-tests`, plus `contract-pins.mjs` pinning the RPC surface to
    SCHEMA_VERSION and the snapshot code to SNAPSHOT_FORMAT. It's the proof for plumbing-only changes.
  - #945: LED state in snapshots, SNAPSHOT_FORMAT in snapshot keys.
  - #946: the boot lock answers Ready only after waiting on another process's lock.
  - #938 (merged): snapshot store keyed on guest key plus format (full key under `DIGI_DAEMON_KEY=full`).
  - #925: the per-test reporter.
  - The crate split (design step 5) is theirs, not started. Design note: "design-guest-vs-plumbing" (held by the
    test-architecture session).
  - Most cold-boot cost is coupled DN2 after new daemon builds. nodsp is Syntakt only and has no store.

Before starting, ask the test-architecture session (merge queue owner) for the current state of these. Don't
duplicate or undo them.

## 9. Coordination rules

- **Owner**: the session actioning this plan owns tools/nx selection and the test keys while it runs. It
  coordinates every PR through the merge queue (`.git/merge-slot.json`; ask the test-architecture session for the
  slot).
- **No piecemeal patches.** Other sessions that hit over-selection don't edit tools/nx or the test keys. They add
  the case to section 10 (changed files, what was selected, minutes) and continue with `--wide` or a narrower
  change.
  - Exception: a gate crash or a wrong result.
  - Exception: a real design fix in product code is fine (for example, keeping single-service data out of the
    shared ABI, #943).
- **Product code isn't reshaped only to shrink a selection.**
- Follow AGENTS.md: one concept per file; device data only in devices/*.toml; tests at the lowest level; run what
  `mise run test:changed` prints; `mise run test:ledger` before and after for moves; replay `mise run test:plans`
  and diff for changes to targets or gate rules (docs/TESTING.md "Test ledger").

## 10. Open cases (add new ones here)

| Case | Seen in | Cost |
| --- | --- | --- |
| `ports/st-1.42.toml` (Syntakt-only) selects 35 DN2 files; `ports/fw/page.toml` rule changes select by file, not by changed per-device bindings | #943 | gate refused (92, then 59 files); merged with `--wide` |
| `runtime/core/build/package.dko.json` selects 38 files via runtime-areas | #943, usb-winusb | 55 min run |
| An ABI edit (`runtime/core/abi`) re-runs the runtime tier: correct, but no finer data | #943 | — |
| Hub rule fires on additive exports in `packages/dk-session` | #908, #947 | smoke set (17 halves) |
| `python-tests-integration-selected` is uncached (diff-based) | test-architecture list | — |
| Desktop changes have no device proof | #908, #910 | — |
| Read audit is report-only | test-architecture list | — |
| Long mixed device files | test-architecture list, P0 report | — |
| Conformance and stock -all twins (4c) | test-architecture list | — |
| Uncached device-images and device-bytes (1,062 and 660 runs, 0% hits) | data | — |
| `mise run test:changed` runs unit and static checks only, and prints the device command. Integration-level failures (repo-check, patchkit rust-tests, python integration) first show in the merge gate. Fix: test:changed also runs, or at least prints, the affected integration targets. | #943 | a `--wide` gate (~1 h) failed on 3 host tasks |
| Per-test records keep no failure text, so a flake (e.g. transfer-live--dt2 "CLI transfer survives restart", 12-02, passed on rerun at the same commit) can't be diagnosed from history | wb_transfer missing-module investigation, 2026-12-05 | — |
| CI doesn't run integration tests, so a main failure there stays green until a `--wide` or full run selects it (test_patchkit_expansion cave bound, the 20 device halves after #948/#952) | #943 | several merge-gate reruns |
| sharc-declared files with no DSP use (16 in gate-history --tests) | reporter, 2026-12-05 | 10% of sampled device minutes |
| Single-test monolithic fx files (fx-routes-persist, fx-kit-persist, fx-bipolar, fx-routes-popup, fx-send): splitting gains nothing until assertions move down | fixtures scout, 2026-12-05 | 144 min/week for fx-routes-persist alone |
| Python and TypeScript rig tests cover the same DSP (core/fx, dsp-voice, freqshift, pluck, shot, tb303) | test map, 2026-12-05 | — |
| `tools/nx/status.mjs --serve` used 45 to 85% of a core for two days while idle | 2026-12-05 | about one core |
| Fix rounds re-ran device proofs and gates: 73% of device minutes re-ran a half already run in the same lane with changed inputs. Sessions asked to iterate on lower levels and keep device tests for the merge gate (db, runtime-contract and seq-phase0 agreed, 2026-12-05) | section 3 data | about 51k task-min a week |

## 11. Decisions (Em)

- [ ] Adopt the target model (section 6), keeping the guest key (section 8).
- [ ] No-piecemeal-patches rule (section 9) from today.
- [x] Order as in section 7a, actioned by the test-speed session (Em, 2026-12-05).
- [ ] P2 starts with a shadow week (recommended) rather than switching directly.
- [ ] The recordings store stays local to this machine for now. CI keeps the derived fallback.

## 12. First steps for the new session

1. Read this file, AGENTS.md, docs/TESTING.md, `tools/nx/gate.mjs`, `test-subset.mjs`, `device-owners.mjs`,
   `device-test-keys.mjs`, `device-inputs.mjs`, `tools/devtools/emud_key.py`, `tests/regression/read-audit-setup.ts`
   and `tools/nx/read-audit.mjs`.
2. Message the test-architecture session (find it with ListAgents; the queue keeper) for the state of section 8.
3. Start P0 on a lane (`tools/devtools/lane.sh NAME origin/main`): one PR, unit tests, `mise run test:changed`.
   Report the first minutes-by-rule table to Em.
