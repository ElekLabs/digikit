# sharc-rig-kit

TypeScript kit on the SHARC-only rig ([`packages/sharc-rig`](../sharc-rig/README.md)): machine and effect rigs, conformance cases, sound checks and the report.

## Machine and FX conformance

`mise run module:check NAME [--device dt2|dn2]` (NAME: `<author/name>` or the name alone) selects the suite by
module type and runs the module's own Python tests. A module with `tests/**/*.device.test.ts` files gets
Nx `test-device` targets (inferred by `tools/nx/modules.mjs`, read from the Nx graph); `module:check` runs all owners serially after Python success, propagates a
failure, and reports size/fit only after both stages pass. With no Python tests, the existing source
check still precedes the owned targets. Frequency Shifter owns the exact existing TypeScript shifter
suite on both devices, including when `--device` limits other checks. Its daemons and ready inputs
use the existing harness resolution/overrides; only resolution holds a shared benchlock, released
before the target. The target does not run the broad gate. Its bounded source inputs are conservative affected-selection inputs, not a cache-closure or
fine-routing claim. This does not replace automatic gate routing.
`module:check` runs the conformance suite on the SHARC-only rig (reports in `dist/conformance-rig` of the worktree) ("The Vitest kit") and writes `dsp_cost_*` with `patchkit-tools uses set`.
`pnpm nx:pilot run @digi/sharc-rig-kit:test-dsp-conformance-all-modules` runs it for every module.

Machine rules (`packages/sharc-rig-kit/src/spec.ts`, `cases.ts`, `checks.ts`), checked in every block of every case:

- the call returns within 400,000 instructions;
- M5, M6, M7, M13, M14, M15, L0 to L5 and MODE1 are preserved;
- all 32 output samples are finite and at most 8.0 in magnitude;
- instructions per block stay within the DSP budget headroom: `headroom / 16` per block, `headroom`
  for a note-on block. No manifest replaces either number. After the run `module:check` writes the worst steady block as the module's `dsp_cost_voice` (a machine) or `dsp_cost_fx` (an effect) into `[uses.<device>]`; the boot planner, the menu and `patchkit fit` check a selection with it.

FX rules (the same kit files, `fx.ts` for the master chain): the hook returns
within 200,000 instructions; registers the stock function expects are preserved; the core/fx fault
count stays 0; the module stores only to its output block, data, bss and stack; the master stays finite
within 8.0; the effect stays within `min(headroom) / 4` plus 900 for core/fx. Negative fixtures:
`test/dyn-dsp-hang` (machine), `test/dyn-fx-nan` (effect). `DIGI_JOBS` sets the worker count.
The merge gate gives every manifest exercised by the machine or FX suite its own cached
`test-dsp-conformance` target, including the negative fixtures. The key tracks the DSP
sources and includes, generated gallery, shared rig-kit source, and the adapter and suite for
the module kind. `pnpm nx:pilot run-many -t test-dsp-conformance` runs these cached targets
and checks the shared FX write-set harness once in the kit project. The kit's explicit
`test-dsp-conformance-all-modules` target and the full gate run the aggregate suite.

The rig targets do not key on the patchkit binary. `@digi/sharc-rig-kit:dsp-fingerprint` (cached; `node packages/sharc-rig-kit/src/dsp-fingerprint.ts`)
assembles and links every module's DSP sources the way the kit does (`buildMachine`, `buildFx`) and writes `dist/dsp-fingerprint/<module>.json`
(the hash of the linked output per device) and `_shared.json` (the budgets). `test-dsp` and `test-dsp-conformance` of a module take its own
file in place of the binary, so a patchkit change that leaves the output alone reruns none of them. Device data reaches the kit through
`src/device-facts.ts` only (docs/TESTING.md "What a DSP test's cache key contains"). Targets that place code at bases of their
own keep the binary as an input: the `test-dsp` of `runtime/` and `services/` projects (`core/dsp-voice`, `core/dsp-link`, `core/fx`,
`core/sample-pool`), `core/dsp-stereo-proof`, and the projects outside the conformance roots (`sdk/templates/*`, `sdk/tests/dsp`).

## The Vitest kit (`packages/sharc-rig-kit`)

`@digi/sharc-rig-kit` is the TypeScript side: it assembles and links the sources with `patchkit sharc` (`toolchain.ts`), places them
(`place.ts`), and runs them on `sharc-rig --serve` through `MachineRig` (core/dsp-voice, `machine.ts`) and `FxRig` (core/fx master chain,
`fx.ts`). `spec.ts` reads what a module declares (module.toml, `build/gen/gallery.json`, `devices/*.toml`), `cases.ts` makes the
conformance cases, `checks.ts` holds the rules of a block and `conform.ts` runs a case and writes the report. The random walks and
the hostile contexts come from `PyRandom`, the generator of Python's `random.Random`, so the cases are the ones the Python suite ran
and the recorded costs stay comparable. Host tests (fake transport, made-up build, no toolchain) run with
`pnpm nx:pilot run @digi/sharc-rig-kit:test-host`.

The conformance tests list no groups. The groups asserted for a module are the ones its generated cases name (`machineGroups`, `fxGroups` in
`conform.ts`; a machine with the `sample-pool` fixture also gets `sample`, and one that declares the fixture without `[conformance] sample_records` or
without the parameters `smp`, `start`, `end`, `play`, `pitch` fails the generator), and a generated group with no result in the report fails. Two machine
specs share one report only when device, sources, parameters, fixtures and sample records are equal (`machineKey`).

The machine and effect conformance on the rig (about 45 s for all 30 specs with 4 workers, no daemon, firmware or emulator):

```sh
pnpm nx:pilot run-many -t test-dsp-conformance                    # cached contract checks for all modules
pnpm nx:pilot run digikit/pluck:test-dsp-conformance               # fixed machine cases on both devices
pnpm nx:pilot run @digi/sharc-rig-kit:test-dsp-conformance-all-modules     # uncached, accepts selectors and report overrides
DIGI_CONFORM_MODULES=fadedlimes/analog DIGI_CONFORM_DEVICE=dt2 DIGI_JOBS=4 DIGI_CONFORM_REPORTS=/tmp/reports \
  pnpm exec vitest run --config vitest.host.config.ts --project sharc-rig-conformance conformance/machine.test.ts
```

It replaced the Python suites (`tests/modules`, retired in T1g phase 6, [ledger](../../docs/plans/ledgers/t1g-retirement.md)) with the same case list, the same pass set and the same failure messages for the negative
fixtures. The worst steady block of each (module, device) is the `dsp_cost_voice` or `dsp_cost_fx` of module.toml. Reports are
`dist/conformance-rig/<id>@<device|fx>.json` (`DIGI_CONFORM_REPORTS` moves them). Reports sit in the worktree's own `dist/`, and each records its `worktree`. The fixed merge
targets write and restore their own directories under `dist/conformance-rig/merge/`.
The explicit target and raw Vitest accept `DIGI_CONFORM_MODULES`, `DIGI_CONFORM_DEVICE` and
`DIGI_CONFORM_REPORTS`. The explicit target runs uncached so those invocations write fresh
reports. `module:check` refuses to write a cost from a report of another worktree.

The cost writer, `patchkit-tools uses set --id MODULE --device dt2 --dsp-cost-voice N` (or `--dsp-cost-fx N`), edits `[uses.<device>]` of the
module.toml like `pk_modcheck.write_uses` does: only the lines of the keys given change, comments and other keys stay, and the file
is written only when a count differs. It prints `wrote PATH` or `unchanged PATH`.

## Sound checks (`tests/rig/*.toml`)

A module keeps the checks of how it sounds in `modules/<kind>/<author>/<name>/tests/rig/*.toml` and one entry file, `tests/rig.rig.test.ts`
(`import { rigSuite } from '@digi/sharc-rig-kit/suite'; rigSuite(import.meta.dirname);`). Nx infers `<module id>:test-dsp` from that file
(cached; inputs: the module, the kit, the two adapters, the SDK, the device profiles and the hashes of `patchkit` and `sharc-rig`; no
daemon, firmware or emulator). `pnpm exec vitest run --config vitest.host.config.ts --project module-rig <module dir>/tests/` runs one.

```toml
[[case]]
name = "c4 sounds"
device = ["dt2", "dn2"]           # default both; an effect has no device
context = "friendly"              # default: a hostile context for every block
[[case.step]]                     # a machine case plays steps; note, vel and parameters stay from step to step
note = 60
vel = 100
params = { decay = 0x4000 }       # parameter words by manifest id
blocks = 200
trigger = true                    # default; release = true sends a note-off in the first block
[[case.check]]
kind = "rms"                      # see below; `blocks = [first, end)` limits a check to some blocks of the case
min = 0.05
max = 0.5
```

An effect case has `[case.input]` (`kind` = `sine` with `freq` and `amp`, `table` with a `file` of float32 words (64 per block: left,
then right), `square-noise`, or a test signal of the conformance cases), `observe = "scratch"` (the effect's own block, the default) or
`"master"`, `mix` (a float32 word) and steps with `params_f32 = [..]` (the effect's float parameters), `blocks`, `ramp_f32 = [from, to]` (parameter 0 takes a new value in every block, evenly from `from` in the step's first block to `to` in its last) and `mix` (a float32 word written to the row before the step's first block: a MIX change during the run, which the adapter ramps over the next block).

A machine that plays a sample has `[[case.pool]]` tables (`index`, `frames`, `rate`, `channels`, `token`, `planes` = a file of int16 words, left then right;
the kit publishes the planes and the record before the first block), `pool_ctl` (the data symbol of the control sets: the count word must be 0 after every
block), `right = true` (DT2: render the odd voice after each block; checks take `channel = "right"`) and step `pokes = [["rec", word, value]]` (`rec` or
`ctl` of the first entry). `track` plays a track other than 0, `record_word` writes the voice record's word +0x1b8.

Every case also holds the implicit rules of the conformance run (the call returns, the context registers and the runtime guard are
fine, the module writes only its own memory, the output is finite). Check kinds: `rms`, `peak` (`min`, `max`), `dc` (`max`), `no-clip`
(`limit`, default 1), `finite`, `silent-after` (`block`, `max`), `decay-time` (`db`, `min`/`max` seconds), `pitch-hz` (`note` or
`expect`, `cents`, `method = "crossings"` or `"bandpass"`, `skip_periods`), `tone` and `tone-stable` (effects), `sample-at`, `differs`
(`other = [first, end)`), `voice-ends` (`within`, `after`), `instructions` (`max`, a number or `"claim"` for the module's `machines.voice_cost`; `of` = `first`, `steady` or `idle`),
`cursor` (a word of the voice's state block, `signed`, `tol`), `voice-active`, `tone-fit` (least-squares amplitude of a tone), `description`, `state-word`,
`state-untouched-beyond` and `master-equals-input`, `master-equals-scratch`, `scales-input` (effects; `gain`, error within `rel_peak` of the reference peak, default 2**-20), and the references `matches-table` (`file` of float32 words next to the toml,
`atol`, `channel`) and `same-as` (`sha256` of the float32 words). The analysis is `packages/sharc-rig-kit/src/analysis.ts`, tested on
synthetic signals. A reference table is the output of the old float32 model of the module (or of the rig, for a new pin) as float32
words; changing one is a re-pin and needs review like a PCM pin of `tests/scenarios`.

A `same-as` pin comes from the rig itself: a machine case with a `same-as` check names one device (an effect case runs on each device its manifest builds DSP for; its pin is one file, key `fx`, taken from the first device), and `DIGI_RIG_PIN=1 pnpm exec vitest run --config vitest.host.config.ts --project module-rig <module dir>/tests/`
runs no checks and writes the words hash of every `same-as` signal into its `sha256` line (`pinRigFile` in `soundcheck.ts`; the n-th `sha256` line belongs to the n-th `same-as` check of the file) and prints `pin CASE [device] HASH`.
Every machine case runs twice with all module state filled differently: the module's `.PKBSS` and the voice state blocks (the state array is a bss run in the rig's data layout) hold NaN words in the first run and a seeded integer pattern (`FILL_SEED`) in the second (`MachineRigOptions.poison` default true, `fillSeed`). The case fails with kind `initial state` when the two outputs differ in any sample: the output does not depend on the initial state, so a read of state the machine never wrote shows, float or integer, and a NaN output fails the finite rule. That is a machine bug to report, not a value to pin. The adapter's `note_on` clears the first `clear` bytes of the voice state, as on the device. `poison = false` on a case zeroes the memory, skips the second run and needs a `poison_reason`. A `MachineRig` refuses to open a machine whose device is missing from `build/gen/gallery.json` or has no parameter there (`galleryGaps`; `module:check` writes the gallery).
The machine note pins of analog, bd, pd and pluck are `tests/rig/equiv-note.toml`: note 60, velocity 100, default parameters, 375 blocks (0.25 s) in a friendly context, one case per device (pluck adds a second note, 67, for 375 blocks).

## Pluck test coverage

| Assertion | Owner and scope |
| --- | --- |
| Loop period across the note and TUNE grid, bounded model output | `test_pluck_range.py` exercises the float32 model. The same file probes the real SHARC state at the corners. |
| Sound, pitch, retriggers, idle and ending behavior | `digikit/pluck:test-dsp` runs the sound cases in `tests/rig/`. The model tables, pitch, corner and voice lifecycle checks run on DT2. The numeric two-note fingerprints and initial-state check run on DT2 and DN2. |
| DSP contract and budget | `digikit/pluck:test-dsp-conformance` uses the shared machine suite on both devices. Its limits, corners, modulation, long-note, retrigger and write-set cases check returns, context, bounded samples, memory ownership and instruction cost. |
| Controls and registration | The four controls in `src/module.c` are declaration tables. The rig reads knob slots, defaults and ranges from the generated gallery. SDK host tests exercise the shared builder contract. Runtime fixture tests check machine rows and parameter state, and the module's device load checks its real pack, published voice row and type. The shipped DT2 pages scenario exercises the actual panel. |
| Runtime loader integration | `core/runtime-fixture-tests:test-device` exercises the common upload and load assertions with `test/sine` on both devices and the machine with its own page, `test/dyn-dn2`, on DN2. `core/runtime:test-assembly` exercises the loader seams on the host. |

A Pluck DSP-source edit selects the pack and both rig checks. An edit to its private
ColdFire source is outside the rig inputs. Device-load conformance follows the same
packed-module policy as other shipped modules. It covers USB upload, persisted bytes,
reboot, registration and runtime faults.
The DT2 menu scenario is available through `module:check`
with the module's host and generic rig conformance checks. The SRC page of a run-time machine (one page) is checked by
`core/services/machines-rows-tests:test-device--machine-rows-and-source-page--dt2`.

```sh
pnpm nx:pilot run digikit/pluck:test-dsp
pnpm nx:pilot run digikit/pluck:test-conformance         # shipped load on DT2 and DN2
pnpm nx:pilot run core/runtime-fixture-tests:test-device # representative fixture loads
mise run module:check -- digikit/pluck                  # includes the module's DT2 menu scenario
pnpm nx:pilot run core/services/machines-rows-tests:test-device--machine-rows-and-source-page--dt2
```

## Classifying a changed pin (fingerprint, report, plots)

A `same-as` check is gated by the pin's fingerprint with its tolerances, or by the `sha256` (bit-exact) when the check has `exact = true` or the pin is a v1
fingerprint (format and tolerances: "PCM pins"). Each pinned case has a fingerprint in `tests/rig/fingerprint/<key>.json`
(plain numbers; v1: peak, onset sample, RMS per 32-sample block, 64 log-spaced band levels from 40 Hz to 22 kHz; no audio; v2 adds more). `<key>` is
`<module>.<device>.<case name>` in lower case (`rigKey` in `packages/sharc-rig-kit/src/fingerprint.ts`). Writing a pin (`DIGI_RIG_PIN=1`, above) writes the
fingerprint and the local cache `out/rig/<key>/ref.f32` (the pinned output; not committed; `out/` is shared by the worktrees, so keys name module, device and case).

When the hash differs, the failure message adds a one-line verdict from `classify`:

```text
[dn2] same-as: the words hash is f2c3d9..., the pin is 00c3d9...
  real change: difference -13.7 dB re the signal, level -2.0 dB, onset 64 -> 64, moved blocks 2-374, moved bands 62-69 Hz -2.0 dB; 84-84 Hz -2.0 dB; 102-20942 Hz -2.0 dB
```

| Verdict | Meaning |
| --- | --- |
| `identical` | the output equals the cached output bit for bit |
| `time-shift` | the output is the cached output shifted by k samples (cross-correlation, -256..256); says whether the overlap is bit-identical |
| `rounding` | the difference is at or below -100 dB re the signal and the band spectrum is unchanged (0.05 dB) |
| `real-change` | the difference, the level change, the onset and the blocks and bands that moved by more than 1 dB |
| `fingerprint-only` | no cached output (a fresh checkout): the new fingerprint against the stored one; it cannot tell rounding from a phase change |

The report writes `out/rig/<key>/out.wav`, `ref.wav` (when the cache exists) and `plot.png` (waveform of the output over the reference, the difference, the band spectra of both) for every pinned case and prints one line per case. It runs the cases and changes nothing in the repository:

```sh
DIGI_RIG_REPORT=1 pnpm exec vitest run --config vitest.host.config.ts --project module-rig modules/machine/fadedlimes/analog/tests/
# DIGI_RIG_REPORT_FILE=PATH appends the lines to PATH (default: the temp directory, rig-report.txt)
```

Real lines of the report (after `DIGI_RIG_PIN=1`, the cache holds the pinned output):

```text
fadedlimes-analog.dn2.note-60-at-the-default-parameters-is-pinned-dn2: pin matches; identical: the output equals the cached output bit for bit
  .../out/rig/fadedlimes-analog.dn2.note-60-at-the-default-parameters-is-pinned-dn2/plot.png
```

On a fresh checkout there is no cache: the verdict is `fingerprint-only` (`envelope, bands and onset equal the pin` when nothing moved). A machine whose device is missing from `gallery.json` prints `not run: ...` (run `mise run module:check ID`).

## Adapter tests on the rig (`tests/*.rig.test.ts`)

The tests of the SHARC image modules are Vitest files under `runtime/platform/{dsp-voice,fx,sample-pool}/tests/`.
They use the kit classes by `import { ... } from '@digi/sharc-rig-kit'` and run with `pnpm nx:pilot run core/<name>:test-dsp` (same inputs as the sound checks above).
The SDK's own DSP routines are tested the same way in `sdk/tests/dsp/*.rig.test.ts` (`pnpm nx:pilot run sdk:test-dsp`): a small harness object includes the SDK files and calls the routine with `DK_CALL` (the resonator bank, its band and the `DK_EXP2` and `DK_TAN` macros).
The kit has three rigs for them:

- `RawRig` (`raw.ts`): objects placed at bases the test names, data at its alignment, stand-in externs; `call(symbol, regs, { reads, readRegs })`, `poke`, `peek`.
- `FxRig` (`fx.ts`): the effect chain; `block` (master hook) and `sendBlock` (send hook; DT2 track buses with `setTrack`, DN2 slot buses with `setSlot`, `setSlotmap`, `setFade`; `setReturn`, `bus`, `prevGains`).
- `VoiceRig` (`voice.ts`) and `crumbRig()`: the dsp-voice wrapper with one routine; every call runs on a fresh core with the DM in `rig.dm`, so a test carries state by writing words back.

```sh
pnpm exec vitest run --config vitest.host.config.ts --project module-rig runtime/platform/fx/tests/fx-send.rig.test.ts --reporter=verbose   # prints instruction counts
```
