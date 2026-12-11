# Target layer: one way to work against an emulator or a real device

Status: approved by Em (2026-12-07). Decisions (section 6):

1. Owners `Target`, `Capabilities`, `Input`, `Capture`, `Signal`, `Scenario`. `Signal` is its own package, `packages/signal` (`@digi/signal`), with no dependencies; the rest is `packages/target` (`@digi/target`).
2. docs/TESTING.md gains the hardware wait rule of section 4: a hardware wait is a firmware event (runtime events over the log, a step-counter peek, an onset in the capture); wall time is only the failure bound of such a wait; no retries or padded timeouts.
3. `dklog` crash and fault decoding moves to TypeScript in phase 5 (port, then delete the Python).
4. This session sequences the phases with the test-speed session: phases 2 and 3 wait for its go; device-test key rules are asked of that session, not edited alongside it. One PR per phase; refactor phases merge on the moved-lines check and the test ledger.

Nothing is built.

## 1. Goal

Device tests, the workbench transfer panel and auditioning (DSP conformance) all work against a *target*: the emulator, or a real Digitakt II or Digitone II over USB. Today each of them does its own install, input, peek and capture on top of `DkSession`, and only the emulator can be tested automatically. This plan gives them one TypeScript layer, so that:

- the same call installs, loads, plays, presses, reads and captures on either target;
- a device test, an audition run and a soak run can point at a real device with the device attached;
- signal analysis exists once.

No Python. Native code stays in the Rust crates that already exist (`dkaudio`, `dkbulk`, the emulator crates).

## 2. What exists (mapped 2026-12-07)

| Area | Shared today | Duplicated or missing |
| --- | --- | --- |
| Session | `DkSession` (`packages/dk-session/src/dkupload-core.ts`), transport-agnostic through `DkTransport`: `EmuUsbTransport`, `ProcessTransport`, workbench `MidiPortTransport`, bulk links | `DkSession` is constructed in three places (`audition/host-fixture.ts`, `test-support/src/rig/waits.ts`, `rig/reusable-lifecycle.ts`) |
| Install and live ops | Workbench engine: `modules/dktransfer.ts`, `modules/install.ts` (`install`, `ensureNeededServices`), `modules/live-modules.ts` (load, unload, reload and wait); `transfer/target.ts` `createTarget` (emulator, midi, none) | Tests install with their own `tests/regression/runtime/module-install.ts` `installModules` and `test-support/src/dev/emu.ts` |
| Input | `DkSession.remoteKey`, `remoteTurnOnce`, `remoteRelease` work on hardware | Four paths: `panelInput` (emulator only), `remoteInput`, `probeInput`, `Session.press`; audition calls `remoteKey` directly |
| Memory and events | `DkSession.peek`, `logPage`; `RuntimeEvents` and `LogCursor` read log pages, so they work over USB | Tests also peek through the daemon (`memPeek`) |
| Audio capture | Rust: `packages/dkaudio` (cpal input, `Recorder`, and a CLI capture bridge in `src/main.rs`); desktop `remote_audio.rs`, `analyzer.rs` (`PcmSource` with `Emulator` and `Remote`), `dsp_capture.rs`; TypeScript `CaptureSource` and `CaptureHost` (`audition/capture.ts`) | Node has no USB capture path; device tests use only the emulator `pcm.tap` |
| Analysis | | Peak, RMS, windowed RMS, onsets, tone level, spectrum and WAV in `packages/sharc-rig-kit` (`analysis.ts`, `wave.ts`), `tests/regression/runtime/pcm-files.ts`, `pcm-compare.ts`, the shot tests, the desktop analyzer (`frame.ts`, `measurement.ts`) and `audition/wav.ts` |
| Time and waits | Emulated clock (`emulated-clock.ts`), `RuntimeEvents.until*` | No rule for waits on hardware, which has no emulated time |
| Hardware tests | | No device test, audition scenario or soak run can target a real device from Node |

## 3. Owners

Names are proposals for Em. Each owner is a noun with private state and verbs; dependencies are passed in (the app-object rule of docs/DEVELOPMENT.md), so a test gives fakes.

| Owner | State | Verbs | Replaces |
| --- | --- | --- | --- |
| `Target` | One connected emulator or device: its `DkSession`, its `Capabilities`, its `Input`, its `Capture` | `install(modules)` (with service dependencies, through the workbench engine), `load`, `unload`, `reload`, `play`, `stop`, `peek`, `events()`, `capture(...)`, `close` | The three install paths and the three session constructions |
| `Capabilities` | What a target can do: emulated time, panel input, PCM tap, USB audio, screen hash, snapshots | `has(cap)`, `require(cap)` (a test that needs what the target lacks is skipped with the reason) | Ad-hoc emulator assumptions in tests |
| `Input` | The key path of one target: panel (emulator) or remote (`DkSession.remoteKey`, both targets) | `press`, `turn`, `release`, `hold` | `panelInput`, `remoteInput`, `probeInput`, `Session.press`, direct `remoteKey` calls |
| `Capture` | One audio take from a source | `start`, `finish` (samples and rate), `cancel` | Separate PCM paths in tests and audition |
| `Signal` | None: pure functions on sample arrays | `peak`, `rms`, `windowRms`, `onsets`, `toneLevel`, `spectrum`, `readWav`, `writeWav` | The analysis copies listed in section 2 |
| `Scenario` | Ordered steps and their checks | `run(target)` | `runTargetTest` steps and the hand-written sequences in device tests; the soak runner is a scenario |

Capture backends, behind one `CaptureHost` interface:

| Runs in | Emulator | Real device (USB audio) |
| --- | --- | --- |
| Desktop (Tauri) | `analyzer` and `dsp_capture` commands (exist) | The same commands over `dkaudio` (exist) |
| Node (Vitest, CLI, soak) | Daemon `pcm.tap` (exists) | Spawn the `dkaudio` capture bridge (exists; needs a TypeScript wrapper) |

Placement: a package below the apps (proposed `packages/target`, `@digi/target`), imported by `packages/workbench-core`, `packages/test-support`, `tests/regression` and the apps. `Signal` may live in its own small package if `sharc-rig-kit` must not depend on `Target`.

## 4. Hardware runs

- A hardware run is a manual tier: never in the merge gate or CI. Proposed command `mise run test:hw -- --port <midi port> --audio <input>`, which runs the device tests and scenarios whose needs the target meets.
- One device is one resource: a run takes a per-port lock, the way `benchlock` serialises builds.
- Flashing stays a person's action. A hardware run checks the image (`fw_id`, runtime version) and refuses a mismatch; it does not flash.
- Waits: hardware has no emulated time. A hardware wait is a firmware event (`RuntimeEvents` over log pages, a step-counter peek, an onset in the capture); wall time appears only as the failure bound of such a wait. This needs a rule in docs/TESTING.md ("Device tests wait on firmware events, view changes or emulated time, never wall time"), which Em decides.
- Soak and stress: a `Scenario` that plays a pattern for a set time at set tempos and pattern changes, and asserts no fault or crash record (`dklog` decoding moved to TypeScript if it is not already), a steady heap, an advancing step counter, and a capture onset count that matches the expected trigs. The same scenario runs on the emulator in the gate at short length.

## 5. Phases, payoff and confidence

| Phase | Work | Payoff | Confidence |
| --- | --- | --- | --- |
| 1 | `Signal`: move the analysis copies into one module; callers switch | Removes four copies; every later phase uses it | High: pure functions, tests move with them |
| 2 | Tests install through the workbench engine; one `Input` owner (`packages/target`: `Input.panel`, `Input.remote`; `installModules` over the engine's `install`; `Session.press` and audition follow in 2b) | Removes two install paths and three input paths | High |
| 3 | `Target` and `Capabilities` wrap them; tests, the transfer panel and audition build a `Target` | One object for all three consumers | High |
| 4 | `Capture` with the Node `dkaudio` backend | Node can record a real device | High: the Rust capture and its CLI exist |
| 5 | Hardware tier (`test:hw`), hardware waits, the soak scenario | Real-device proof for every module; the first proof that patched DT2/DN2 images work on hardware (`firmware-state.ts`) | Medium: aligning captures and events without emulated time is new |

Phases 1 to 3 are refactors with no behaviour change: they merge on static proof (moved-lines check and the test ledger, docs/TESTING.md). Each phase is one PR.

Sequencing (2026-12-07, from the test-speed session): phases 1 to 3 start after `emu/dsp-link-responder` merges. That branch adds the `dsp: 'link'` emulator mode and touches `test-support` `session.ts`, `emulator/dsp-mode.ts`, `emulator/devices.ts`, the `rig/` defaults and options, `rig/reusable-lifecycle.ts`, `dev/io.ts`, `safety/write-safety.ts`, `tests/regression/runtime/card-rig-api.ts` and the DSP modes section of docs/TESTING.md. The test-speed session will say when it has merged.

The DSP mode (`sharc`, `zero`, `link`, `cold`) is a fact of the emulator only: in `Capabilities` a hardware target has no DSP mode, and the SHARC-only RPCs stay emulator capabilities.

## 6. Decisions for Em

1. The owner names and the package placement.
2. The hardware wait rule for docs/TESTING.md (section 4).
3. Whether `dklog` crash and fault decoding moves to TypeScript in this plan or stays out of scope.
4. Coordination: the plan touches `packages/test-support` and `tests/regression` helpers that the test-architecture work also changes; who sequences it.

## 7. First user

The sequencer prototype's hardware check (docs/plans/site-relay.md): with phases 1 to 4, `sequencer-audio.device.test.ts` runs unchanged against a real DT2 (play, load the fixture, capture, tone levels per track); phase 5 adds the soak.

## 8. Candidate: the emulator launcher stack to TypeScript

Raised by the emulator tooling session (2026-12-11). It lies below this plan, because it builds, keys and starts the emulator, while the phases above work over a running daemon. It is recorded here because it touches the same test-support inputs.

| Work | Payoff | Confidence |
| --- | --- | --- |
| Port the launcher stack as one piece: `tools/emulator/native_emu.py`, `coupled.py`, `native_pgo.py` (about 1,500 live lines once its dead experiment code is deleted), `tools/devtools/verify_build.py`, `core_store.py`, `emud_key.py`. Porting one file alone would leave Python launchers calling a TypeScript tool. | Python leaves the emulator build and launch path (Python stays for firmware analysis only). The hand-mirrored key lists end: `tools/nx/cargo.mjs` copies `emud_key.py` `SOURCE_GLOBS`, and `tools/nx/not-build-inputs.mjs` copies `is_not_build_input`. Nx input hashing stops spawning Python (`tools/nx/coupled-inputs.mjs` for `core_store key`, `tools/nx/gate.mjs` for `native_pgo check`). | Medium: the keys must hash the same, or the stores take one planned invalidation; PGO training is the risky part. |

Order: after the shared keyed PGO profile store and the `native_pgo.py` dead-code deletion land. It is independent of phases 2b to 5.

Stable touch points. The port keeps these, or tells the target-layer owner first:

1. The key and environment files that test-support reads: `dist/bytes/daemon-guest-<device>.key` (`packages/test-support/src/emulator/snapshot-key.ts`) and `DIGI_SHARC_CORE_LIB_<DEV>` (`packages/test-support/src/firmware-inputs.ts`).
2. The `tools.emulator.coupled` entry that `tests/regression/scenarios/fx-support.ts` spawns.
