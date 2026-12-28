# Repository layout

This file says who owns which part of the repository and which moves are planned and their status. Use the owner table to find code. File lists are patterns, not complete.

## Owners

| Owner | What | Where |
| --- | --- | --- |
| emulator | Native runtime, ColdFire and SHARC execution, coupled runner, launcher | `packages/emulator/{coldfire,machine,periph,card,live,boot,sharc-peer,wasm-core,coupled,bootstrap,device-profile,sharc-rt,sharc-gen,sharc,sharc-fast-cl,sharc-fast-wasm}`; `tools/emulator/native_*.py`, `coupled*.py`, `digi_env.py`, `ready.py`, `card_*.py`, `live_audio.py`; trace and snapshot readers (`snapread`, `dspi_log`, `dspdiff`); scenario generators and checkers (`gen_*fx.py`, `fxcheck.py`, `scenario_dsl.py`); audio readers (`audiocheck.py`, `audiotone.py`, `palette.py`); `tests/scenarios/`; `devices/*.toml` |
| sharc-dev | SHARC+ semantics, tracing, analysis, generation | `tools/sharc_dev/sharc_core/` (the single source of instruction semantics), `tools/sharc_dev/sharcspec/` (encodings from the public manuals), `tools/sharc_dev/sharc*.py`, `tools/sharc_dev/aot_*.py`, `selasm.py`, `dspmap.py`, `framelink.py`; `tools/sharc_dev/sharc_capture.py`, `tools/sharc_dev/sharc_peer.py` |
| dkupload | Host side of the module upload protocol (`docs/design/digikit-upload.md`): codec, upload state machine, mock device; its wasm build is the mock device of the web tests; the Transfer page, on the site and in the desktop app, uses the TypeScript client of the same protocol (`packages/dk-session`, `packages/workbench-core/src/modules/dktransfer.ts`) | `packages/dkupload`; `packages/workbench-core/src/modules/`, `packages/workbench-core/src/transfer/` |
| dk-session | Shared TypeScript SysEx client, WASM wrappers, generated protocol constants and injected emulator USB RPC transport | `packages/dk-session` |
| workbench-core | The workbench code the site and the desktop app share: the Transfer and Firmware apps, jobs, modules, patch, runtime, the `Host` and `EmuRpc` interfaces with their fake and the `NodeHost` for command lines, `KeyValue`, `BlobStore`, `WorkerFactory`, `WasmSource`; Solid pages and styles in `ui/` | `packages/workbench-core` |
| chain | The signal chain model of a device (routes, buses, stages, sites, slots) and the planner that places an effect on a route; a leaf crate (`no_std`, no repository dependency); `patchkit gen` writes the constant table of each device to `ports/bindings/chain/` | `packages/chain` (`dkchain`), `packages/patchkit-gen/src/chaingen.rs`, `devices/*-chain.toml` |
| dkprof | The `dk.profile/1` artifact, names for raw counters, per-function and per-module self aggregates, address lookup and module analysis as the JSON calls of `dkprof.wasm`; the loader is `packages/dk-session/src/dkprof.ts`, the CLI is `wb` (`tools/devtools/wb.mjs`, `wb_prof.mjs`) | `packages/dkprof` |
| sharc-rig | Call harness for module routines on the generated native core: JSON request (code, DM writes, calls), JSON response (output words, instruction counts, registers, stores); the machine and FX rigs of the T1g plan (`docs/plans/test-architecture.md`) run on it. A separate crate, outside `packages/emulator`, so that editing it does not change the daemon build key | `packages/sharc-rig` |
| dkcontrols | How a knob turns: `TurnCurve` (counts to a value step, normal and coarse `TurnStep`) and the per-knob `KnobMotion`; pure no_std, applied by the machines service (`packages/dkcontrols/README.md`) | `packages/dkcontrols` |
| dksharc | Static analysis of a module's DSP section (functions, blocks, DO loops, calls, memory operands, register definitions and uses per instruction and per function) for the workbench; Rust, wasm-ready (`packages/dksharc/README.md`); also the one reader of the DKDS container and the one model of the `.dko` object | `packages/dksharc` |
| patchkit | Patch planning, building, validation, module builds; the address map writers and `patchkit addr` (`docs/ADDRMAP.md`) | `packages/patchkit`, `packages/dkaddrmap` (the map format and the lookup); `tools/patchkit/patchkit.py`, `tools/patchkit/pk_*.py`, `port_resolve.py`, `machine*.py`, `patched_*.py`, `pluck_ref.py`, `dsp_patch.py`, `tools/patchkit/dsp_patches/`; `modules/`; `runtime/`; `services/`; `ports/`; `sdk/` (the module contract: `sdk/decl`, with `packages/patchkit/src/sdkgen.rs`; generated: `runtime/core/sdk/src/gen_sdk.rs`, `tools/device/dklog_kinds.py`) |
| control client | Control-socket protocol | `packages/emulator/control` (crate `digi-control`: the `digi-emud` server and the `digi_control` library; the guest `Engine` is `packages/emulator/engine`, crate `digi-engine`); `tools/control/digi_client.py` |
| device | Tools for a real device over USB MIDI | `tools/device/` (`devrpc.py` runtime RPC, `midisniff.py` SysEx capture, `mmon.py` MIDI Monitor files) |
| devtools | Verification, tests, locks, lanes, performance tooling | `tools/devtools/py_select.py`, `fx_tier.py`, `test_outcomes.py`, `benchlock.py`, `lane.sh`, `worktree-setup.sh`, `perf*.py`, `fastcov.py`, `addrnames.py`, `pcdump_names.py` (names for addresses, `docs/ADDRMAP.md`), `coupled_ab.py`, `spikes.py`, `app_soak.py`, `sharc_regionbench.py`, `sharc_prof_*.py`, `browser_bench.mjs`, `wasm_*.mjs` |
| apps | Desktop and browser shells | `apps/desktop` (Tauri, crate `digiemu-desktop`), `apps/web` |
| ColdFire analysis | ColdFire and Ghidra reverse-engineering tools | `tools/coldfire/cf*.py`, `ghidra*.py`, `tools/coldfire/ghidra/`, `tools/coldfire/cfisa/`, `addrmap_export.py` (the dev address map), `rttiscan.py`, `refscan.py`, `vtcheck.py`, `fw.py`, `atlas.py`, `entryhist.py`, `codeseeds.py`, `hwlookup.py` |
| firmware | `.syx` container, extraction, repacking | `dt2/`, `tools/firmware/extract.py` and the other `emu/` modules, `packages/emulator/loader` (crate `dt2-firmware-loader`), `packages/emulator/plusdrive` (crate `plusdrive-format`), `tools/firmware/roundtrip.py`, `aplib_check.py` |
| tests | Python tests by owner | `tests/<owner directories>` (see `docs/TESTING.md`) |
| docs | Results and history | `docs/findings` (results), `docs/design`, `docs/plans`, `docs/handovers` (history) |

## Host-only tools packages

A host-only tools package is a workspace package named `*-tools` (today `patchkit-tools`). It holds commands that only read and report. Nothing that builds device bytes may depend on it: a dependency would put its sources in the cache key of the device tests. The `host-tools` rule of `mise run check:layers` (`tools/nx/layercheck/host-tools.mjs`) finds these packages by the suffix and fails on such a dependency. See [PATCHING.md](PATCHING.md) and `docs/plans/narrow-device-deps.md`.

## Module folders

`modules/` holds content by kind and module ID. The runtime (with its platform modules in `runtime/platform/`), services and ports have their own top-level folders. Image module and service IDs stay stable across folder moves. For example, `core/ui` lives in `runtime/platform/ui`. A port is the folder `ports/<device>-<version>/`: `port.toml` (hashes, limits, regions) and one file per firmware concern of `ports/fw/` with the anchors and hooks of that concern (`dsp/<concern>.toml` for the DSP, since `filter`, `machine` and `link` exist for both CPUs; `main.toml` holds the whole-image anchor `cf.main`). Each language reads the folder in one place: `tools/patchkit/port_files.py` (Python), `packages/patchkit/src/port.rs` (Rust: `port_text`, `port_dirs`, `concern_text`, `Registry::from_dir`) and `packages/devices/src/ports*.ts` (TypeScript: `@digi/devices/ports` in node, `@digi/devices/ports-vite` in a bundle; `acceptancePortFiles` lists the files of the acceptance ports, which the card cache hashes). Every other file calls an owner (`test-support` `portConcern` wraps it). A required concern file that is absent is an error naming the port and file; a caller that allows absence says so (`optional`), or decides from a device capability. The same anchor or hook name in two files of one port is an error. `port_files.write_port` deletes only files it generated and refuses a folder that is not a port. `pnpm lint` runs `tools/nx/check-port-readers.mjs`, which fails on any line outside the owners that names a path into a port folder (`ports/<device>-<version>/...`) or the bare `ports` root, whatever else the line does; a root handed straight to an owner function passes. Allowed: `ports/fw` and `ports/bindings` (not ports), docs, the Nx input globs in `tools/nx`, and the reasoned entries of `ALLOW` and `SITES` in the lint (two `dkrt` test functions that cannot use the Rust owner: `dkrt` has its own workspace and lockfile and is built for m68k, so a patchkit dev-dependency would put the patch tool into the runtime's test inputs). The layer rules are checked by `mise run check:layers`. See [architecture](ARCHITECTURE.md) and [taxonomy](design/taxonomy.md).

| Folder | Role | What |
| --- | --- | --- |
| `runtime/core` | `runtime` | Loads `.dkm` modules, links their imports, owns store, selection and policy |
| `services/NAME`, `services/NAME/dks` | `service` (in `dks/`) | A service crate and its boot-loaded package, whose manifest has ID `core/services/NAME`. Create one with `module:new -- service NAME` and check it with `module:check service/NAME`. |
| `services/{bitmap,rows}` | none | Libraries shared by service crates. The crate in `services/rows` is named `dkrt-svc-rows`. |
| `runtime/platform/expansion` | `installer` | Reset-time installer of all patched-in code |
| `ports/bindings` | none | Generated firmware bindings (a library, not a module) |
| `runtime/platform/*` (except `expansion`) | `adapter` | Runtime platform modules, including UI, input, health and the DSP link |
| `runtime/apps/*` | `app` | Menus and screens on the platform API (digikit-menu) |
| `tests/fixtures/modules/{dsp-stereo-proof,file-catalog-proof,storage-fault-proof}` | `adapter` | The three private firmware proofs, kept as fixture modules |
| `modules/<kind>/<author>/<name>` | none | Content modules. The kind folders are `machine`, `fx` and `tool`. An LFO shape pack is a tool and is in `tool`. |

Python tools live in `tools/<owner>/`, one package per owner above. The repository root is the only import root: run a tool with `uv run python -m tools.<owner>.<module>` and import it with `from tools.<owner> import <module>`. `tools/coldfire/ghidra/` and `tools/sharc_dev/sharcspec/ghidra/` hold Ghidra scripts and language files, not Python packages.

`packages/emulator/sharc-gen` is generated by `tools/sharc_dev/sharc_transpile/` (sharc-dev) and is owned by the emulator.

## What each app builds

| App | Builds |
| --- | --- |
| Desktop | `digiemu-desktop` depends on `elektron-native-boot`, `emmc-card`, `digi-coupled` and `digi-control`. Through them it pulls in most emulator crates, the loader, plusdrive and patchkit. |
| Web | `tools/nx/wasm.mjs` builds `packages/emulator/wasm-core` (wasm32), `packages/patchkit` and `packages/dkupload` (C ABI). Output goes to `apps/web/.local` (not committed). |

## Test directories and harness

| Directory | What it tests |
| --- | --- |
| `tests/sharc/{semantics,trace,generation,analysis,integration}` | SHARC+ semantics, tracer, assembler and generator, loader and sharcdb, firmware-backed harness and golden hashes |
| `tests/patchkit` | Patchkit's own tests and module primitives. `smoke/` holds the smoke matrix (`matrix.toml`, `tours/`, `goldens.json`). |
| `tests/test_*.py` under a module | Python tests whose subject is one module (DSP voice rig, FX, sample pool, proofs, PLUCK). An edit to the module selects them. |
| `<owner>/tests/` | Tests of one owner's behaviour (service, platform module, content module, runtime core), `<owner>/tests/<feature>/` by feature, `<behaviour>.<level>.test.ts`. See [Test names and locations](TESTING.md#test-names-and-locations) and [Module-owned tests](TESTING.md#module-owned-tests). |
| `tests/coldfire` | ColdFire analysis tools |
| `tests/emulator` | Launcher, PGO, coupled runner helpers, live audio, bootstrap |
| `tests/control` | The control-socket client and daemon |
| `tests/firmware` | `.syx` container, device profiles, snapshots, +Drive format |
| `tests/dsp` | DSP maps, FX scenario generators, audio checks |
| `tests/devtools` | Benchlock, agent guard, render-cache audit, test outcomes |
| `tests/digikit` | Digikit boot scenarios (below); data in `scenarios/*.toml`, plus `modules/*/*/tests/scenarios/` |
| `tests/regression` | Native Vitest: `dt2/` (stock), `emulator/` (emulator oracles), `runtime/` (helpers only), `scenarios/` (FX), `host/` (no device) |
| `tests/conformance` | The shared module-load suite (`load.device.test.ts`, `load.ts`) |
| `tests/scenarios` | Stock scenario inputs and PCM pins |
| `tests/support` | Shared helpers, not collected; `paths.py` gives `REPO_ROOT`, `TESTS`, `TOOLS` |
| `tests/golden`, `tests/fixtures` | Reference hashes and small fixtures |

Other owners: `apps/web/tests` (web Vitest tests), `packages/control-client/tests`,
`packages/dk-session/tests`, `packages/test-support/tests`, `apps/desktop/ui/tests` (host Vitest), and
Rust tests in their crates.

The device-test harness is `packages/test-support/src`, in folders by concern: `emulator/` (daemon start and claim, `devices.ts` with `rigPlan`,
the one description of a rig's image and DSP mode, watchdog, timing), `rig/` (the runtime rig and its options, image and plan, declared-artifact
guard, waits, `ui`, setup-only mode), `card/` (card spec, builder, cache, store), `safety/` (write safety, runtime claims) and `guest/` (guest
memory readers), with the session in `session.ts` and the fakes in `fakes/`. `tests/regression` keeps one-line re-exports at the old paths of
the moved files (for example `tests/regression/runtime/card-cache.ts`), the stock oracles, the trace replay and the helpers that need the
regression config; new code imports `@digi/test-support/<folder>/<file>`.

## Planned moves

| Today | Planned | Status and reason |
| --- | --- | --- |
| `native/` crates | `packages/emulator/` | Done (R3, 2026-10-15). The move needed cold Rust rebuilds and a PGO retrain. Old→new paths: `23a03a8:tools/devtools/move-r3.json` (applied with `23a03a8:tools/devtools/move_dirs.py`). |
| `packages/desktop`, `packages/web` | `apps/desktop`, `apps/web` | Done (R3, 2026-10-15). Same map file and tool. |
| `tools/` | `tools/<owner>/` | Done (R1, 2026-10-14): one package per owner under `tools/`. Old→new paths: `23a03a8:tools/devtools/relocate-r1.json` (applied with `23a03a8:tools/devtools/relocate.py`). |
| `tests/` | Domain directories | Done. See `docs/TESTING.md`. |
| `emu/`, `dt2/` | `tools/firmware/`, `tools/coldfire/`, `tools/sharc_dev/` | Done (pre-publication, 2026-10-16). |
| `packages/emulator/patchkit` | `packages/patchkit` | Done (2026-10-16): a module toolchain, not an emulator crate. |
| `modules/core/`, `devices/{fw,ports}/`, and content folders | `runtime/`, `services/`, `ports/`, and `modules/<kind>/<author>/<name>` | Done (E8). See [taxonomy](design/taxonomy.md#repo-layout) and the [byte manifest](../tools/nx/README.md#byte-manifests-for-repository-moves). |
| `scenarios/` | `tests/scenarios/` | Done (2026-10-16): the scenario files are test oracles. |
| Root firmware files, `sections/`, `snapshots/`, `scratch/` | `firmware/`, `out/sections/<image>/`, `out/snapshots/`, `out/scratch/` | Done (2026-10-16): local data in one place; tools resolve firmware through `tools/firmware/config.py`. |

Use the owner table to find code.

## The objects store

The core `*.dko.json` objects (`runtime/**/build/`, `services/**/build/`) are large and change with every source edit, so `main` does not hold
them, and neither does it hold their small sidecars `<name>.dko.prov.json` (`source_sha256`, the key that names the build of an object; flags).
The sidecar is derived from the sources and the shared pins, so two branches that both touch a shared source have no right textual merge of it:
it is build output like the object, ignored by git (`.gitignore`). Every key covers the object format's `GENERATION`
(`packages/dksharc/src/dko.rs`), so a change of the stored bytes gives new keys. The key comes from, in this order: the hash a builder computes from the sources now
(`patchkit-build` `BuildKeys`, passed to the readers); else the **objects index** of the merge base with `origin/main`, only while no file that
can change an object differs from it (below); else a refusal that says to build the module. A sidecar no source hash vouches for is never used. Two
files are plain committed: the sidecar of the fixture `tests/fixtures/modules/storage-fault-proof` (patchkit's objects-store tests read its object
by it) and the fixture object `packages/dksharc/tests/fixtures/pluck-dsp.dko.json`, which has no sidecar. The store holds the objects of
`runtime/` and `services/` only (`tools/nx/store-trees.mjs`, patchkit `is_core_object`): CI builds those, and no reader asks it for a fixture's
object.

- Index: main publishes, after it builds the objects of a commit, `objects/index/<commit>.json` on the `objects` branch: for every core object
  path its `source_sha256`, `cflags` and the git blob id of the object text (`object_blob`). One index per main commit, in the store's own layout
  and auth. A commit that changed no file that can change an object gets the index of the nearest older one, copied (`patchkit objects
  plan`, `index-copy`), so every commit of main has one.
- Reader (`packages/patchkit-object/src/objstore/index.rs`, the one owner of module to key): `patchkit objects fetch`, the module library and
  every tool without a toolchain take the key from the local sidecar when a build wrote one, else from the index of the merge base.
  `patchkit objects fetch` with no arguments takes its list from the tree, not from an index: every core object the module manifests under
  `runtime/` and `services/` declare (`patchkit-build` `core_objects`, the same list as `storedObjects` in `tools/nx/tracked-objects.mjs`), each by
  the key the sources hash to, so a fresh lane fetches what the store holds even before main's index for its commit exists. A missing
  index is looked for on main's first-parent line, from the newest commit of it that the asked commit contains (40 commits at most; a lane
  that merged main holds those behind second parents), and such an index stands only when no file that can change an object differs from the
  asked commit (`affects_objects`: everything but the tests folders of runtime and service projects and `NEVER_AFFECT`: documents, apps, tests, CI files, content modules, the Nx and developer tools, the
  emulator crates the build does not link and the TypeScript packages; a guard test in `patchkit-build` computes the closure of what an object
  build reads and fails when a listed directory lies in it);
  otherwise it fails and says what to do (wait for `objects-publish`, or build). A tree whose sources changed since the merge base cannot be
  named by the index and fails the same way: build it (`patchkit build`, m68k toolchain) or take the CI artifact of the pull request.
  `patchkit objects index [REV]` prints the index that stands for REV.
- A builder that computed the key from the sources asks the store for that exact build and writes the store's object and sidecar when it holds
  them (`Store::adopt_computed`), so a checkout with toolchains and no sidecar costs nothing but the fetch.

- Layout: an append-only branch `objects` in this repository, `objects/<source_sha256>/<name>.dko.json` and its sidecar beside it.
  A Rust object has a second sidecar, `<name>.dko.names.json` (the compiler's names of its sections, see
  [patching](PATCHING.md#the-canonical-form-of-a-rust-object)); the store keeps and publishes it with the object, and it is no input of any key.
- The origin note: beside every object file in the tree is `<name>.dko.origin.json` (`dksharc::dko::Origin`; git-ignored, no input of any key):
  `source_sha256`, the hash of the sources the file was built from, and `object_sha256`, the SHA-256 of the file's own bytes. One form for every
  kind (ColdFire C and assembly, Rust, SHARC+): the names sidecar exists for Rust only, and the provenance sidecar says what the file should be,
  not what it is. The sidecar is ignored build output too, so after a checkout it can describe other sources than the object beside it; only a note whose
  hash and bytes match says the file is the object of the sources. `Origin::holds` is the one answer to "is this file the object of these
  sources?": `stored_current` and the build, the store, `read_object` (so the packs, the size and diff tools, the library), `publish` and the
  byte manifest ask it. No note, a note that does not parse or a note of other bytes means unknown, and unknown is replaced. A build, an
  adoption from the store, `patchkit objects fetch`, the Nx outputs of `build-objects` and the CI objects tar all write or carry the note.
- Read (`packages/patchkit-object/src/objstore.rs`, the one owner of where an object comes from; `current_text` is the lookup order): the file
  when its note names the key (`Store::key_of`: the hash a builder computes from the sources now, else the index of the merge base while no
  object-affecting file differs from it, else a refusal: a sidecar the sources have not vouched for is never trusted); else the store: `out/cache/objects/<hash>/`, else `git fetch <remote> objects` (once per process; `DIGI_OBJECT_REMOTE`, default `origin`) and `git show`,
  checking that the sidecar on the branch names the same hash and the object parses. The file is then made equal to the stored one (written
  when missing or different) and its note is written, so a pull that changes a sidecar never leaves the old object in place. A store entry
  without a note (all published entries) is accepted: its path names the source hash. Else the build makes it; a reader that cannot build
  (`read_object`, a pack) fails with one text (`not_current`: the object, the wanted hash, what the file is, `patchkit objects fetch`, waiting
  for CI after a fresh merge, or installing the toolchain), and a build that finds its toolchain missing says the same; any other build
  failure is shown as it is. The rule in one sentence: a file whose note matches is used, any other is replaced by the store's build or
  refused, except where nothing can check it (outside a git repository, or `DIGI_OBJECT_STORE=off`), where it is used with a warning on
  stderr; and a store object that cannot be written into a read-only checkout is returned with a warning.
- Build: `patchkit build` writes new or changed objects on a developer's machine (m68k toolchain) for iteration and device tests. Rust objects are
  byte-identical on every host: `rustc_wrapper.rs` replaces cargo's `-C metadata` (which folds in the host triple), and the source hash of a
  Rust object includes `rustc_wrapper::GENERATION`, so a change of the wrapper re-keys every Rust object. Developers never publish, and
  have nothing to commit: the objects, sidecars and notes stay ignored in the tree.
- Built objects: every core object a build really compiles is also copied to `out/cache/built-objects/<source_sha256>/<name>.dko.json`
  (`build/built_objects.rs`, `BuiltObjects`, the only writer; the newest 20 per name are kept, none used within a day is removed). Nothing is
  recorded for an object found unchanged or adopted from the store, for a content module, for a build with defines or `--out`, or when the hash taken before the compile differs from the one the build wrote (the sources changed during it). A different
  build of the same hash replaces the copy with a warning. The merge gate reads it by hash (published object first, else this copy) to tell
  whether the object of the changed sources is the same bytes as the base's. It is a separate folder from `out/cache/objects/` because the store prefers
  that folder over the published object, and a local build must never shadow what CI published.
- Publish: CI is the only publisher (`ci.yml`, `tools/ci/`). The one command is `patchkit objects publish [--push] [--remote NAME] [--index COMMIT] [OBJECT.dko.json...]`:
  a dry run by default, over every built object of the tree; with `--index` it adds the index of COMMIT; with `--push` it adds one commit holding
  only new files on top of the branch and pushes without force (a lost race is repeated whole). A file already
  there with other bytes is an error, so publishing never conflicts and never rewrites history. No hook or task runs it on a developer's machine.
- The toolchain image: `ghcr.io/eleklabs/digikit-toolchain:<hash>` (`tools/ci/toolchain.Dockerfile`; sources and licences in
  `tools/ci/TOOLCHAIN-SOURCES.md`) holds the m68k GCC, the pinned nightly and codegen-gcc, installed artifacts only. The tag is
  `tools/ci/toolchain-tag.sh`, a hash of `pins.toml` and the recipe. `.github/workflows/toolchain-image.yml` builds and pushes it when either
  changes (it skips an existing tag and keeps the last 3 versions); the package must be public. `tools/ci/local-objects.sh` runs the same
  object build in a local container.
- Reproducible image: the base image is pinned by digest, the Ubuntu packages come from a dated snapshot of the archive, and rustup, mise and
  uv are fixed releases checked against their sha256; the Dockerfile holds the pins, so the tag hashes them. The libgcc of the image gets the
  ColdFire V4e ISA check (`patchkit dko isa-check`) at the start of every object build (`ci-objects.mjs`), because the image build has no
  patchkit binary (`PK_NO_ISACHECK`).
- CI (`ci.yml`): job `objects` computes the plan (`patchkit objects plan`): `build` when a file that can change an object differs since the
  nearest published index, else `copy`; it lists the modules whose source hash differs from the base index (`patchkit build --check-hash`,
  Rust and DSP objects, no toolchain). On `build` for a pull request or merge group, job `objects-build` builds every core object in the image
  (`tools/nx/ci-objects.mjs`, `DIGI_OBJECT_STORE=off`, so the build reads nothing from the store) and uploads the objects and their sidecars as
  artifact `ci-objects`; nothing is published, and the merge group does not publish. The image is pulled; when it is not in the registry and the
  pull request changes the pins or the recipe, the job builds it from the Dockerfile (2 to 3 hours, not pushed); otherwise it fails. The
  `test` job unpacks the artifact over its checkout, where every reader takes it as a local build not yet published (patchkit's store, the
  port-user scan, the layer check); on `copy` the readers take the keys from the index of the merge base. `test` runs after the object jobs and
  fails when the job that produces what the plan needs did not succeed. On a push to `main`, job `objects-publish` (plan `build`) does the same
  build, publishes the objects and the index of the commit (`patchkit objects publish --push --index HEAD`, `contents: write`, one publisher at
  a time, only adding), and `objects-index` (plan `copy`) publishes the standing index as the commit's own; both then check that the index of
  the commit and every object it names are on the branch (`check-objects-published.mjs`).
- Sequence of a merge: the PR merges; `main` CI builds and publishes (about 10 to 15 minutes from the image, one run at a time; a queued run
  that a newer push replaces is covered by the walk-back, which falls to a build when a source changed in between); Pages (`pages.yml`) waits for
  the index of its commit and its objects (`check-objects-published.mjs --wait`, up to 90 minutes) before it builds, so the site never reads an
  object that is not published yet. A merge that changes the pins also starts the image build on the same push (2 to 3 hours): the publish
  job waits for the image.
- The race on `main` and how to recover: until the publish ends, `main` has no index of its newest commit.
  - Pages fails loudly when the index or the objects are still missing after its wait (the publish failed, or the image build took longer): fix
    the cause, re-run `objects-publish` (or `objects-index`), then re-run Pages.
  - `test` on `main` fails when the object job of its plan failed; re-run it after the publish.
  - A developer without toolchains who pulls main before the publish ended gets "no objects index for ... the nearest older one is ...": wait
    for the publish, or `patchkit build` the objects locally (m68k toolchain).
- A branch that still tracks sidecars (created before this change): merge main, then `tools/devtools/drop-sidecars.sh` (`--dry-run` lists them);
  it removes them from the index, resolving the modify/delete conflicts, and keeps the files as ignored build output. Repeating it does nothing.
- Readers that list core objects take the inventory from the module manifests (`tools/nx/tracked-objects.mjs`) and read the object files
  `patchkit build` leaves in the tree: `object-state.mjs` (a built object or sidecar must not change during a gate run), `explain.mjs` and
  `gate-context.mjs` (an object whose bytes differ from the base index's `object_blob`, or that is not built, counts as a changed object),
  `byte-manifest.mjs`, `port-uses-scan.mjs`. The index comes from `tools/nx/objects-index.mjs`, which only runs `patchkit objects index`.

## Generated and ignored outputs

Never committed (firmware and anything derived from it):

- `out/` (builds, runs, caches, `out/sections/<image>`, `out/snapshots`, `out/scratch`)
- `firmware/` (stock images you supply; only `firmware/README.md` is tracked)
- `apps/web/.local`
- `*.syx` anywhere

Committed generated files:

| File | Generator | Regenerate |
| --- | --- | --- |
| `packages/emulator/sharc/src/fast/gen_helpers.rs` | `tools/sharc_dev/sharc_lowergen_helpers.py` from `tools/sharc_dev/sharc_core` | `mise run gen:regen` |
| `packages/emulator/sharc/src/fast/lower/gen_forms.rs` | `tools/sharc_dev/sharc_lowergen.py` from `tools/sharc_dev/sharc_core` | `mise run gen:regen` |
| `runtime/core/sdk/src/gen_sdk.rs`, `gen_sdk/`, `sdk/include/dk/shared/imports.h`, `imports/` | `patchkit gen` (`packages/patchkit/src/sdkgen.rs`, `sdkgen/`) from `sdk/decl` | `patchkit gen` (`--check` reports stale files) |
| `tools/device/dklog_kinds.py`, `sdk/include/dk/shared/log_kinds.h`, `runtime/core/sdk/src/gen_sdk/logk.rs`, `packages/dk-session/src/gen_proto/log.ts` | `patchkit gen` (`packages/patchkit/src/sdkgen.rs`) from `sdk/proto/dk/log/*.proto` (the kinds, read by `dkdecl`) and `sdk/decl/log.toml` (the flags) | `patchkit gen` (`--check` reports stale files) |
| `tools/device/dkproto/` (a file per family, barrel `__init__.py`; likewise `packages/dk-session/src/gen_proto/` and `packages/dkupload/src/gen_proto/`) | `patchkit gen` (`packages/patchkit/src/sdkgen.rs`) from `sdk/decl` `[protocol]` and `[load.status]` | `patchkit gen` (`--check` reports stale files) |
| `packages/dk-session/src/gen_proto.ts` | `patchkit gen` (`packages/patchkit/src/sdkgen.rs`) from `sdk/decl` `[protocol]` | `patchkit gen` (`--check` reports stale files) |
| `packages/dkupload/src/gen_proto.rs` | `patchkit gen` (`packages/patchkit/src/sdkgen.rs`) from `sdk/decl` `[protocol]` | `patchkit gen` (`--check` reports stale files) |
| `sdk/dsp/contract/dk_machine.inc` | `patchkit gen` (`packages/patchkit/src/sdkgen.rs`) from `sdk/decl` `[machine]` (the C view `sdk/include/dk/machines/gen/machine.h` is generated by `patchkit gen` from `sdk/decl` too) | `patchkit gen` (`--check` reports stale files) |
| `runtime/platform/dsp-voice/build/gen/adapter-{dev}.inc` | `patchkit gen` (`packages/patchkit/src/devgen.rs`) from `[adapter.machine]` of `devices/<dev>.toml` | `patchkit gen` (`--check` reports stale files) |
| `{runtime,services}/**/build/*.dko.json` | Module builds of `core/*` modules (built module objects, committed so that the workbench and the browser patch without a toolchain; no firmware bytes) | `mise run module:build -- runtime/core` or `mise run module:build -- --check` |
| `out/cache/dko/<module id>/<object path>` | Objects of content modules and fixtures: build output, not committed. `patchkit build`, `patchkit pack` and the library scan (Rust tests, the web gallery) build what is stale; the workbench app lists modules from their manifests (`lib_manifests` in apps/desktop/src-tauri/src/library.rs) and compiles the ticked ones on install. Keyed by the `source_sha256` of its provenance sidecar (`<object>.dko.prov.json`, beside the object) | `mise run module:build` (also done by `module:pack`, `dk:run`, `dk:dev`) |
