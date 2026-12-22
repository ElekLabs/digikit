# Narrow what every device test depends on

Status: proposal, 2026-12-22. No product code changed; the measurements were made in a scratch state and restored. Direction from Em: convention over configuration, idiomatic Nx, file moves and renames are fine. This follows [reprove-by-inputs](reprove-by-inputs.md) (PR #1364, not on main yet), which found that #1354 reran 99 of 104 selected device tasks after #1349 and left the narrowing as a decision.

Marks: **[V]** verified here, **[D]** read or measured once, **[O]** open. Numbers say how they were got: _measured_ (a built lane), _bound_ or _argued_ (from reading, not run).

## 1. Problem

A device task is keyed by its own inputs and the bytes of the outputs of the tasks it depends on. Nearly all of that is content: image hashes, the daemon key, packs. One input is not: `dist/bytes/patchkit-test-<device>.key`, one sha256 line per repository file that the `patchkit` build read (850 files for dn2, [D]). Every device run that runs patchkit live holds it, so an edit of any file in the closure of the `patchkit` binary reruns all of them, whatever the edit does to bytes.

_Measured_ (section 3): one appended comment line in a host-only file moves 409 of the 461 device task keys: 249 of the 301 real tasks (213 of 247 `test-device` runs, all 36 `test-conformance` cells) and all 160 no-op parents. It changes no byte of the patchkit binary, the packs, the images or the daemon; only the three `patchkit-test-*.key` files differ. The same touch reruns 135 of 269 build tasks (87 `pack`, 33 `build-objects`, the CLIs, the daemons) for 5 to 9 minutes, all with identical outputs.

So the 99 of 104 in #1354 did not follow a change to device behaviour: the key follows files, not what they do. Why so many files are in it is the map.

## 2. Map

### 2.1 What a device task depends on [D]

- A device run's key is built in `tools/nx/device-test-keys.mjs`. A narrow key holds the bytes the test loads (images, packs, `daemon-test-<device>.key`) and, when the test runs patchkit live, the patchkit key (`:215`, `:532`). A test is live when its imports reach `tests/regression/runtime/patchkit.ts` or a record names `patchModules` (`:230`, `:485-488`); a device with no prebuilt images holds it too (`:255`). 83 percent of the real tasks are live.
- `patchkit:cli` writes the key file after the build (`tools/nx/cargo.mjs:35-56`). `patchkit-key.mjs` reads cargo's dependency file `dist/cargo/release/patchkit.d`, drops test sources (`:112`) and hashes the rest.
- A file is in that dependency file because cargo compiled it for the `patchkit` binary, not because a device test runs it. Cargo puts every declared dependency of the package into the binary's unit graph, used or not, so a second binary or a feature in the same package does not narrow it: only another package does. [argued]
- The daemon does not follow patchkit sources: `guestKeyOf` leaves the patchkit crates out (`emud-key.mjs:40-51`, `:138-139`), and `digi-control` does not reach `dkcontrols`, `dk-service-rules` or the service crates (`cargo metadata`). It does follow the six crates of `patchkit-src-id` (an edit there changes the embedded hash, so `dist/daemons.json` and the 18 full-key `test-conformance-all-modules` cells move, section 3).
- The build tasks (`pack`, `build-objects`, `pack-verdicts`, `device-images`) hold `{ dependentTasksOutputFiles: '**/*', transitive: true }` (`module-build.mjs:37`, `:195`; `cargo.mjs:130`, `:160`): every output of `patchkit:cli`, so also all three key files, which no build reads. [argued, consistent with the 135 reruns]
- 160 of the 461 device tasks are `nx:noop` parents (`test-device` of a project with per-device cells). They hold the key of every device and cost nothing when they move.

### 2.2 What the 850 files are [D]

| In the key of dn2                                                                                          | Files | Reached through                                        |
| ---------------------------------------------------------------------------------------------------------- | ----: | ------------------------------------------------------ |
| `services/{machines,fx,lfo,rows,bitmap}`                                                                   |   130 | `dk-service-rules` (`record_rules.rs`, 68 lines)       |
| `packages/dkcontrols`, `packages/service-rules`                                                            |    40 | the services                                           |
| `packages/emulator/{periph,plusdrive,card,device-profile}`                                                 |    55 | `storedump.rs` (`patchkit store`)                      |
| `packages/dkprof`                                                                                          |     9 | `patchkit-gen/budget_cli.rs`                           |
| `packages/patchkit`: size, svccheck, flash, records, coverage, wire, workbench, uses, catalog-check, store |    13 | host commands                                          |
| **Host commands only**                                                                                     |**247** | 29 percent                                             |
| `runtime/core/{abi,sdk,fit}`, `sdk/decl`, `ports`, `devices`, `tools/patchkit/toolchain`                   |   305 | codegen inputs and run-time reads                      |
| `patchkit-{build,module,contract,apply,firmware,object,gen}`, `packages/patchkit` core                     |   178 | what `apply`, `pack`, `build` run                      |
| `dkheader`, `dkupload`, `dksharc`, `chain`, `dkports`, `dksample`, `dkdecl`, `dkaddrmap`, coldfire, loader, sharc-rt | 120 | libraries of the above                       |

Callers of the reverse edges (`cargo metadata`, normal and build kinds) [D]: `dk-service-rules` ← `patchkit` only; `dkcontrols` ← `dkrt-svc-machines` (and `menu-list`, `dkstories`, outside the patchkit closure); `plusdrive-format`, `emmc-card` ← `storedump.rs`; `midir` ← `flash_cli.rs`; `proc-macro2` ← `svccheck.rs`; `dkprof` ← `budget_cli.rs`.

### 2.3 The three crates

- **`packages/patchkit`** (7,171 lines in `src/`). Device tests run `apply`, `pack`, `pack-all`, `build`, `synth-dkm`, `needs`, `fit`, `addr`, `services`, `port` ([D] grep of `tests/`, `packages/test-support`, `tools/nx`) and `records --json` (`test-support/src/commit-records.ts`). Host only: `size_cli` (783), `svccheck` (1,411), `flash_cli` (1,220), `storedump` (618), `coverage_cli`, `wire_cli`, `workbench_cli`, `catalog_check`, `uses`, `record_rules` and `patchkit-gen/budget_cli`. They are named only in `lib.rs`, in the `match` of `main.rs` and in `packages/patchkit/tests/{store_dump,service_check}.rs`.
- **`packages/patchkit-module`**: byte-shaping code (`dkm`, `pack`, `typed`, `register`, `fwgen`, the `syspkg` builder). It is also in the `patchkit-src-id` hash. Mixed files: `syspkg.rs` holds a report accessor (`Artifact::placed_bytes`, added for `patchkit size`, `e04277b59b`). One accessor is no reason for a crate; it is a convention (proposal 1).
- **`packages/dkcontrols`**: a `no_std` library of 39 modules, no stories or tools in it (those are `packages/dkstories`, which depends on it). Device code reaches about 10 modules through `runtime/core/menu-list` and `services/machines`: `TurnCurve`, `TurnStep`, `KnobMotion`, `ListCursor`, `ListAction`, `Control`, `ControlEvent`, `EventFlags` and what they use. `focus`, `component`, `dialog_result`, `page_peek`, `text_field`, `side_panel`, `track_toggle`, `cell_page`, `cells` are used only by `dkstories` today. An edit of them changes no device byte, so it reaches device keys only through the patchkit key. Taking `dkcontrols` out of the patchkit closure (proposal 1) is enough; splitting the crate is not needed.

## 3. Measurement

Lane `narrow-device-deps` at `origin/main` f2279b8dad. Built first: the 269 build tasks of the 731 in the device graph (from the remote cache). `patchkit:device-images` was not built (it waits in the heavy queue); a comment-only touch cannot change an image, so that does not change what a touch measures. A touch: append one comment line, `nx run-many` over the 269 dependency tasks, hash all 461 device tasks (the hasher of `task-hash.mjs`, one graph, scripts kept in the session scratchpad), `git checkout` of the file, the same rebuild. [D] Time per touch: 5 to 9 minutes of build, 7 of hashing.

| Touched file                              | In patchkit key  | Keys moved of 461 | Real tasks moved of 301 | Build tasks rerun of 269 | Binary, packs, images |
| ----------------------------------------- | ---------------- | ----------------: | ----------------------: | -----------------------: | --------------------- |
| `packages/patchkit/src/size_cli.rs`       | yes              |               409 |                     249 |                      135 | unchanged             |
| `packages/patchkit/src/svccheck.rs`       | yes              |               409 |                     249 |                      135 | unchanged             |
| `packages/patchkit-module/src/syspkg.rs`  | yes              |               427 |                     267 |                      135 | daemon changed        |
| `packages/dkcontrols/src/feel.rs`         | yes              |               434 |                     274 |                      135 | `machines.addrmap.json` changed |
| `packages/patchkit/src/size_cli/tests.rs` | no (test source) | not compared (see below) | not compared | 7 | unchanged |

`syspkg.rs` also moves the 18 `test-conformance-all-modules` cells: it is in the `patchkit-src-id` hash, so the daemon store entry and `dist/daemons.json` change. `feel.rs` also moves those 18, and 7 runs that read `machines.addrmap.json` (`emulator-sharc-tests` dn2 and dt2, `core/runtime-live-services-tests` dn2 and dt2, `digikit/shot` pool-unload dt2, `core/runtime-transfer-tests` dn2 and dt2): a comment-only edit of device-facing code changes the address map of the machines service on all three devices. The cause was not looked into [O]; it is a byte change, so those moves are the key working as designed. The `dist/` diff of `size_cli` and `svccheck` against the base is the three key files and nothing else. The 34 `test-device` runs that never move on a patchkit edit do not hold the key (`core/input`, the design stories and others).

Checks on these numbers. [V] The moved set of `size_cli` and `svccheck` equals the static set of device tasks whose inputs name `dist/bytes/patchkit-test-*.key` (409 of 409: 249 real tasks and the 160 parents, none extra, none missing; the graph alone gives the 249: 213 `test-device` and 36 `test-conformance` hold the key, 34 `test-device` and the 18 `all-modules` cells do not). The 18 and 25 extra tasks of `syspkg` and `feel.rs` are byte moves: the 18 hold `dist/daemons.json` or `dist/modules/*/*.addrmap.json`, and the 7 others hold `machines.addrmap.json`. The control touch (a test source) reran only the 7 build tasks that never cache (`daemons`, `daemon-nodsp`, the `wasm` targets, `check-generated`, `pack-verdicts`, `plusdrive-format:cli`); `patchkit:cli`, the packs and the objects hit, so the key files did not change. Its device-key comparison is dropped: hashing the same clean state again 25 minutes later gave 101 to 168 different keys with no edit (dt2 runs and conformance cells), so an input read from the shared `out/` or the environment moves under other lanes [O]. The four touches above were hashed within minutes of the base and show no such drift.

## 4. Proposals, ranked by payoff over cost

**1. A package for the host commands: `packages/patchkit-tools`, binary `patchkit-tools`.** The convention: a binary-only package that no other package depends on is a host tool, and nothing a device key follows may depend on it. Cargo then does the work: the dependency file of `patchkit` no longer lists what the tools link, and no list is kept.

- Moves: `catalog_check.rs`, `coverage_cli.rs`, `flash_cli.rs` (+ `flash_cli/`), `record_rules.rs`, `size_cli.rs` (+ `size_cli/`), `storedump.rs`, `svccheck.rs`, `uses.rs`, `wire_cli.rs`, `workbench_cli.rs`, the `--check` half of `records_cli.rs`, `patchkit-gen/src/budget_cli.rs`, the matching `match` arms of `main.rs` and `packages/patchkit/tests/{store_dump,service_check}.rs`. The new package takes `dk-service-rules`, `plusdrive-format`, `emmc-card`, `midir`, `proc-macro2` and `dkprof` from `patchkit` and `patchkit-gen`.
- Stays in `patchkit`: every command a device test runs, and `records --json` (rows only). `records --check` and the `problems` field of `--json` go to the tools; `tools/patchkit/pk_modcheck.py:149` reads `problems` and switches.
- Expected [argued from the measurement and the key file]: the key falls from 850 to 603 files (-29 percent). A touch of `size_cli`, `svccheck` or `budget_cli` then moves 0 real tasks and none of the 135 build tasks rerun, because the binary and the key files stay as they are. A touch of `feel.rs` moves only what its bytes reach: 25 tasks in the measurement (the 7 address-map readers and the 18 full keys), not 274; a service source the same way. A real edit of `services/machines` moves the runs that load `machines.dks` or the runtime.
- Cost: one workspace member and one `Cargo.lock` entry; a `patchkit-tools:cli` target (one more entry in the `CLI` table of `cargo.mjs`, cached the same way); a link step of seconds, the libraries are shared. About 6,000 lines move, none change. The commands change name, so tell everyone who runs them: `docs/PATCHING.md`, `packages/wire/scripts`, `packages/patchkit/project.json` (`catalog-check`), `tools/patchkit/{pk_modcheck,pk_conform,patchkit}.py`, the `workbench-ts-check` target; the full list comes from a `git grep` of each command name at implementation (a first search found them in these files). `patchkit size` prints "moved to patchkit-tools" and exits 1 (a clean break, as with the SDK).
- Bound by one question: `records` is in both groups (section 6, open question 3).

**2. Name only what a build reads.** Replace `**/*` by `dist/patchkit/patchkit` (and `dist/plusdrive/plusdrive` where `pack` runs it) in the four places of 2.1. Expected: after proposal 1, a build task reruns only when the binary changes; today it reruns when any of the three keys changes, so a `ports/dt2-*` edit reruns the dn2 packs. Payoff alone: the 135 build reruns of a touch (5 to 9 minutes) and the cache churn; no device task moves differently. Cost: four lines and a `check-keys` pass; the risk is a build that does read a key file, which `read-audit` reports.

**3. Keep report glue out of shaping crates.** A host command that needs one more accessor from a shaping crate gets it through the crate's public surface or in the tools package. `placed_bytes` (`syspkg.rs`) is the case: with the accessor in `patchkit-module`, a `patchkit size` change still reruns 267 tasks and rebuilds the daemon. A rule for reviewers; the layer check cannot see it. Cost: nothing now.

**4. Audit why 83 percent of the real tasks are live.** `synth.ts`, `dkm.ts`, `addrmap.ts`, `module-variant.ts` and `runtime-plan-modules.ts` import `patchkit.ts`, so every test that imports them follows the key. If a helper only decodes a file (`addr`), a library call (`patchkit.wasm`, already built) removes the live edge, in line with "tests call libraries, not processes". Not proposed as a step: payoff unknown, so measure first (count the live tests per cause).

Rejected: a hand list of host-only files (it rots and under-reproves silently); feature gates inside `patchkit` (the optional dependencies leave the graph, but two variants of one binary are not obvious from the tree); hashing the binary instead of sources for live tests (loses "a live test follows what patchkit does", `patchkit-key.mjs`); splitting `dkcontrols` (it leaves the key with proposal 1).

## 5. Proof

1. Before: this table, kept as the baseline (section 3, same lane, same scripts).
2. After proposal 1: touch the same files at their new homes (`size_cli.rs`, `svccheck.rs`, `budget_cli.rs`) plus `feel.rs`, a services file and `syspkg.rs`; hash the base again immediately before each touch, and read the moved set against the static holder set; expect 0 real tasks moved for the first three, 25 for `feel.rs`, and the unchanged 267 for `syspkg.rs`. After proposal 2: expect 0 of 135 build reruns for a key-only change. Read the `dist/` diff (shasum of `dist/bytes`, `modules`, `patchkit`) as in section 3.
3. `node tools/nx/cargo-depfiles.mjs` on the new package and on `patchkit`; expect the new key to hold no file under `services/` or `packages/dkcontrols` (`grep` of `dist/bytes/patchkit-test-dn2.key`).
4. `mise run test:plans` before and after, diff (the selection of every device run must not widen); `mise run test:ledger` and `--diff` (two test files move); `node tools/nx/moved-lines.mjs --strict`; `mise run check:layers` with the new rule; `mise run test:changed`. No device run: byte equality of the binary, the packs and the images before and after the move is the proof that behaviour is unchanged.

## 6. Risks

- A file wrongly treated as host-only would skip a re-proof. By construction a move needs no judgement per file: the package boundary is the cargo dependency. If the moved code is in fact run by a device test, that test calls `patchkit <command>`, which no longer exists, and fails at once, loudly, not green. [argued]
- A device test that must run a tools command imports a helper `tests/regression/runtime/patchkit-tools.ts` (like `patchkit.ts`); `PATCHKIT_LIVE` then names it and the key follows the tools binary's key. `read-audit` already reports a device run that reads a built file its key does not hold, and `check-keys.mjs` checks the key patterns against the declared outputs. Today no device test runs a tools command. [D]
- A layer rule, `check:layers`: no package depends on `patchkit-tools`, and `patchkit` and `digi-control` do not reach a `*-tools` package. Cargo refuses a cycle; the rule closes the other direction (a future `patchkit` dependency on tools code would put it back in the key).
- The `records` split (decode in `patchkit`, judgement in the tools) is the one place where a command is in both groups. If a device test starts to read `problems`, it fails on a missing field; today only `pk_modcheck.py` does.
- Proposal 2 could hide a real dependency on a key file; none exists today (the key files are written by the CLI target and read only by device keys).

## 7. Order

1. Decide the open questions (Em).
   - Measured 2026-12-22 [D]: dependency outputs are reproducible. In this lane (no source edit) two clean rebuilds of the 41 dependency tasks of `digikit/debug:test-device--setup--dt2` (`patchkit:cli`, `daemons`, `device-images`, `pack-verdicts`, `core/runtime:package`, the `build-objects` chain, `pack`, `device-js`, `plusdrive-format:cli`, `patchkit:wasm`), each into an empty Nx cache directory (0 of 41 hits), gave identical sha256 for all 1209 files under `dist/`, the `build/*.dko*` objects and `apps/web/public/*.wasm`, and an identical task key. The earlier key movement (116 of 472) came from the first build after merging main: the lane's `dist/` held objects from older sources (no `.dko.origin.json` notes), and the rebuild moved 28 outputs (the Rust objects, `patchkit`, `system.dksp`, the daemon keys, `patchkit.wasm`) because their sources had changed, not because of unstable bytes. Stable keys over two hours with no build agree. No reproducibility fix is needed.
2. One PR: proposal 1 (moves, Cargo, target, layer rule, callers, `docs/PATCHING.md`), proposal 2 (four lines) and the `patchkit size` stub. Static proof first (moved lines, ledger, `test:plans` diff, `check:layers`), then the re-measurement of section 5 in a built lane, then this plan's section 3 is updated with the after column.
   - Proposal 2 done alone, before proposal 1 (2026-12-22, branch `docs/narrow-device-deps`) [D]. Every task that runs the patchkit binary takes the outputs of its dependencies but the key files (`!dist/bytes/patchkit-test-*.key`; `BUILD_DEP_OUTPUTS` in `tools/nx/not-build-inputs.mjs` for the plugin targets, the same pattern in `packages/patchkit/project.json` and `sdk/project.json`), and `build-objects` no longer names the patchkit sources. Nx rejects an extglob here and accepts a negated pattern, which keeps the outputs of the other dependencies (objects, packs) in the key; naming only the binary would have dropped those. Same lane, a comment line in `size_cli.rs`, `patchkit:cli` rebuilt (binary sha unchanged), all 273 build tasks of the device graph hashed: before 132 moved, after 3 (`patchkit:cli`, `patchkit:wasm` and `plusdrive-format:cli`, whose negation-only file set `workspace:[!...]` hashes the whole workspace [O]). A byte change (a message in `patchkit-module/src/pack.rs`, binary sha changed): 135 of 273 build tasks move, as before, so no rebuild is missed. The 332 of 472 device keys that move on the comment are the ones that hold `dist/bytes/patchkit-test-*.key` (live tests): they move with the key files, not with a build, and stay for proposal 1.
   - Static proof of proposal 2 [D]: `test:plans` (8 merge samples) before and after f034f8b5d3 differs in two plans only, both adding `sdk:check-generated` (a `packages/patchkit-build` change now reaches it through the patchkit program it runs; the old `patchkit` production input missed that crate). `test:changed`: 62 unit and static tasks pass, rig preflight 0 problems.
3. Proposal 4 as a measurement only, after step 2.

Estimate: about a day for step 2; confidence that the measured mechanism holds is high ([D]); the expected counts are argued until step 2 is measured.

## 8. Open questions for Em

1. One `patchkit-tools` binary for all host commands, or one per concern (`patchkit-size`, ...)? Recommended: one.
2. Clean break (`patchkit size` fails with a hint) or a forwarding stub? Forwarding would make `patchkit` run the tools binary and keep two names alive; recommended: clean break.
3. `records --json` carries a `problems` field that the record rules compute. Recommended: decode stays in `patchkit` (tests need it), `--check` and `problems` move; `pk_modcheck.py` calls the tools.
4. Should the gate's explain count only tasks with a command (160 of 461 device tasks are no-op parents that move with every key)? [O] whether the 104 of #1354 included them; the cost of a parent is zero, the count is misleading.
5. Is the live audit (proposal 4) wanted, or is a 29 percent narrower key enough for now?
