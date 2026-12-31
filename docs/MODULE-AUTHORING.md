# Writing a digikit module

This is the how-to for content modules. A content module adds a machine, an effect or a tool to a Digitakt II or a Digitone II. You build it
into a `.dkm` file. The digikit runtime loads the file from the card at boot. You do not patch a firmware image for it.

[MODULES.md](MODULES.md) says what a module is and why it is built this way: the entry point, the declaration tables, what is fixed in
`module.toml`, the load path and the versions. This guide gives the steps. The SDK headers and templates are described in
[sdk/README.md](../sdk/README.md).

Run every command from the repository root. Nothing here touches hardware. Flashing is a separate step (see "Safety and hardware" in
[PATCHING.md](PATCHING.md)). No file in the repository contains firmware bytes.

## DSP development loop

Start on the SHARC rig. It can tell you whether the module sounds and behaves
as intended without booting the instrument. Use the emulator for what the rig
cannot see, such as page controls, the real send route, and a saved project.

### Create and check

After [setup](#2-set-up), scaffold a gain effect with
`mise run module:new -- fx alice/crunch`. Use `machine` for a voice instead.
Declare controls and routes in `src/module.c` and implement the DSP in
`src/dsp/`. For an effect, keep the existing parameter word positions and
write only the wet signal. The framework owns MIX, routing, and track sends.
See [the effect declaration](#54-declaring-an-effect) and the
[DSP SDK kernels](../sdk/dsp/README.md).

Use the narrowest test that can observe the change. Start with a host test for
math or control mapping, then a rig case for the real DSP words and samples.
Keep device scenarios for integration the rig cannot prove.

```sh
pnpm nx:pilot run digikit/freqshift:test-dsp-conformance
pnpm nx:pilot run digikit/freqshift:test-dsp
mise run module:check -- digikit/freqshift
```

The first runs the shared DSP contract checks, including bounded output and
cost. The second runs the module's own named sound cases. `module:new`
gives machines and effects a `tests/rig.rig.test.ts` entry and a starter
case for the template's sine voice (`tests/rig/`) or gain effect (`tests/dsp/`). Before
accepting the results, replace the starter expectations with deterministic
cases and tolerances for what your DSP is designed to do. Use the generated
`rigSuite(import.meta.dirname)` entry to run them.
Use the [test-file guide](INSTRUMENTATION.md#dsp-test-files) and the
[FREQ SHIFT test file](../modules/fx/digikit/freqshift/tests/dsp/shift.dsp.ts) for an effect, the
[sound-check guide](../packages/sharc-rig-kit/README.md#sound-checks) for a machine.
`module:check` is the final module check and may boot an emulator. Check
both DT2 and DN2 for a module that ships on both.

### Render, compare and profile

Build the [offline renderer inputs](INSTRUMENTATION.md#render-and-compare-audio-from-the-cli)
if they are missing. This example keeps the input, build, route and block
fixed, and changes only the send amount. Use a fresh output folder for
each comparison.

```sh
run=out/runs/freqshift-send
mise run wb:cli -- module render digikit/freqshift --device dt2 \
  --case send/percussion --params-f32 20 --send-amount 0 \
  --profile-block 375 --out "$run/dry"
mise run wb:cli -- module render digikit/freqshift --device dt2 \
  --case send/percussion --params-f32 20 --send-amount 96 \
  --profile-block 375 --out "$run/wet"
mise run wb:cli -- --format json audio compare "$run/dry/render.json" \
  "$run/wet/render.json" --out "$run/compare"
profile_file=$(jq -r '.profile.file' "$run/wet/render.json")
mise run wb:cli -- --format json profile report "$run/wet/$profile_file"
```

- Listen to `audio.wav`. Check `render.json` for matching source inputs,
  the parameter values, peak, full-scale frames and instructions per block.
  If changing an idle or bypass path, check the expected unchanged samples
  as well as whether the active setting sounds different.
- Read `compare/comparison.json` for the differences. The CLI does not
  align or level-match WAVs. If you make level-matched listening copies,
  keep the raw WAVs for numeric comparison. For slow modulation, render
  long enough to hear more than one cycle. In this example `inputMatch`
  should be `same`, while `workload` is `different` because the send amount
  is part of the workload settings.
- The selected profile explains one block, not the whole render. Open the
  same profile via **Open capture…** in Workbench to inspect available
  functions and loops. The [worked SDK example](../sdk/dsp/README.md#worked-example-pluck)
  shows how to profile the same blocks of two builds without changing the module.

### DSP quality and listening checks

For every new machine or effect, run the module's `test-dsp` behavior checks
and the shared `test-dsp-conformance` target. Also listen to a repeatable A/B
in a techno-style mix and with a second musical source that exposes the
module's role. Use a held stab for motion or pitch, sparse hits for tails, or
a sustained bass or lead phrase for a pitched machine. Choose material that
makes the expected effect easy to hear. [ITU-R BS.1116](https://www.itu.int/rec/R-REC-BS.1116/en)

The shared conformance inputs live in `packages/sharc-rig-kit/src/fx-baseline.toml` and
`packages/sharc-rig-kit/src/machine-baseline.toml`. An effect puts its stimuli and expectations in
`tests/dsp/*.dsp.ts`, a machine in `tests/rig/*.toml`. Each step holds values for a number of
32-sample DSP blocks, and each check measures the output against a bound or a reference table.
**Run rig report** and `wb module quality` run the baseline and the TOML cases, and include a default
listening comparison.
Use `tests/listening.toml` when a different scene or FX settings make the module easier to hear.
[Quality report workflow](INSTRUMENTATION.md#report-a-modules-declarative-dsp-checks)

- **Send FX.** Use the `send/percussion` example above with amount `0` for A
  and a representative active amount for B. Keep the device, source and DSP
  settings fixed. The 132 BPM scene sends syncopated hats over a dry kick
  and bass. `send/texture` is a repeatable second source with a held stab.
  [Send render controls](INSTRUMENTATION.md#listen-to-a-send-return)
- **Master insert FX.** Use the same stereo mix for both passes. Compare MIX
  at zero with the intended MIX on the actual master insert route. Feed the
  original generated dry mix to `FxRig.block` with fresh state for each pass,
  or replay a fixed project in the emulator and capture its master WAV.
  The CLI's `send/*` scenes exercise the send hook. Its other FX renders
  use named conformance cases on the master insert.
  [Inputs and MIX of a test file](INSTRUMENTATION.md#a-play-with-fixed-values)
- **Machine.** Compare the backing alone with the same backing plus the new
  part. Keep a solo render and fix note timing, pitches, velocities and
  parameters across repeated comparisons. Mix a solo rig render over the
  generated kick and bass manually at a fixed gain and onset, or capture the
  same saved emulator project with the new track muted and active.
  [Generated backing](../packages/sharc-rig-kit/src/listening-stems.ts) · [Saved workspaces](WORKBENCH-WORKSPACES.md)

On a running emulator with DSP audio, start a take with
`mise run emu:ctl -- call pcm.tap action=capture path=ABSOLUTE_WAV_PATH`.
Replay the same bars from the same starting state for A and B, then finish
each take with `mise run emu:ctl -- call pcm.tap action=capture_stop`.
Select the session socket explicitly when more than one emulator is running.
[Control socket commands](CONTROL.md#command-line)

Keep the raw WAVs with their render manifests or a capture manifest you write.
Record the build, device, route, source or project, seed when applicable,
settings, playback window and duration. For manual mixes record the stem
gains and offsets. Compare raw peak and RMS, clipping, relevant onset or tail
timing, and mean and worst DSP block cost when available. Note which changes
in gain, harmonics, motion or stereo image were intentional. For timbre,
match perceived levels on separate listening copies and log the gain applied.
Use programme loudness and true peak where useful, with tolerances set for
the module and its intended use. [AES17](https://aes.org/publications/standards-store/?id=21) · [ITU-R BS.1770](https://www.itu.int/rec/R-REC-BS.1770/en)

Check each declared FX route at its neutral level and a representative active
setting. If you cannot play the WAVs, mark human listening review pending in
the manifest.

Pick a few probes from the relevant rows. Cover a typical setting and the
limits or transitions most likely to cause trouble. Use the rig's named sound
checks where they fit and inspect waveforms or spectra for the remaining probes.

| DSP family | Test signal and checks |
| --- | --- |
| All | Start in silence, run an active passage with a live in-range control change, then return to silence. Include quiet and hot inputs where applicable. Check for clicks, finite output, DC, peak, clipping and instruction cost. |
| Oscillator, FM or sampler | Low, middle and high notes, a retrigger or release, and a known sample for a sampler. Check pitch, onset, decay, loop seams and high-note aliasing. |
| Filter | An impulse or swept sine at fixed settings. Check cutoff, resonance and gain. An exponential sweep can separate distortion for weakly nonlinear, approximately time-invariant settings. [Farina's swept-sine method](https://angelofarina.it/Public/Papers/134-AES00.PDF) |
| Shifter, modulation or spatial | A tone for shift and image rejection, a broadband noise spectrogram for moving notches, and stereo input for channel behavior and mono compatibility. Inspect several cycles for steps and clicks. [Barberpole phaser measurements](https://www.ntnu.edu/documents/1001201110/1266017954/DAFx-15_submission_67.pdf) |
| Nonlinear | Low and high level tones, a two-tone input or a high-frequency sweep. Check gain, harmonic and intermodulation products, and aliasing from hard edges. [Clipping and aliasing examples](https://research.spa.aalto.fi/publications/papers/dafx16-blamp/) |
| Delay, reverb or dynamics | An isolated hit and silence for delay timing, feedback and decay. Use a level step or repeated hits for attack, release and pumping. |

Run the quality report after defining the module's expectations. For the
comparison above, add its saved comparison file to the report.

```sh
mise run wb:cli -- module quality digikit/freqshift --out "$run/quality" \
  --comparison "$run/compare/comparison.json" --emit json,markdown,html
```

Review `quality.md` and keep it with `quality.json`. The report records
the declarative checks' observed values, expected tolerances and results.
Repeat `--comparison FILE` to link the second source or additional route
comparisons. Keep `quality.html` and `quality-media/` beside the report when
moving it. In Workbench, go to **DSP**, choose **Open report folder** and
select the output folder. With a saved workspace open and the report's module
selected, choose **Save to workspace** to keep the report with that workspace.
Keep the shared conformance result and listening notes with the report.
[Report a module's declarative DSP checks](INSTRUMENTATION.md#report-a-modules-declarative-dsp-checks)

### Test a module in an emulator fixture

In desktop Workbench, choose **Emulator**, select the module in **DSP**, and click
**Run target test** under **Target fixture**. If an emulator is unloaded, choose the
device profile there. The fixture boots an isolated sparse card with the module and
its dependencies, then sets up Track 1. Workbench plays the two captured WAVs in the
fixture panel and displays the report folder.

Send effects use the same source and change its send from zero to the test amount.
A master effect compares the same source across two boots, with the effect active in
one. Machines compare a known probe machine with the selected module's first machine.
A machine that declares the `sample-pool` conformance fixture gets a deterministic sample.
Without authored checks, every fixture checks that both takes peak between -60 and -0.2 dBFS.
Effects also check that the wet take audibly differs from the dry one (`band-change`: level, spectral or time-varying
change of at least 1 dB). A send module can override the default send scenario with one version 1 TOML file in
`tests/target/`.

From a configured checkout with the acceptance firmware and its [emulator ready inputs](DEVELOPMENT.md#ready-states), run:

```sh
mise run wb:cli -- module fixture-test digikit/ascend --device dn2 \
  --out out/runs/ascend-target-fixture --progress
```

The output directory contains `target-test.json` and the completed WAV takes.
The command runs the same native fixture core as the desktop DSP page: the NodeHost
(`packages/workbench-core/src/node/fixture-port.ts`) starts the `dsp-fixture` binary (`DIGI_DSP_FIXTURE_BIN`, else a
release build on demand, `tools/devtools/fixture_launch.ts`) and drives it over stdio. A failed run also leaves
`failure.oled`, the screen at the failure. The core reserves its own folder under `out/runs/dsp-target-*`; `--out` receives a copy of that folder
and must be empty or absent.
Sample-pool fixtures also require the sample converter from `mise run wasm:dksample`.
`--project-flow [--test-slot N]` rehearses the project flow of the physical test on the private card (it also carries `digikit/remote` and
`digikit/project-manager`): the fresh boot project is saved in slot 1 as the original, the test project is created and saved in slot N (2 to 128; without `--test-slot`, the highest empty slot),
and after the test the original is loaded again. The report lists these steps and the restoration.
For a physical target, use the live send test below with USB audio.

### Test a send effect on a prepared target

Load the effect as the only active send on the target. Load the current debug module, `digikit/project-manager` and enable Remote Control.
Save your current project: the test creates a new project, so unsaved changes are not kept, and the device does not report them.
In Workbench the test creates its own test project in the slot you choose (an empty one: it is overwritten), opens Track 1's FX send page,
and loads your original project again at the end. The journal of the run is kept until the original is loaded again, so an interrupted run
offers **Restore original project N now** at the next start. The `wb ... target-test --prepared` command still takes a project you prepared
(stopped, recording off, Track 1's FX send page open with the effect on encoder A, one repeatable sound).

In Workbench, choose the target and the effect under **DSP**. Select the module scenario in
**Selected target audition**, use the default send test, or open a TOML file with **Open script…**. Enter the test slot and the slot
of your original project (**Read from log** fills it from the runtime log when the log has one), tick **I have saved my current project**
and click **Run target test**. The report shows the observed send amounts and audio checks. Use
**Save target report** and the WAV controls to keep the evidence.

Module scenarios are discovered in `tests/target/*.toml`. Version 1 verifies the send route, sets a
dry send of zero, captures dry, sets a positive send, captures wet, and then runs `check` steps on the two takes.
Between the verify and the first `check`, a `set-param` step sets any other Sound word of a track to an exact value through the firmware
(`track` 1 to 16, `encoder` 0 to 7, `word` 0 to 255, `shift` (default 8: the value is the raw word `>> shift`), `value`).
It turns the encoder and reads the word back through the parameter observer until it is exact (`ParamSetter`, the loop `set-send` plays), and fails with the value it
reached otherwise. It does not navigate: the panel must be on the page of the encoder, and the value is not restored when the run ends (the send is).
A `check` step is a check of the rig's vocabulary ([Sound checks](../packages/sharc-rig-kit/README.md#sound-checks): `kind` and its fields), evaluated
natively by `packages/dsp-quality` for the desktop app, `wb` and USB takes alike, with these fields in addition:
`take` (`dry` or `wet`), `other` (the second take of `differs` and `band-change`), `relative_to` (a take: the `amp` and `tol` of a
`tone-fit` are ratios to that take's tone at the same frequency), `onset` (`capture`, the default, or `auto`: the take counts from
the first frame above 0.1 % of its peak) and `channel` (`left`, the default, `right`, `mid`; `both` for `rms`, `peak`, `dc`,
`no-clip` and `finite`). Blocks are 32 frames from the onset. A take supports `rms`, `peak`, `dc`, `no-clip`, `finite`, `decay-time`,
`pitch-hz` (`method = "crossings"`), `tone`, `tone-stable`, `tone-fit`, `silent-after`, `differs` and `band-change`; kinds that need the
rig (`instructions`, state words, `cursor`, `master-equals-*`, `scales-input`, `same-as`, `matches-table`) are refused.
`band-change` compares the take with `other` in 64 log-spaced bands over windows of `window_frames` (8192): `level_delta_db`,
`spectral_change_db` (the gain-compensated change of the largest band, and the mean over bands) and `time_variation_db` (the standard
deviation over time of the per-band difference: a moving notch shows here, a static filter or a gain does not). Bounds:
`min_level_delta_db`, `max_level_delta_db`, `min_abs_level_delta_db`, `min_spectral_change_db`, `min_time_variation_db` (all must hold)
and `any_of`, a table of the same bounds of which one must hold. Every number measured is in the step's evidence.
Use a repeatable sound with an audible send effect. The report includes the original send and
the result of restoring it while the target remains bound.

Use the included ASCEND scenario or supply another target scenario TOML. For an
already running emulator daemon with DSP audio, supply its run directory.

```sh
mise run wb:cli -- module target-test modules/fx/digikit/ascend/tests/target/ascend-send.toml \
  --out out/runs/target-test-emu --emu --run-dir out/native/run --prepared
```

For hardware, supply the MIDI port and the USB audio input ID or exact name.
Use `mise run wb:cli -- audio reference inputs` to list audio inputs.

```sh
mise run wb:cli -- module target-test modules/fx/digikit/ascend/tests/target/ascend-send.toml \
  --out out/runs/target-test-usb --port "Digitakt II" --audio-input INPUT_ID --prepared
```

The command writes `target-test.json` and each completed `dry.wav` or `wet.wav`
to a new output directory. A failed step exits nonzero and keeps earlier
completed recordings. Use `--progress` to show completed steps and `--format json` to print the report to stdout.

### Instrument and check in Workbench

Use ordinary function labels and no extra instrumentation for hotspot or
block-cost work. The rig can attribute instructions to functions and loops.
On the emulator, use **Include DSP block costs** in Performance to find the
cost of calls on the actual route. Enable hotspot collection separately if
the emulator build supports it.

Add a breadcrumb only when you need to locate a state transition or fault.
In ColdFire C, include `<dk/core/trace.h>` and put
`DK_TRACE_LOG("mode change", mode);` where the state changes.
In SHARC assembly, include `"dk_trace.inc"` and put `DK_STEP(3, R0);` at the
boundary you want to mark. Use `R0` only if it is dead there. Pack or run a
separate debug build.

```sh
mkdir -p out/runs/freqshift-trace
mise run module:pack -- digikit/freqshift --device dt2 --trace \
  -o out/runs/freqshift-trace/freqshift-dt2.dkm
mise run dk:dev -- digikit/freqshift --device dt2 --store digikit/freqshift --trace --keys 'shot:ready'
```

The [SDK tracing guide](../sdk/README.md#tracing) shows where to read the
log and fault steps. Marks compile out without `--trace`. Use normal packs
for both sides of a cost comparison, and do not ship the traced pack.

When profiling a musical check, boot a [saved emulator workspace](WORKBENCH-WORKSPACES.md),
load the same project and pattern, and run the same playback window for A and
B. Record in Performance and save the `*.capture.json`. Open it offline
in Profile or run `mise run wb:cli -- --format json profile report FILE`.
Compare estimated mean and worst DSP block cost with the listening takes.
Counts from the rig or emulator are instructions, not measured hardware cycles.

## 1. What a module is

There are three kinds of content module. The packer infers the kind from what the module contains. `module.toml` has `[[machine]]` entries
for a machine, `[[fx]]` entries for an effect, and neither for a tool.

| Kind | What it does | Language | What you write | Template |
| --- | --- | --- | --- | --- |
| machine | A new sound source. It renders one voice. | C for the declaration, SHARC+ assembly for the voice | the tables in `src/module.c`; `render`, `note_on`, `desc` in assembly | `sdk/templates/machine` |
| effect | An effect on the master block or on a send bus. It has its own FX page. | C for the declaration, SHARC+ assembly for the effect | the tables in `src/module.c`; `process`, `desc` in assembly | `sdk/templates/fx` |
| tool | ColdFire code. It adds commands, reads the store or reacts to the UI loop. | C | `dk_module` with `init`, `fini`, `tick`, `menu` | `sdk/templates/tool` |

The `core/*` modules are patched into the firmware. They are not content modules. They are described in [modules/README.md](../modules/README.md).
The author `core` is reserved for them. The author `test` is reserved for fixtures. The author `fx` and the module names `dk` and `fx` are refused, because the device keeps its own settings under `fx/` and `dk/`. Use your own author, or `digikit` for the project's modules.

## 2. Set up

Install once:

```sh
mise install                  # uv, pnpm, Rust and the other pinned tools
mise run setup                # uv sync and pnpm install
mise run patch:toolchains     # the ColdFire (m68k) compiler and the SHARC+ assembler, into out/tools
```

`patch:toolchains` takes about 15 minutes. It installs into `out/tools`, never globally.

To run a module in the emulator you also need your own stock firmware in `firmware/`: `Digitakt_II_OS1.17.syx` and `Digitone_II_OS1.12.syx`.
Never commit these files.

Check the setup after you create your first module (section 3):

```sh
mise run module:build -- modules/machine/AUTHOR/NAME --check     # fails when the built object in out/cache/dko is stale
```

## 3. Start a module

```sh
mise run module:new -- KIND AUTHOR/NAME [--dir DIR] [--title T] [--short S] [--no-build]
```

| Part | Meaning |
| --- | --- |
| `KIND` | `machine`, `fx`, `tool` or `lfo-shape`. `lfo-shape` is the template of an LFO shape pack. The pack is a tool: it goes to `modules/tool/AUTHOR/NAME`. |
| `AUTHOR/NAME` | The module id. The author has lowercase letters, digits and dashes. The name is lower snake case. `core` and `framework` are refused. |
| `--dir DIR` | Write `DIR/NAME` instead of the repository folder. |
| `--title T` | Display name, 1 to 19 characters. Default: the name in Title Case. |
| `--short S` | Short name, 3 to 6 characters of A-Z and 0-9. Default: the first 4 letters of the name in upper case. |
| `--no-build` | Write the files, but do not compile. |

Examples:

```sh
mise run module:new -- machine alice/drone
mise run module:new -- fx alice/crunch --title Crunch --short CRU
mise run module:new -- tool alice/hello --dir ~/my-modules
```

The command runs an Nx generator (`tools/generators/module`). It checks the name, copies the template of the kind, replaces the names, runs `patchkit gen` and builds it.
You start from code that compiles. Nothing is written when a check fails; when the generation or the build fails, the files stay and the message says what to run.

```console
$ mise run module:new -- fx alice/crunch
created modules/fx/alice/crunch
next: mise run module:check -- alice/crunch
      mise run module:pack -- alice/crunch --device dt2
      mise run dk:run -- alice/crunch --emu --seconds 10    # needs `mise run workbench` running
```

`mise run module:new -- service NAME` makes a runtime service instead (`services/NAME`, [DEVELOPMENT.md](DEVELOPMENT.md) "Module loop").

| Kind | Folder | Files you get |
| --- | --- | --- |
| machine | `modules/machine/AUTHOR/NAME` | `module.toml`, `README.md`, `src/module.c` (the declaration), `src/dsp/NAME.s` (a sine voice with one level parameter) |
| effect | `modules/fx/AUTHOR/NAME` | `module.toml`, `README.md`, `src/module.c` (the declaration), `src/NAME.h` (the parameter words), `src/dsp/NAME.s` (a gain effect with one knob and a page) |
| tool | `modules/tool/AUTHOR/NAME` | `module.toml`, `README.md`, `src/c/NAME.c` (`init` logs a line, `fini` is empty) |

The command ends with the next commands: `module:check`, `module:pack` and `dk:run -- AUTHOR/NAME --emu --seconds 10` (section 8).
`dk:run --emu` needs a running emulator that is not paused: start `mise run workbench` (or `mise run emu:serve -- --free`) in another shell first. To change a module and see it on the screen in a few
seconds, use `mise run dk:dev` (section 8).

For a folder outside the repository, list the parent folder in `PATCHKIT_MODULES` (several folders: separated by `:`). The module tasks find
the module through it. With `--dir`, `module:new` prints the variable you need.

```sh
export PATCHKIT_MODULES=~/my-modules
mise run module:check -- alice/hello
```

## 4. The module folder

```text
module.toml        the manifest
src/module.c       the declaration tables of the machine or effect, and `dk_module`
src/NAME.h         optional: parameter words shared by C and assembly
src/dsp/NAME.s     SHARC+ assembly (machine, effect)
src/c/NAME.c       ColdFire C (tool)
tests/             the module's own tests: test_*.py, *.test.ts, scenarios/*.toml (section 8)
README.md          for a player: what the module does, in one or two sentences
gallery/icon.svg   optional card icon
build/gen/         generated: module_ids.h and gallery.json (section 6)
```

Commit `build/gen/`. Do not commit built objects: a content module has no `build/*.dko.json` in its tree. `patchkit build` and `patchkit pack` keep
the objects in the cache `out/cache/dko/<module id>/<object path>`, keyed by the hash of the sources, and build what is stale. Only `core/*`
modules commit their objects (`mise run check:layers` fails when a content module has one). The browser has no compilers: the web build runs
`patchkit build` and puts the objects from the cache into the gallery bundle.

Do not edit anything in `build/gen/`. A `.dkmod` export leaves out `build/` and `tests/` (section 11).

## 5. The manifest and the declaration

`module.toml` holds what must be known before any module code runs. Everything else is declared by constant tables in `src/module.c` (sections 5.2 to
5.5). You write one declaration for both devices. The device profile (`devices/digitakt-ii.toml`, `devices/digitone-ii.toml`) fills in what is
specific to a device. [MODULES.md](MODULES.md) explains the split.

### 5.1 `module.toml`

`[module]`:

| Key | Meaning |
| --- | --- |
| `id` | `AUTHOR/NAME`. The author `fx` is refused at pack and load (the FX routing keeps its settings under `fx/`). |
| `version` | `major.minor.patch`. Change it for every release. |
| `name` | Display name: 1 to 19 printable ASCII characters, each main word with a capital (`Frequency Shifter`, `Fast USB Transfer`); a machine's name may be in capitals, as the instrument shows its machines (`PLUCK`). The MODULES list and the INFO page show it; `patchkit pack` writes it into the file and refuses a longer one. |
| `category` | `machines`, `fx`, `ui`, `tools` or `test`. A group name for the folder and the gallery. |
| `type` | `machine`, `fx` or `tool` (the name of the kind folder under `modules/`; `raw` and `framework` are internal). An LFO shape pack is a `tool`. The value `lfo-shape` is for old files only. `module:check` uses it to choose the conformance suite. |
| `author` | The author part of the id. |
| `status` | `experimental` or `stable`. |
| `summary` | One sentence for players, 120 characters at most, ending with a full stop. |
| `dynamic` | `true` for a machine or an effect. The templates set it. |
| `ports` | Firmware versions the module names: `["dt2-1.17", "dn2-1.12"]`. |
| `requires`, `conflicts` | Other module ids. Empty for most content modules. Each id in `requires` must be a module of the repository: a platform module of the firmware (`category = "core"`, `role = "adapter"`, such as `core/ui`) is written to the file as a platform need that the device checks before it loads the module; any other module only orders the build. An id that is no module is refused when packing, in the native and the browser build alike, naming the module and the id. |
| `site` | `false` keeps a developer tool off the public site. The desktop workbench still has it. Leave it out for a module meant for users. |

`[targets]` records the test status for each firmware: `untested`, `experimental` or `stable`.

`[[machine]]` and `[[fx]]` list what the module declares. One entry per machine or effect:

| Key | Meaning |
| --- | --- |
| `id` | Lowercase letters, digits, `-` and `_`. It is the identity of the machine or effect in saved projects and kits: never rename it after a release. |
| `dsp` | Optional. The prefix of the DSP entry symbols, when it is not the id. The symbols are `_<prefix>_render` and `_<prefix>_note_on` (machine), `_<prefix>_process` (effect), and an optional `_<prefix>_desc`. |

An id names the machine or effect only. The position of the entry in its list is its index: `patchkit gen` writes it to
`build/gen/module_ids.h` as `DK_MACHINE_ID_<ID>` or `DK_FX_ID_<ID>`; the table of the machines or effects holds the same ids in the same order. Do not change the order after a
release. A tool has neither list.

`[[record]]` lists a record of a generic kind that `init` emits with `dk_record_add` (a kind that a service owns and that has no builder, such as `lfo_shape`): `kind` is the kind's lower-case name from `sdk/decl` `[records.kinds]` and `id` a local name for the record (the shape of an `lfo_shape`). Its key is `hash24(<module id>:<id>) << 8`: `patchkit gen` writes it to `build/gen/module_ids.h` as `DK_KEY_<ID>`, and `init` writes that constant as the first word of the record body. The packer writes the keys into the header table, so the boot planner refuses a kind no service owns and a key that another module of the selection has before the module loads. Machines and effects are declared in tables, not as `[[record]]`.

An `lfo_shape` record is an LFO waveform: the body is the key (`DK_KEY_<ID>`), a 4-character name (space to tilde; the Digitone II shows the first 3) and 32 samples of `int16` (Q15), 72 bytes after the 8-byte record header (80 bytes). The `lfo` service gives the shape a value of the LFO WAVE parameter from 7 up (kept across boots in the settings key `lfo.shapes`, never 0x80 or more), and the LFO tick reads the samples with linear interpolation, 32-bit phase to Q31. A shape with no negative sample is unipolar. The service refuses a record whose key the module's header table (`[[record]]`) does not list. A sound that holds the number shows ERR and runs like RAND without the service, and runs as the triangle when the module is not loaded. Start from `module:new -- lfo-shape AUTHOR/NAME` (`sdk/templates/lfo-shape`, section 5.10).

`[uses.dt2]` and `[uses.dn2]` hold the rows the module takes on each device: `"machines.types"`, `"machines.param_rows"`, `"machines.page_rows"`, `"core.arena"` and, for an effect with a page, `"fx.param_rows"` and `"fx.send_rows"` (the pool names of docs/plans/extensibility.md section 11; a key with a dot is written quoted), and the DSP cost
(`"machines.voice_cost"` for a machine, `"fx.cost"` for an effect: instructions per block). `mise run module:check -- AUTHOR/NAME` builds the current
system package and installs it on the temporary emulator card before running `init`. It writes the measured rows and `build/gen/gallery.json`,
then measures the DSP cost in conformance. Never write these by hand. The device menu and the packer use them to tell whether the
module fits.

`[[object]]` names a built object:

| Key | Meaning |
| --- | --- |
| `path` | The built object, for example `build/NAME-dsp.dko.json`. |
| `sources` | The sources `module:build` compiles into it. All sources of one object are for one CPU. |
| `place` | `dsp.l2` for SHARC+ code, `cf.expansion` for ColdFire code. |
| `devices` | Optional: `["dt2"]`, `["dn2"]` or both. Default: both. |

`src/module.c` is an `[[object]]` with `place = "cf.expansion"`. The SDK sources a module uses are linked by the packer: do not list them.

A manifest with `[[voice]]`, `[[param]]` or `[[page]]` is refused: parameters and pages are declared in the source.

### 5.2 Declaring a machine

A machine is declared by constant tables in `src/module.c` (`<dk/platform/declaration.h>`); no code runs. This is
`modules/machine/fadedlimes/analog/src/module.c`, shortened to one parameter:

```c
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "analog", .label = "Analog", .short_label = "ANA"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def), .id = "det", .unit = "analog", .label = "Detune", .short_label = "DET",
     .glyph = &dk_glyph_pitch_detune, .max = 127 << 8, .def = 40 << 8},
};
const uint32_t dk_module_parameters_count = sizeof dk_module_parameters / sizeof dk_module_parameters[0];
```

with this in `module.toml`:

```toml
[[machine]]
id = "analog"
dsp = "va"
```

The `[[machine]]` entries and the machine table hold the same ids in the same order. The module also commits `declared_ids.txt` beside
`module.toml`, which `mise run module:pack -- ID --device dt2 --write-ids` writes: a saved project names a value by its id, so you can add an
id but not remove, rename or reorder one.

A knob's place on the device follows from the knobs before it, so declare a new knob last. A machine knob with `DK_PARAM_KEEPS_LEVEL` never takes the knob that is the
track's level: it passes that knob by and takes the next free place (on the Digitakt II, a word of the sound). `declared_ids.txt` records the flag, so a build refuses a
change of it, which would move a value. A build also refuses a knob that has no free place on a device.

A list knob can stop offering an option that saved sounds already hold: `offered` and `retired` (`DK_OFFERED`, `DK_RETIRED`) declare what the knob steps
through, and `depends` names the knobs that count only under the new options. See `dk_parameter_def` in
[`<dk/platform/declaration.h>`](../sdk/include/dk/platform/declaration.h); `digikit/shot` is the example.

Give each knob its own id. The device names a knob by the module and the id only, thus an id is used one time in the module, in all its
machines, effects and settings. The label can be the same on two knobs:

```c
    {.size = sizeof(dk_parameter_def), .id = "kick-decay",  .unit = "kick",  .label = "Decay", .short_label = "DEC", .max = 127 << 8},
    {.size = sizeof(dk_parameter_def), .id = "snare-decay", .unit = "snare", .label = "Decay", .short_label = "DEC", .max = 127 << 8},
```

If two knobs have one id, the packer stops with `"decay" is used by kick and by snare: give each knob its own id; the label may stay the
same`.

The fields of `dk_machine_def`:

| Field | Meaning |
| --- | --- |
| `id` | 1 to 31 characters: lower-case letters, digits, `-` and `_`. |
| `label` | Display name, 23 characters at most. |
| `short_label` | Label in the machine list and on the tab of the knob page. |

A module source that still calls `dk_machine_add` or `dk_fx_add` no longer builds, and a module packed from one is refused. In place of the
calls, write `dk_module_machines` (here) or `dk_module_effects` (5.4), with `dk_module_parameters` and `dk_module_pages` (5.5), in the order
of the old calls; remove them from `init`, then pack with `--write-ids`.

A machine needs DSP routines. A machine with no DSP code (a data-only clone of a stock machine) cannot be declared. The runtime finds the routines
by name (section 5.1).

The first page of a machine is its knob page.

The knob page is made from the parameters: its title and tab are the two labels of the machine. To give the page other texts, add an entry
to `dk_module_pages` with `unit`, `label` and `short_label` and no `draw` and no `input`:

```c
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "pluck", .label = "Pluck", .short_label = "PLUCK"},
};
```

Such an entry has no binds, flags or argument. A machine has one at most, and it must have a parameter.

Each `dk_parameter_def` takes the next knob of the page of its machine (`unit`):

| Field | Meaning |
| --- | --- |
| `label` | Name shown while the knob turns, 31 characters at most. |
| `short_label` | Label under the knob, 15 characters at most. |
| `min`, `max`, `def` | Knob units times 256. |

The order of the table is the word number: the first parameter of a machine is word 0 of the DSP `params`. Words come in order, without gaps.
The other fields are `glyph`, `feel` (the row template, `DK_ROW_*`), `role`, `flags` (`DK_PARAM_LATCHED`, `DK_PARAM_NO_LFO`), `above` with
`min_gap`, and `on_click` with `arg`. The stored word is the knob unit times 256, so 127 is the word `0x7f00`. The adapter clamps each word to its range before your code reads it.
The runtime does not check that `def` lies inside the range: keep it true yourself. It refuses a range that does not fit the glyph.
The kind of a parameter is a convention for the word:

| Kind | Word range | UI | Rest value | Use for |
| --- | --- | --- | --- | --- |
| percent | 0 .. 0x7f00 | 0 .. 127 | none, use `def` | amounts, times, mix, decay |
| bipolar | 0 .. 0x7f00 | -64 .. +63 | 0x4000 | detune, pan, tilt |
| enum | step x 256 | step number | step 0 | a switch or a mode with n steps |
| pitch | 0 .. 0x7f00 | semitone offset | 0x4000 | a pitch offset the adapter adds to `pitch` |

For an enum, set the range to 0 .. n-1 (the word is (n-1) x 256). A signed or named display is not available for a machine.

These fields change how a parameter behaves:

| Field | Effect |
| --- | --- |
| `min`, `max` | The range in knob units times 256, within 0 to 127 knob units. |
| `feel` | The look, the value text and the step of the knob (the row template, `DK_ROW_*`). One row template per parameter. The range must fit the template. Default: `DK_ROW_ENCODER`. |
| `DK_PARAM_LATCHED` | Snapshots the effective, clamped value at the actual `note_on`. `render` sees it until the next trigger; other words stay live. Snapshots are per adapter voice, including overlapping DN2 notes from the same source track. See [parameter views](design/param-views.md). |
| `on_click`, `arg` | A click on the knob (press and release, no turn between) calls `on_click(arg, track, value)`, where `value` is the raw value that the page shows (a lock's value while its step key is held), in the UI task. It may open a `<dk/platform/ui.h>` menu over the page. One click handler per parameter; a knob without one keeps the stock click. `arg` points at module memory, never at the stack. Details: [machine-page-click.md](design/machine-page-click.md). |

The row template constants are in `<dk/page/gen/page_consts.h>`:

| Row template | Range | Notes |
| --- | --- | --- |
| `DK_ROW_ENCODER` (default) | 0 .. 127 | plain encoder |
| `DK_ROW_FADER` | 0 .. 127 | fader |
| `DK_ROW_PAN` | 0 .. 127 | centre 64, shows L/R |
| `DK_ROW_ONOFF` | 0 .. 1 | on/off switch |
| `DK_ROW_TUNE` | 4 .. 124 | centre 64, one unit = one semitone |
| `DK_ROW_PLAY` | 0 .. 3 | REV, REV.L, FWD.L, FWD; the Digitone II has no PLAY row and shows 0 .. 3 |
| `DK_ROW_SLOT` | 0 .. 127 | a sample slot: looks like `DK_ROW_ENCODER`, turns one slot for about 4 counts with the stock lockout (needs machines 0.13.1) |

Row templates on effect parameters are not supported yet.

Scaling the word: the stock DSP converts a word to a float with the scale 1/32512 (0x7f00 = 1.0). Your routine may use any scale. Document
it in the source header, as `modules/machine/digikit/pluck/src/dsp/pluck.s` does.

Put the word numbers in a header in the module's `src/` when C and assembly both need them (`shot_params.h` of SHOT). Use only decimal
`#define`s and `//` comments on their own line: the SHARC+ assembler keeps a trailing comment in the macro text and upper-cases macro text.

### 5.3 What the device profile fills in

You declare words. The profile (`[modules.knobs]`, `[adapter.machine]` and `[modules.frame]` in `devices/<device>.toml`) places them on
knobs. `clone_of` is fixed by the profile (`[modules.knobs] clone_of = 0`, the SAMPLE machine). You cannot set it.

| Item | Digitakt II | Digitone II |
| --- | --- | --- |
| Where knobs live | Fields of the machine row. Engine slots 0 to 7. | Columns of a page. Sound-array slots 25 to 32. |
| Fixed knobs | TUNE on knob 0. Sample slot on knob 3. LEV on knob 7. | None. |
| Knobs for your words | 1, 2, 4, 5, 6, 7 (letters B C E F G H; `param_slots`). Word w goes to the w-th of them. 6 words. A word on knob 7 replaces LEV: the track's level is fixed at 100. | 1, 2, 4, 5, 6, 0, 3, 7 (B C E F G A D H). 8 words. |
| Page rows | None. The machine has its SRC page. | One per page added. |

Rules that follow:

- A machine has at most as many parameters as the device has `param_slots` (Digitakt II 6, Digitone II 8), and the words are in order.
- A parameter's position is its slot. Projects store values by slot. After a release, do not move a parameter to another word.
  Removing a parameter is allowed.
- The runtime assigns the machine's type number at load. Never write a number into code or a test.

### 5.4 Declaring an effect

An effect is declared by tables too. This is `modules/fx/digikit/freqshift/src/module.c`, shortened to one parameter:

```c
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk/page/gen/page_consts.h>

const dk_module_def dk_module = {0};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def), .id = "fshift", .label = "Freq Shifter", .short_label = "FSH",
     .routes = DK_ROUTE_SEND | DK_ROUTE_MASTER, .route_def = DK_ROUTE_SEND},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def), .id = "shift", .unit = "fshift", .label = "Freq Shift", .short_label = "SHIFT",
     .display = DK_BIPOLAR, .dsp_min = -64.0f, .dsp_max = 63.0f, .dsp_def = 0.0f},
};
const uint32_t dk_module_parameters_count = sizeof dk_module_parameters / sizeof dk_module_parameters[0];
```

with this in `module.toml`:

```toml
[[fx]]
id = "fshift"
dsp = "fs"
```

With the module id, the effect `id` makes the effect ID of saved kits. Never rename either. `declared_ids.txt` lists the ids, as for a
machine (section 5.2).

A declared effect always has a page: its `label` is the title (1 to 23 characters) and its `short_label` the tab (1 to 3). Its `routes` and
`route_def` are the routes the user may choose and the one at the start (0: master only). `mix_def` with `DK_EFFECT_MIX_SET` in `flags` is
the default of the MIX knob (without it, 127). A parameter's `label` has 1 to 23 characters, its `short_label` 1 to 6; `display` is
`DK_PERCENT` or `DK_BIPOLAR`; `dsp_min`, `dsp_max` and `dsp_def` are the floats the routine reads.

An effect may have up to 7 knobs. The parameter order is the word order: the first is word p0. Knob placement is the same on both devices. The
device profile does not change it. The runtime checks lengths, ranges, routes and the effect id at commit and refuses the module on a failure.

MIX, the route and the send amounts belong to the framework. Never declare them as parameters. The effect writes the wet signal only.

Put the word numbers in a header in the module's `src/` (the effect template has `src/NAME.h`). The C file and the SHARC+ assembly both include
it, because the build searches `src/` for both (same rules for `#define` as in section 5.2).

### 5.5 Canvas pages

A machine page may be drawn by the module instead of the stock knob display. SHOT is the example (`modules/machine/digikit/shot/src/module.c`).
In the tables it is a `dk_page_def` with `draw`, `input`, `flags`, `arg` and `binds`, one bind for each encoder:

```c
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "shot", .label = "SHOT WAVE", .short_label = "SHT",
     .flags = DK_PAGE_WIDE_CANVAS, .draw = range_draw, .input = range_input,
     .binds = {[4] = {DK_BIND_PARAM, AT_START}, [6] = {DK_BIND_LOCAL, 0}, [7] = {DK_BIND_PARAM, AT_END}}},
};
```

`DK_BIND_PARAM` takes the position of the parameter in `dk_module_parameters`. A canvas page has a `draw` and an `input`, both.

SHOT has a knob page with five parameters (with ranges, row templates, a latched one and a click) and two canvas
pages. A machine has one knob page and may add canvas pages.

| Field | Meaning |
| --- | --- |
| `draw`, `input`, `arg` | Make the page a canvas page. `draw` and `input` run in the UI task with `arg`. |
| `flags` | 0, `DK_PAGE_STOCK_OVERLAY` or `DK_PAGE_WIDE_CANVAS` (in `<dk/page/page.h>`), and `DK_PAGE_PLAYHEAD`. |
| `binds[slot]` | What the encoder `slot` (0 to 7) holds: `DK_BIND_PARAM` edits a parameter of the machine as on a knob page; `DK_BIND_LOCAL` is a control that exists only on this page, whose turns arrive in `input`. |

The draw callback is `void draw(void *arg, const dk_canvas *canvas, const dk_page_state *state)`. The input callback is `void input(void *arg, const dk_input_event *event, const dk_page_state *state)`: `event` is the one input event of `<dk/platform/input_event.h>` (`DK_INPUT_ENCODER` here, `control` the local control, `delta` the signed detents, `coarse`), `state->track` the track of the turn.
`canvas` is the one drawing surface of `<dk/platform/canvas.h>` (the same type a tool screen draws on: text, rectangles, inversion, the outline, text in two fonts, their widths and their height (`text_height_in`), `blit` and `glyph`); `state` is the page's own data (track, PARAM values, the parameter snapshot, the level). Both are valid for the call only. Every canvas call takes the canvas as its first argument: `canvas->text(canvas, x, y, "A")`, `canvas->fill_rect(canvas, x0, y0, x1, y1, 1)`. `dk_canvas_sub(canvas, x, y, w, h)` of `<dk/platform/sub_canvas.h>` returns a box value (`dk_sub_canvas box`; draw on `&box.canvas`) with its own coordinates, cut to the box and nestable, so a component can be drawn at any place without an origin of its own. A page that calls `blit` or `glyph`, passes `self` or takes `input` needs machines 0.13.0 (the loader refuses it on an older one).

- `DK_PAGE_STOCK_OVERLAY` (the first canvas page of the machine only): the stock widgets draw first, then the callback on the same 99 x 53 canvas (global x25..123).
  Clear the rectangles you want to draw in with `fill_rect(..., 0)` before text or glyphs; only filled rectangles are composited. The LEVEL
  fader and the page dots stay.
- `DK_PAGE_WIDE_CANVAS` (not on the first canvas page, not with the overlay): a canvas of 107 x 53 pixels (global x17..123). The track badge and the page
  dots stay outside it.
- `DK_PAGE_PLAYHEAD` (with either flag or alone; machines 0.13.3): the page shows where its track's voice is playing. The machines service publishes the track while the page is on screen and redraws it about 20 times a second while the voice sounds, once more after it ends. The draw reads `dk_playhead_position(state->track, &frame, &slot)` (runtime 0.18.3, `<dk/platform/playhead.h>`): 1, the sample frame and the module's slot while a voice sounds, 0 when none does, a negative status when the device or voice has no position (logged once). The slot is the module's own 4-bit value that its voice publishes (SHOT: the pool entry the voice latched at note-on, the nearest published one when the chosen entry is empty); the runtime does not read it. A page that shows one of several samples draws the line only when the slot is the one it shows (SHOT's wave page), so a sample lock on a step does not run the line over the wrong sample.
- No flag: the 99 x 53 canvas.
- LEVEL stays the physical control and needs no binding. `frame->level` gives its value for display.

The SDK draws components over the canvas (`<dk/ui/widgets/*.h>`, `<dk/ui/components/*.h>`, `<dk/ui/layout/*.h>` and the measurements in `<dk/ui/metrics/*.h>`, one header each; `<dk/ui/ui.h>` includes them all). They are plain functions with no state of their own: the caller passes the
canvas as a box and nothing is allocated. Layout makes boxes, components fill the box they are given and take no x or y: split the screen with `dk_layout_strips`, `dk_layout_list_area`, `dk_layout_list_rows`, `dk_layout_grid`, `dk_layout_rows`/`cols` and `dk_layout_inset`, and pass `&box.canvas` to a component. Widgets take a box and a place: `dk_value_glyph_draw(box, DK_PLACE_CENTER, glyph, value, min, max)`. Every component with internal measurements takes a trailing `const dk_<component>_style *` (NULL: the stock style; `dk_<component>_style_stock()` returns it by value to copy and change). The glyph widgets take a glyph of the module's set (`#include <dk_glyphs.h>`, `&dk_glyph_widget_knob`): `dk_value_glyph_draw` (any value glyph), `dk_encoder_draw` (knob, 17 x 17, 0..127), `dk_level_draw` (fader), `dk_tune_draw` (tune ring, signed eighths of a semitone, no number), `dk_slot_draw` (slot icon and number, 22 x 17), `dk_zoom_draw` (zoom icon and "xN"), `dk_choice_icon_draw` (the static icon of the selected option of a list of glyphs) and `dk_indicator_draw` (busy, progress, load, health, LED).
Drawn components: `dk_title_bar_draw`, `dk_selection_row_draw`, `dk_hint_strip_draw`, `dk_page_dots_draw`, `dk_route_draw`, `dk_value_bar_draw`, `dk_scrollbar_draw`, `dk_param_row_draw`. A box (`dk_canvas_sub`, `<dk/platform/sub_canvas.h>`) is clipped inside its parent. They clear only what their header says
and never edit a parameter. The parameter page, row and cell (`dk_param_page_draw`, `dk_param_row_draw`, `dk_param_cell_draw`, `dk_param_cell_draw_picture`, `dk_param_text`) are served by the system package as imports: a module that calls one needs the runtime that serves them (patchkit writes it into the module, an older runtime refuses the module at load), and its style structs come from `dk_param_row_style_stock()` and `dk_param_page_style_stock()`, which write the `size` that every call reads (a smaller `size` from an older module keeps working; the fields it lacks are the stock ones). `mise run stories` shows each component in a showcase and its edge cases. The waveform component (`<dk/ui/components/waveform.h>`, `dk_waveform_draw`) is the composition of three widgets and a status text: `dk_peaks_draw` (min and max columns or the zero line), `dk_range_markers_draw` (START and END lines, flags, off-screen arrows, the rail) and `dk_playhead_draw` (one inverted column at a frame; call it for each voice), over a `dk_frame_window` (`<dk/sample/frame_window.h>`, the one owner of which frames are visible and of the frame-to-column rule) that the page gives (caller-owned data, no service call; the stock Digitakt II look on every device). The zoom and the scroll of the view are `dk_sample_viewport_*` (`<dk/ui/controls/sample_viewport.h>`), whose `window` output is that same type; a page sets the turn scale of its marker knobs from `word_per_column` (`dk_machine_page_set_turn_scale`). `<dk/sample/view.h>` holds only the PLAY mark (`dk_sample_view_play_glyph`).
Draw order, clipping and explicit opaque rectangles are the contract. Firmware calls and bitmap layout are internal to the adapter. See
[native machine pages](design/native-machine-pages.md).

### 5.6 A tool

A tool has no `[[machine]]` or `[[fx]]`, no DSP and no declaration. It has `[module]`, `[targets]` and one `[[object]]` with `place =
"cf.expansion"` and a C source. Its entry point is `dk_module` with `init`, `fini`, `tick` and `menu` (section 7.3). The template is
`sdk/templates/tool`.

A module with a page of its own declares one row of the DIGIKIT menu (`<dk/platform/menu_row.h>`):

```c
static void open_page(void *arg);

const dk_menu_row_def dk_module_menu_row = {.size = sizeof(dk_menu_row_def), .open = open_page};
```

The row is there while the module is loaded. Its text is the `[module] name`, and the menu lists the rows of the modules by name under its own rows. `open(arg)` runs in the UI
task as the module; it usually opens a view (`dk_ui_view_open`). `patchkit pack` refuses a row with no `open`, a module row with a `text`, and a module with a row and no name. A
service file is the one file that gives `text` (1 to 19 printable characters), as it has no name in its header. `dk_ui_settings_row` is replaced by this row.

### 5.7 Persistence and limits

The runtime refuses a declaration that breaks a rule above: more machine parameters than the device's `param_slots`, a glyph whose range does
not fit, a machine without DSP symbols, a send route without a page, a duplicate effect id, an index outside the id list, or counts above
`[uses]`. The module is not loaded and nothing is written. The result is a status code such as `E_DECL_ID`, `E_DECL_USES` or `E_DECL_FULL`
(`[load.status]` in `sdk/decl`). A `def` outside its range is not refused.

Layout facts:

- Digitakt II: the machine row holds the knobs as `f0..f7` and the level as `f8`. A page shows 8 of the 10 engine slots ([finding 100](findings/100-module-limits.md)).
- Digitone II: a stock page holds eight knobs and the track level. Each page of a machine takes a page row.
- Limits per module: 16 parameters, 8 machines, 8 pages, 32 records in a declaration, 6320 bytes of record data.

Persistence and modulation:

- Values persist on both devices. Projects store raw words by slot, so a released parameter must keep its word.
- If the module is absent at load, the track keeps its type and saves it back unchanged. Stock firmware loads the track as SAMPLE
  (Digitakt II) or FM TONE (Digitone II) and loses the type on re-save.
- p-lock on a module parameter: not shown. LFO as a destination: the MOD page lists the parameter names on the Digitakt II, but that an LFO moves
  the DSP value is not known. The clamp stays on, because an LFO can drive a word out of range.
- MIDI CC and NRPN are ignored for added parameters. Effect knobs cannot be locked or modulated either.

Patching a stock machine will become a separate module type. It is not part of the content modules.

### 5.8 Module settings

A run-time module keeps its own values with the settings imports of `<dk/platform/settings.h>`: `dk_settings_open(ctx, &settings)` (only in `init`, gives the handle),
`dk_settings_get`, `dk_settings_put` and `dk_settings_remove`.

- The runtime stores the key as `<module name>/<key>`. A module reaches its own keys only; the prefix stops mistakes, not hostile code.
- The module name and the key together are at most 47 printable ASCII characters (no space). A key may not be empty, hold `/` or hold `..`: such a key
  returns `E_SET_KEY` and nothing is written.
- A value is 0 to 1024 bytes. All modules and the runtime share one 8 KiB record; a full record returns `E_SET_FULL`, an off settings store `E_SET_OFF`.
- Writes reach the card 2 s after the last change, and before a restart.
- `get` works in `init` and in the UI task. `put` and `remove` are for the UI task only (`init`, `tick` or a menu row callback): not from a host command handler.
- The module owns the layout and the version of its values: write a version byte first and read older values or reset them. The runtime never interprets them.
- The settings popup is the module's `menu` function with the `dk_ui_menu_add_*` rows: a row changes a value and its callback calls `dk_settings_put`; `init` reads it at the next boot.

#### Public settings in Workbench

Add `workbench.toml` beside `module.toml` to declare the settings Workbench can edit.

```toml
[workbench]
version = 1

[[setting]]
id = "boot"
label = "Boot value"
type = "text"
max_bytes = 16

[[setting]]
id = "active"
label = "Boot screen"
type = "file-name"
max_bytes = 47
apply = "next-restart"
extension = "dkbs"
reset_label = "Stock"
```

Each `id` is a unique key in the module's settings namespace. A `text` setting stores UTF-8 text up to `max_bytes` (1 to 64).
A `file-name` setting stores a file's leaf name in the module's data directory. The `extension` uses 1 to 16 lowercase ASCII letters or digits
without a leading dot. Choose a `max_bytes` that fits a stem, dot and extension, up to 47 bytes. The optional
`reset_label` names the choice that removes the setting and defaults to `None`.
Set `apply = "next-restart"` when the module reads the value at boot. The default is `"immediate"`.
The descriptor uses `[module].name` and the field labels as UTF-8 display text. Each name or label uses 1 to 255 bytes, and the complete
descriptor fits in 512 bytes.

Include `<dk/shared/imports.h>` and `<workbench_descriptor.h>` in the ColdFire C source. Call
`dk_workbench_register(ctx, dk_workbench_descriptor, sizeof dk_workbench_descriptor)` during `init` after setup. The import requires
runtime 0.11.4. The runtime publishes the descriptor once the module is loaded.
Read the stored bytes with `dk_settings_get` using the declared `id`.
Patchkit provides the generated header during `module:build` and on demand during `module:pack`. An exported module carries `workbench.toml`
and regenerates the header on build.

Typed settings (patchkit generates them; the runtime and Workbench side of version 2 descriptors follows in a later step):

| `type` | Fields | Stored value |
| --- | --- | --- |
| `integer` | `min`, `max` (greater than `min`), `step` (default 1, divides `max - min`), `decimals` (0 to 4, display only), `unit` (0 to 8 printable ASCII bytes), `default` (in range, on a step) | i32, 4 bytes big-endian |
| `boolean` | `default` | one byte, 0 or 1 |
| `choice` | `choices` (1 to 32 labels of 1 to 24 UTF-8 bytes, unique), `default` (a label) | one byte, the index |

`max_bytes` belongs to `text` and `file-name` only. A descriptor with a typed setting starts with byte 2. For each setting the generated
`<workbench_descriptor.h>` defines `WB_SETTING_<ID>_KEY` (`<ID>` is the id in upper case, `-` as `_`; the id must then be a C identifier).
An `integer` also gets `_MIN`, `_MAX`, `_STEP` and `_DEFAULT` and `wb_setting_<id>_get(dk_settings *)`, which returns the default when the value is
missing or invalid, and `wb_setting_<id>_put(dk_settings *, v)`, which returns `DK_E_SET_VALUE` for an invalid `v`. A `boolean` has the same
functions with `int`. A `choice` defines `WB_SETTING_<ID>_<LABEL>` constants (label in upper case, other characters as `_`), `_COUNT`, `_DEFAULT` and `uint8_t` accessors.
Choice labels must turn into distinct, non-empty C names (only letters and digits count; runs of other characters become one `_`); patchkit refuses a label with no letter or digit and two labels or settings that share a C name. Ids must be C identifiers (letters, digits, `-` and `_`, not starting with a digit). The generated header includes `dk/shared/imports.h` and `dk/core/status.h`, so do not include them again for it; it writes no label text into comments.
`patchkit-tools workbench-ts MODDIR --write` writes `MODDIR/workbench/gen/settings.ts` (the schema and the `Settings` type for the module's page)
and `MODDIR/workbench/gen/workbench_descriptor.h`, the same header the build generates, so that a host test of the module's C can include it
(`-I MODDIR/workbench/gen`) over a fake `dk_settings_get` and `dk_settings_put` instead of a hand-written copy; `--check` exits 1 and prints the path
when a file is missing or differs, or when the folder holds a file patchkit generated (its first line says "Generated by patchkit") and no longer generates, such as the files of a renamed generator; `--write` removes those files and no other (the module's `workbench-ts-check` target).

A module with generators (`generators/<name>/`, today digikit/mantra only: docs/plans/sequencer-change.md 12.9) also gets its `generators.ts` and
the C that patchkit writes for them (`<name>_params.h`, `<name>_generator.c`, `generators_table.c`) there. The generator convention (the `generate`
function, `dk_generator_inputs` and the table types of `generators/generator.h`) is mantra's; the discovery and generation are patchkit's and take no
other module's code, but another module that wants generators writes its own `generator.h` for them.
The limits of a `generator.toml` have one owner, `packages/patchkit-build/src/build/workbench/generators/limits.rs`: 24 bytes of name and of label (and of a choice), 96 of description, 4 parameters and 16 choices a parameter. patchkit refuses a declaration beyond them, naming the file and the entry, and writes them to `generator_limits.h` for the module's C; a module that sends its declarations through queries checks the sizes of its messages against those macros when it is built.

### 5.8a Queries

A module can answer queries from its Workbench page (live state, lists, details), and a query may change state (see "A query that changes state" below). Write the schema as one file
`workbench/<name>.proto` (proto3) with one `service` of methods, `rpc Name(Request) returns (Reply)`. One `.proto` and one `service` per module;
import `dk/options.proto` for the bounds. A schema may use `uint32`, `int32`, `bool`, enums, `string` and `bytes` with `[(dk.max_len) = N]`,
nested messages, and `repeated` with `[(dk.max_count) = N]` (scalars packed). Patchkit refuses maps, `oneof`, `optional`, floats, 64-bit
and other integer types, groups, a repeated `bytes`, an unbounded string, bytes or repeated field, a message that contains itself and a
streaming method.

Patchkit generates the C at build time (the same temporary include directory as `<workbench_descriptor.h>`). Include
`<workbench_queries.h>`, which holds the structs (`<package>_<Message>`), the enum constants (`<PACKAGE>_<Enum>_<VALUE>`, the enum's nested name joined by `_`), `<package>_<Message>_MAX_SIZE` (lowercase package, e.g. `pm_Project_MAX_SIZE`),
`DK_WORKBENCH_QUERY_COUNT` and `dk_workbench_queries[]` (`<dk/runtime/query.h>`), and write one handler per method. The name is the package, `_`, and the
method name in snake case (`List` in package `pm`: `pm_list`):

```c
int32_t pm_list(dk_module_ctx *ctx, const pm_ListRequest *request, pm_ListReply *reply);
```

The handler runs in the UI task. It fills `reply` (zeroed before the call) and returns 0, or a negative `DK_E_*` code that the page sees as
a refusal (the handler's result, separate from the runtime's own status). Call `dk_workbench_register_queries(ctx, dk_workbench_queries, DK_WORKBENCH_QUERY_COUNT)` in `init`, after `dk_workbench_register`; the function comes with runtime 0.13.5.
The generated call function decodes the request (`DK_E_FORMAT` when it is malformed, when a bound is broken, or when a singular message field
occurs twice; unknown fields are skipped), calls the handler and encodes the reply into the runtime's buffer (`DK_E_TOO_BIG` when it does
not fit). The device does not check strings for UTF-8: the page checks what it shows. The packer links the wire helpers
(`sdk/src/wire/wire.c`) when the module calls them.

Budgets, checked when patchkit generates the code: a request is at most 149 bytes encoded, a reply at most 870 bytes (`query_request_max` and `query_reply_max` in `sdk/decl`, the numbers the runtime enforces), and the request and
reply structs together at most 1024 bytes (they are on the stack). Patchkit names the method and the sizes when a schema is over; lower a
`max_len` or `max_count`.

A query that changes state (a method that writes a setting) is written to be safe to repeat, and says so in the schema with protobuf's own option, which patchkit accepts and keeps in the generated TypeScript:

```proto
rpc SetTrack(SetTrackRequest) returns (SetTrackReply) {
  option idempotency_level = IDEMPOTENT;
}
```

The rules for such a method: the request carries the whole new value (not a step from the old one), so doing it twice gives what doing it once gives; a repeat of a request that already took effect answers as success whatever else
has happened; and when the page and the device (or a second page) can both write, the request names the revision of the state the page last saw, a write against another revision answers "changed" with the current state and
writes nothing, and a request that asks for what the state already is answers as success whatever its revision. The revision can be a hash of the stored values, which needs no state of its own and also follows a change
made by the device or a project switch. Nothing in the runtime or the client sends a request again by itself: the runtime keeps one call in flight for the whole device and runs calls in the order they arrive, a request
repeated with the same ticket while it is queued or unread is accepted without running twice, and a request with a new ticket answers busy until the earlier call is read or dropped. So only a page that sends a request
again after a lost or late reply can make a handler run twice, and an old request can run after a newer one only if the page sends it again after the newer one; the revision turns that away. A handler runs in the UI task,
where `dk_settings_put` is allowed (the project overlay answers `dk_settings_get` for the current project, so a read in a handler sees what the device sees).
[Mantra](../modules/tool/digikit/mantra/workbench/mantra.proto) is the example.

The device runs one query at a time for all modules: a call answers busy while another call is queued, running or its reply
unread (an unread reply is dropped after 2 s), and the client asks again. After a `timeout` a retry may get `busy` for up to about 2 s.

Methods are only appended: the method number a call carries is the method's position in the `service`. `patchkit-tools workbench-ts MODDIR --write`
writes `workbench/gen/<name>_pb.js`, `<name>_pb.d.ts` (protobuf-es; needs `node`; no `protoc`), `<name>.methods` (the names in order) and `workbench_queries.h`
(the C structs of the messages, so that a host test of the handlers can include it as the build does) and refuses a method that was removed or moved; `--check` exits 1 when one of these files is missing or stale. To retire a method, keep it in
the `service` and answer it with an error.

### 5.8b The module page

A page (`workbench/index.tsx`, `definePage`) shows what the device has for as long as it is open.

`definePage({ id, api: 1, icon, Page })`: `icon` is optional and is the module's drawing in the Workbench sidebar. It is the path data (the `d` attribute) of one drawing on a
16x16 grid, stroked at width 1.4 with round ends and joins and no fill, like the icons in `apps/desktop/ui/src/icons.tsx`. Keep it between about 1.5 and 14.5 so that it has the
size of the icons beside it, and check that it reads at 16 pixels. Without `icon`, or with a value that is not a string of 1 to 1024 characters, the sidebar draws the cube that
stands for a module. For example, a frame with a line:

```tsx
export default definePage({ id: 'you/name', api: 1, icon: 'M2.5 3H13.5V13H2.5ZM2.5 6H13.5', Page: Panel });
```

Read with `useQuery` of `@digi/module-ui`:

```tsx
const tracks = useQuery(() => mantra.getTracks({})); // tracks(): the last answer, undefined before the first
```

The call is made at once, then repeated while the page is open and the window is shown, one read at a time, and `tracks()` changes only when the answer does. Nothing in the module or
its page says that something changed, so write no timer, no refresh button and no visibility listener.

- A read must be safe to repeat and cheap: it changes nothing on the device. A method that writes declares `idempotency_level = IDEMPOTENT` (5.8a); after it, every read of the page is
  asked again at once. Never put such a method in `useQuery`.
- A reply with `loading` set (the device reads its card for it) is asked again soon until it is finished, and after that only every 5 seconds and when the window gets the focus.
- When a signal or a prop the call reads changes, the value is forgotten and read again.
- `useLive(read, ms)` asks at its own rate, for a value that moves while it is watched (a playhead).
- `useQuery(read, { paused: () => editing() })` does not replace a value the user is editing; the new one comes when the edit ends.
- A change of a setting is checked against the revision of the value the user saw: keep `read.revision` with the value you show and pass it, `settings.put(id, value, revision)`.
  Without it the last answer received counts, which may be one the page never showed.
- A long read of your own (many requests, such as a whole file) goes in `client.live.during(() => …)`: no repeated read is asked meanwhile, and long reads run one at a time.
  The device may keep only one thing it loaded from its card.
- `tracks.lost()` is true while the device does not answer (the value stays), `tracks.refresh()` asks at once.
- Outside a component (a store class), use the same thing as `client.live.add(read, { value })`; stop what it returns when the page closes.

The host stops the reads during an upload or a flash. The contract test `apps/desktop/ui/tests/modules/live-pages.test.ts` finds every page by its folder and runs it against its
`workbench/preview.ts`: the page keeps asking, shows a changed answer of every read it asks again, and stops when closed. The generic settings form reads the same way.

### 5.9 Module files and `dk_intro_take`

A module's own files live under `data/<module id>/` in the store, not next to the `.dkm`: the `modules/` list holds at most 32 entries. `dk_data_path` (`<dk/platform/data.h>`)
builds the path and refuses a name that is empty or holds `/` or `..`. Read a file with `dk_files_read` in `init`, or list the folder with the `dk_files_*` calls (root
`DK_FILES_STORE`). Only the host writes these files for now. `dk_files_read` runs one at a time and in `init` only. It returns the file size or a negative code: `E_NOT_FOUND` (missing file, or a folder), `E_SEL_PATH` (empty path, or a NUL inside it) and `E_TOO_BIG` (a path over 159 bytes, or a file larger than `cap`); the path checks are those of `Storage::read_all`, which it calls.

`dk_intro_take` (`<dk/platform/intro.h>`) replaces the boot animation. It runs after the REC, safe-mode and boot-counter checks and does no storage I/O: read the frames
in `init`, then call it.

- `frame(tick, ctx)` returns the 1024-byte native bitmap of tick 0 .. `ticks`-1 (30 a second), or NULL to end the animation. It runs on the intro task (priority 7, more urgent than the main-OS task, priority 6): it must return quickly, because it blocks every lower-priority task, and a callback that never returns starves the main OS until power-off. It must not block and
  must not call any import. The last frame stays on the screen.
- `done(ctx)` (may be NULL) runs once in the UI task at the first UI pass. Free the buffer there, never in `frame`.
- `ticks` is 1 to 300. Errors: `E_NOT_FOUND` (outside `init`), `E_CONTRACT` (no frame, bad ticks), `E_BUSY` (taken already), `E_BOOT_ONLY` (the intro is over). After an error the stock intro runs.
- A fault in `frame` reaches the firmware's handler. The boot counter stays raised, so repeated failed boots end in safe mode.
- In a safe boot no module loads, so `dk_intro_take` is never called. The runtime itself replaces the stock intro with a fixed safe-mode screen for 4 s: `SAFE MODE`, the reason (`REC HELD`, `2 FAILED BOOTS`, `SAFE ONCE`, `DSP FAULT`, `CRASH` or `SELECTION UNREADABLE`) and `NO MODULES LOADED`.

See `modules/tool/tools/bootscreen`.


### 5.9a Drawing a digikit glyph

A module reads the digikit glyphs as data, and draws one with the canvas call `glyph(&dk_glyph_<family>_<name>, frame, x, y)` (a tool screen from runtime 0.18.1, a canvas page from machines 0.13.0; `dk_glyph_frame_at` of `<dk/design/glyph.h>` picks the frame of a value; design phase 3, `docs/design/design-system.md`). `#include <dk_glyphs.h>` in a C source and name a glyph as `dk_glyph_<family>_<name>` (`widget/knob-bipolar` is `dk_glyph_widget_knob_bipolar`). The record is `dk_glyph` (`<dk/design/glyph.h>`): size, kind, frames as one `uint32_t` per column (bit 31 is row 0), the value map of a value glyph and the state names of a states glyph. Patchkit generates the header and its source in every build that needs them, from the default glyph set (`sdk/design/`) with the module's own `glyphs/` folder laid over it (`mise run glyphs:check --module DIR`); this needs `node`. Only the glyphs a source names are linked in. Include the header from the module's first C object, which takes the generated sources (as it takes the generated queries).

### 5.10 An LFO shape module

```sh
mise run module:new -- lfo-shape alice/wobble     # modules/tool/alice/wobble
mise run module:check -- alice/wobble
```

An LFO shape pack is a tool (`type = "tool"`, `category = "tools"`); `lfo-shape` is the name of its template only. It adds LFO waveforms to the WAVE parameter of the three LFOs of every track. It declares one `[[record]]` with `kind = "lfo_shape"` for each shape; `src/module.c` holds a table `SHAPES` (a 4-character name and 32 literal `int16` samples, Q15, one period) and a table `KEYS` (the `DK_KEY_<ID>` of each record, same order), and `init` adds one record per shape with `dk_record_add`. The README of the module lists each shape's name, its 3-character form and the formula of its samples.

Limits:

- A module has 1 to 8 shapes (the service's table of keys per module). All modules together have 8 shapes loaded; a ninth is refused at load (`E_TABLE_FULL`).
- A name has 4 characters, space to tilde, and is used once in the module. No two names of a module share their first 3 characters (the Digitone II shows 3).
- A shape is not flat (all samples equal) and not all zero.

`module:check` runs `init` in the emulator, reads the records the module committed and checks them with `validate_records` of the `lfo` service, the rule the service runs at load (`patchkit-tools records --problems`). It prints each problem and fails. The same rule runs on a block of records with `patchkit-tools records --problems FILE|-`, which prints the problems as a JSON array (`[]` when good) and exits 0 either way. The check needs the emulator, like the check of a machine or an effect.

## 6. Generated files

`patchkit gen` writes two files in `build/gen/` of a module. Do not edit them.

- `module_ids.h`: `DK_MACHINE_ID_<ID>` and `DK_FX_ID_<ID>`, the index of each id in the `[[machine]]` and `[[fx]]` lists of `module.toml`, and `DK_KEY_<ID>`, the
  key of each `[[record]]` id. A typo in the name is a compile error. `gen --check` fails when the file is stale.
- `gallery.json`: the machines with their knobs and parameters, for each device, for the web gallery. `module:check` writes it from what `init`
  declared in the emulator. It holds no firmware bytes.

The packer computes the keys of the machines and effects from the packed name and the ids. They are not in your source.

The SDK headers are generated from `sdk/decl`. Modules include the public headers in `sdk/include/dk/`.
The generated files are in `sdk/include/dk/shared/`, `sdk/include/dk/<surface>/gen/`, `sdk/dsp/contract/` and `sdk/include/dk/core/status.h`.

| File | What it holds | Who includes it |
| --- | --- | --- |
| `<dk/core/module.h>` | `dk_module_def`, the constant `dk_module`, `dk_module_ctx` and the prototypes of every import (generated `<dk/shared/imports.h>`). | Every module in C. |
| `<dk/core/bytes.h>` | `dk_bytes_put32`, `dk_bytes_get32`: big-endian 32-bit fields of protocols and files. Header only. | Modules that read or write wire fields. |
| `<dk/core/text.h>` | Bounded text without a C library: `dk_text_len`, `dk_text_copy`, `dk_text_equal`, `dk_text_append`, `dk_text_cat`, `dk_text_utoa`, `dk_text_itoa`, `dk_text_trunc`, `dk_text_size`, `dk_text_secs`. Every writer takes the buffer size and ends with a NUL. The system package serves them as imports (runtime 0.20.6; the code is `runtime/apps/ui-components/src/text.c`), so a module carries no copy. | Modules that build row text or names. |
| `<dk/core/path.h>` | `dk_path_join` (refuses over 255 bytes), `dk_path_parent`, `dk_path_leaf` and `dk_path_split` (runtime 0.20.7). The system package serves them as imports (runtime 0.20.6; `runtime/apps/ui-components/src/path.c`). | Modules that handle file paths. |
| `<dk/chooser/logic.h>` | The rules and texts of the sample chooser: `dk_chooser_row_insert`, `dk_chooser_row_find`, `dk_chooser_dir_gone`; the slot texts `dk_sample_slot_err_info`, `dk_sample_slot_selectable`, `dk_sample_slot_replaceable`, `dk_sample_slot_fail_text`, `dk_sample_slot_cell`; the INFO lines `dk_sample_slot_info_count` and `_line`, `dk_sample_file_info_count` and `_line`. The system package serves them as imports (runtime 0.20.7; `runtime/apps/ui-components/src/row_sort.c` and `sample_text.c`). The structs `dk_sample_slot_info` and `dk_sample_slot_state` start with their `size`: make them with `_init`. | Modules with a sample picker. |
| `<dk/machines/gen/machine.h>` | `dk_voice_in`, `dk_machine_desc` and the constants. | The machine's DSP data and C helpers. |
| `<dk/fx/gen/fx.h>` | `dk_fx_in`, `dk_fx_desc` and the constants. | The effect's DSP data and C helpers. |
| `<dk/platform/input_event.h>` | `dk_input_event`: a key or an encoder turn, the one input event of a tool view (the `input` of its `dk_ui_view_desc`) and of a canvas page. | Modules with a screen that takes keys or encoders. |
| `<dk/page/page.h>` | `dk_page_state` and the page flags of a canvas page (the canvas is `<dk/platform/canvas.h>`). | Modules with a canvas page. |
| `<dk/page/gen/page_consts.h>` | The row templates (`DK_ROW_*`), the display of an effect parameter (`DK_PERCENT`, `DK_BIPOLAR`) and the routes (`DK_ROUTE_*`). | Modules with a glyph or an effect. |
| `sdk/dsp/contract/dk_machine.inc` | The machine constants and field offsets for assembly. | The machine's `.s`. |
| `sdk/dsp/contract/dk_fx.inc` | The effect constants and field offsets for assembly. | The effect's `.s`. |
| `<dk/core/status.h>` | The status codes `DK_E_*` (`[load.status]` in `sdk/decl`): the results of loading and of module calls. | Modules that check a status. |
| `sdk/include/dk/sample/gen/sample.h` | The word layout of one sample pool entry, `DK_SAMPLE_POOL_*` (`[sample]`). | `<dk/sample/pool.h>`. |
| `sdk/dsp/contract/dk_sample_pool.inc` | The same offsets for assembly. | `sdk/dsp/sample/pool.inc`. |

Do not include `dk_fx.inc` and `dk_machine.inc` in one assembly file. `DK_BLOCK` and `DK_LEVEL_BOUND_BITS` are in both.

To write the generated files again:

```sh
mise run gen:modules                                     # all modules and the SDK
mise run gen:modules -- --check                          # list stale files, write nothing
uv run python -m tools.patchkit.patchkit gen --modules AUTHOR/NAME    # one module
```

Run `gen:modules` after you change `module.toml`, `src/module.c`, `devices/*.toml` or `sdk/decl`. Generation reads existing cached content
objects and never builds them. For a new module with no cached objects, generation skips its gallery until the first build; run it again
afterward.

## 7. Contracts

The headers are the reference. This section lists what you need to know before you read them. The machine and effect contracts are the DSP side
of a module: the routines that the runtime calls.

### 7.1 Machine voice (`<dk/machines/gen/machine.h>`)

| Entry | When it runs | Result |
| --- | --- | --- |
| `note_on(state, in, params)` | Once per note, before the first `render`. It makes no sound. | `0`, or a negative number (a fault). |
| `render(state, in, params)` | Once per block of `DK_BLOCK` (32) samples while the voice runs. | `DK_OK`, or `DK_DONE` when the voice has ended. |
| `desc` | A `dk_machine_desc` in read-only data: magic, contract word, parameter count, voices, state bytes, bytes cleared at note-on, call depth and stack bytes. The DSP cost is not in it: `module:check` measures it. | Read by the adapter. |

`render` writes `DK_BLOCK` floats to `in->out`. `in` also holds `pitch` (semitones shifted left by 8, the tune included), `velocity`, `block` and the source `track`.
`params` holds `DK_MAX_PARAMS` words. The words after your parameters are 0.

The adapter enters your routine with `I13` = return address and `JUMP (M13, I12)`. The arguments are `R4` = state, `R8` = `dk_voice_in`,
`R12` = `params`. The result is in `R0`. In `dk_voice_in` the words are: 0 `pitch`, 1 `velocity` (0 to 127, shifted left by 8), 2 `block`
(blocks since the note-on), 3 `out` (pointer to 32 floats), 4 `track` (0 to 15, latched at note-on).
`track` identifies the source track. On the Digitone II it is independent of the physical voice slot and stays latched until retrigger. The
first trigger-edge block remains silent; the owner is latched on the following note-on block. An invalid owner ends only that slot without
calling the module.
Word 6 of `dk_voice_in` is `gate`: 1 from the note-on until the note is released, then 0 (the Digitone II has no release yet and gives 1). A
machine that reads `gate` sets `DK_MACHINE_GATE` in the contract word of its `dk_machine_desc`. `render` also runs on the note-on block, after
`note_on`.

Stereo machines. A machine with two output channels sets `DK_MACHINE_STEREO` in the contract word of its `dk_machine_desc`, writes `DK_BLOCK`
floats of the right channel to `in->out_r` (word 5 of `dk_voice_in`) and returns `DK_STEREO` or-ed into the status (`DK_OK | DK_STEREO`,
`DK_DONE | DK_STEREO`) on every block. A mono machine never touches `out_r` and the adapter copies L to R. On the Digitakt II the adapter writes
R into the odd voice of the stock voice pair (the stock engine pans the two buffers independently); the guard checks both blocks. On the
Digitone II `out_r` is a per-slot R buffer. The adapter checks R, scales it as the engine scales L, and runs each stock stage between the
machine and the pan a second time on R ([DN2 stereo](design/dn2-stereo.md)). At most 8 slots play stereo in a block. The other slots play R = L.
A stereo slot costs about 2,900 to 5,500 more DSP instructions per block than a mono slot (design section 3). `digikit/shot` is the example.
Do not place `note_on` at offset 0 of the image: an offset of 0 reads as "no note_on".

The `dk_machine_desc` has 8 words: magic, contract, parameter count, voices (1 to 16), state bytes per voice (a multiple of 4), bytes cleared at
note-on, max call depth, stack bytes. It carries no cycle count: `module:check` measures the worst steady block of one voice and writes it as
`"machines.voice_cost"` into `[uses.<device>]`. The broker accepts a selection when `max(per-voice costs) x voices + sum(effect costs)` stays within the device's headroom.

The adapter in `core/dsp-voice` zeroes `state_clear_bytes` at note-on (the first note-on of a track after the module loads zeroes its whole state: voice states start zeroed; unload and load again zeroes again) and clamps the parameter words to your ranges. After each call it checks the
output. A block with a sample that is not finite or is louder than 8.0 is zeroed. The voice ends. After 8 faults in a second the machine is
switched off.

Registers:

- Which registers you may change, keep or never write: `sdk/dsp/REGISTERS.md`.
- The adapter pins M5 = 0, M6 = 1, M7 = -1, M13 = 0, M14 = 1 and M15 = -1, L0-L5 = 0, SIMD off and RND32 set. Return with `JUMP (M13, I13)`.
- `_dv_exp2` (F0 = 2^F0) is a helper of `core/dsp-voice`. Declare it with `.EXTERN _dv_exp2;`. It clobbers R0 to R3.
- A 16-bit form `Rn = Rn op Rx` can be read differently by the emulator and the silicon. The build refuses it. Use three distinct registers.
  Other assembler traps: `.agents/skills/digikit-module/references/selas-pitfalls.md`.

Memory: your code may write `in->out`, its own voice's state, its data stack (`stack_bytes`) and the data and bss of its own object. Data and bss
are shared by all voices. State that differs per voice goes in `state`. The conformance suite records every store and fails on any other.

`.PKBSS` memory holds no known words when your module loads: the runtime does not clear it (see "Memory of an effect" in 7.2; the rule is
the same). The conformance suite plays one case of each machine a second time over other words in that memory (the long note; for a
machine that plays pool samples, the first sample case), and the two outputs must be equal. The other cases run once, over NaN words. So
a flag or an index there can pass the other cases.

The template `src/dsp/NAME.s` shows all of this in about 90 lines. Read it first. Pitch checks: `tests/fixtures/modules/sine/tests/rig/sine.toml` (packages/sharc-rig-kit/README.md "Sound checks").


### 7.2 Effect (`<dk/fx/gen/fx.h>`)

| Entry | When it runs | Result |
| --- | --- | --- |
| `process(state, in, params)` | Once per block while the effect is on. | `DK_FX_OK` (0), or a negative number. A negative number is a fault: the block plays dry. |
| `desc` | A `dk_fx_desc` in read-only data: magic, contract word, `n_params`, `state_bytes`, call depth, stack bytes (6 words). | Read by the loader. |

- `in->in` is the input block: `DK_FX_BLOCK` (64) floats, planar. 32 left, then 32 right. It is read only.
- `in->out` is the output block of 64 floats. Write all of them.
- `params` holds `DK_FX_MAX_PARAMS` (8) words. Knob i is word p_i and arrives as a float. A page has at most 7 knobs, so p7 is free for a constant.
  `n_params` in the `desc` must cover your knobs.
- The runtime reserves `state_bytes` and passes the address in R4. It zeroes the state each time the effect starts.
- The registers and the entry convention are the same as for a machine.
- A fault, a sample that is not finite or a sample louder than 8.0 makes the block play dry. 8 faults in 1500 blocks switch the effect off.
- MIX, the route and the send amounts belong to the framework. Do not assume you are last in the chain. Write the wet signal only.
- Limits: `fx_slots` effects at a time (3 on both devices). `send_slots` of them on a send bus (2 on the Digitakt II, 1 on the Digitone II). More
  effects stay inserts.

- Arguments: `R4` = state, `R8` = `dk_fx_in` (words: 0 `in`, 1 `out`, 2 `block`), `R12` = `params`. The result is in `R0`.
- Switching on or off is a linear crossfade over one block that the adapter makes. While the effect is off it is not called.
- Data stack: `stack_bytes` below `I7`. Include `dk_fx.inc`, not together with `dk_machine.inc`.
- The runtime reserves the state behind your image. There is no state symbol. A page needs no ColdFire code beyond `init`.
- Values arrive in `params` as the float `min + (max - min) * raw / 0x7f00`, about 3 ms after a turn. At load every word is its knob's `def`.
  Choose the range so that a turn is audible.
- The adapter makes `master = dry + mix * (wet - dry)` per sample, with mix = raw / 127. MIX 127 is exactly the wet signal and 0 is exactly the
  dry one. It costs about 7 DSP instructions a block at mix 1.0 and about 400 at another mix.
- Kits keep the knob values and MIX of each loaded effect, with an effect ID made from the module id and the effect `id`. Load Kit gives an
  effect its stored values only when the stored ID for its row is its own. Otherwise the effect gets its declared defaults. Effects count by row,
  so the same effects loaded in another order get defaults. A kit saved with effects also loads on stock firmware.
- Not supported: p-locks, LFO and other modulation on a knob, MIDI CC, a second page for one effect, and a knob that does not reach the DSP as a
  float. An image without the effect pages (`core/dynfx` and the page hooks of the fx service) refuses a module with a page (`E_NO_REGISTRY`). The Digitone II image needs `core/dynfx` in its module list (it is in its `device` patch set).
- Text is printable ASCII. Write titles in mixed case. The firmware font draws a capital Q like an O.
- Routes: a send effect gets the sum of the tracks' send amounts as its input block. Its wet output times MIX is added to the FX return. The
  user chooses the route in DIGIKIT > FX ROUTING (saved in the open project, else on the device; a pick, or a load of a project with another route, reloads the module, so the effect keeps no state across it). A stored route that the effect no longer allows is
  ignored. Pass `DK_ROUTE_MASTER` only for a gain or limiter or any effect with a dry path of its own, `DK_ROUTE_SEND` only for a pure return such as a reverb, and
  both for the rest. The send amounts live in the settings store and the DSP row, never in your state or in a kit file. FUNC + FX lists DEL, REV,
  CHO, the send effects, then the master effects. A changed route takes effect at once through a reload of the module; while the transport plays, at stop. The runtime refuses an unknown route, empty
  `allowed` routes, a default route that `allowed` does not list, and any send route without a page (`routes` of the effect).
- A centred knob: `DK_BIPOLAR`, `min = -64`, `max = 63`, `def = 0`. A mapping with `2^x - 1` and no constant term gives exactly 0.
  A send effect with MIX default 127 changes nothing until a track has a send amount. On the master the same default means fully wet, so say in the
  README what it means there.
- Clamp the output to +-7.9. An input at the level bound times a filter's overshoot would otherwise refuse the block. Use an integer phase
  accumulator for anything that must not drift.
- Fixtures: `dyn-fx-gain` (insert), `dyn-fx-gain-send`, `-both`, `-sendonly`, `-bipolar` ([fixture table](TESTING.md#fixture-table)). A real effect with a
  float32 reference model: `modules/fx/digikit/freqshift`.
- The instruction budget of the conformance suite is `patchkit budget` (about 31,000 for the effect today, 900 for the adapter). Read it
  from the report in `dist/conformance-rig`. The worst call it measures is written as `"fx.cost"`.

#### Memory of an effect

An effect starts when it is loaded, when it is switched on again, and in the block after a fault. A change of route loads it again.
A new kit does not start it: it goes on.

| Memory | At a start it holds |
| --- | --- |
| The state (`state_bytes`) | Zeros, at every start. |
| Data (`.VAR`, `.PKDATA`) | The values of your file after a load. After off and on: the last values that your effect wrote. |
| Reserved memory (`.PKBSS`) | No known words. The runtime does not clear it: after a load it can hold the words of another module, and after off and on yours. |

Your effect can start again with old audio, an old index or an old "ready" flag still there. So:

- Keep what must start at zero in the state.
- `in->block` is not a sign of a start. It counts the blocks of the effect chain and only goes up: a load, or off and on, does not set it
  to 0. The sign of a start is the zeroed state: keep a "ready" word there, and build or clear what you need while it is 0.
- Do not play `.PKBSS` or data that this start did not write. A delay counts in its state how much of its line it wrote, and reads
  nothing older. So a tail does not come back after off and on.

#### The rules that the conformance suite checks

These rules give the level **Safe** of the [DSP baseline](INSTRUMENTATION.md#dsp-baseline-of-a-module). Each block of each case:

- `process` returns, and the registers that the stock code expects come back.
- The guard does not act: the result is not negative, and each output sample is finite and at most 8.0 in magnitude.
- The effect writes only its output block, its declared state, its stack and its own data and `.PKBSS`. A write one word after
  `state_bytes` fails.
- The call costs at most the instruction budget.
- The output is the same from every start: after a load, after off and on, and over the words of an earlier module in `.PKBSS`.


### 7.3 Entry point and services (`<dk/core/module.h>`)

#### The entry point

Every module defines one constant, `dk_module` (`<dk/core/module.h>`). `patchkit pack` finds it by its symbol and writes its four function
pointers into the `.dkm` header. All four are optional. A machine or effect module uses only `init`, to declare its content (sections 5.2 to 5.5).
See [MODULES.md](MODULES.md) for why the entry is one constant.

```c
#include <dk/core/module.h>
#include <dk/core/log.h>
#include <dk/platform/settings.h>

static dk_settings *settings;

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_settings_open(ctx, &settings);
    if (r != DK_OK)
        return r;
    dk_log(DK_LOG_INFO, "ready", 0);
    return DK_OK;
}

static void tick(dk_module_ctx *ctx) { (void)ctx; }

const dk_module_def dk_module = {.init = init, .tick = tick};
```

| Field | When it runs |
| --- | --- |
| `int32_t init(dk_module_ctx *ctx)` | Once after load. Opens the services, registers host commands. `DK_OK` (0), or the load fails and the declaration is discarded. |
| `void fini(dk_module_ctx *ctx)` | When a load fails after `init`, and at restart. Modules are not unloaded at run time. |
| `void tick(dk_module_ctx *ctx)` | Once per UI pass (about 120 Hz), for every loaded module that has one. Keep it short; no waiting. |
| `void menu(dk_module_ctx *ctx, dk_ui_menu *menu)` | Optional: the module's settings. The DIGIKIT menu shows SETTINGS... in the side panel of the loaded module and calls it when the user opens it; it adds the rows (`dk_ui_menu_add_text`, `dk_ui_menu_add_action`, ...). The menu is built once and kept, and no module is unloaded at run time, so the `arg` and callbacks of a menu must point at the module's own memory, never at the stack. |

The type is `dk_module_def`; the constant keeps the name `dk_module`, which the packer looks up. `ctx` is only the module context; the user-data pointer of a callback is `arg`. The device is reached through named imports grouped by service
(`<dk/shared/imports.h>`, generated from `sdk/decl`; the comment of each prototype gives its context and the runtime version that added it):

- Without a handle: `dk_alloc`, `dk_free`, `dk_log`, `dk_log_event`, `dk_time_blocks`, `dk_host_register`, `dk_module_ctx_device`,
  `dk_module_ctx_runtime_version`, `dk_hash32_*`, `dk_io_*`, `dk_job_*`, `dk_intro_take`, `dk_param_*`, `dk_debug_*`.
- With a handle opened in `init`: `dk_settings_open`, `dk_files_open` (one handle for listing, `dk_files_read` and for `dk_files_create`, `_write`, `_close`, `_abort` and `_delete`), `dk_sample_pool_open`, `dk_ui_open`, `dk_input_open`,
  `dk_usb_bulk_open`, `dk_dsp_link_open`. The service functions take the handle first (`dk_settings_get(s, key, out, cap)`).
- A service that another module provides (`core/ui`, `core/input`, `core/usb-bulk`, `core/dsp-link`) may be absent. Its `_open` returns
  `DK_E_MISSING` and leaves the handle NULL; the module loads and decides whether it can run without. The other calls of an absent service
  return `DK_E_MISSING` or do nothing. A module that cannot run without the service returns the code from `init`: the load fails with `E_IMPORT` and
  DIGIKIT shows the provider as the module's need (as for an import that no module in the image provides). A module that tolerates its absence returns `DK_OK` and records nothing.
- `patchkit pack` writes the newest `since` of the imports a module links as the runtime version it needs and prints the services it needs
  (`services <file>: usb_bulk (dk_usb_bulk_open); runtime (...)`). It refuses an object that has no `dk_module`.
- A `.dkm` that needs another runtime major or minor than the loader's, or a higher patch, is refused with `E_CONTRACT`: build it again against the SDK.

The tool template and `tests/fixtures/modules/entry-demo` show the entry point. The crash record names what the module code was doing (`init`, `tick`, `fini` or a callback) when the CPU faulted: `mise run dk:log -- --emu crash` prints it.

A stereo or mono sample pool ([design](design/sample-api-1.5.md)) uses `<dk/sample/pool.h>`. The module names its table in the DSP data (`_<id>_sample_rec`, `_<id>_sample_ctl`): 16 `dk_sample_pool_entry` records (512 bytes), one for each
pool entry, and 16 control sets (256 bytes) in the DSP data (`.PKDATA`, zero, no relocations in them). `pack` writes them as the kind 2 record of
the DSP section. `dk_sample_pool_open(ctx, &pool)` gives the handle in `init`;
`dk_sample_pool_add(pool, path)` queues a PCM16 native file (mono or stereo, 48 kHz) from a host command handler or a UI callback and returns its pool index
0 to 15: the first free entry, or the entry that already holds the path (`DK_SAMPLE_E_POOL` when all 16 are in use). The path is the
root-relative path of a `DK_FILES_SAMPLES` listing row (`KICKS/K1`); the runtime adds the device root (DT2 `/`, DN2 `samples/`), and a DT2 path
that already starts with `/` stays as it is. `dk_sample_pool_set(pool, index, path)` loads a file into that entry and replaces what was there (the old file is released; a file another entry holds is shared). `dk_sample_pool_clear(pool, index)` leaves a hole: indexes are stable, nothing moves. A machine picks
the entry of a note in its DSP, usually from a parameter (SHOT: SMP, word 0, `word >> 8`); an entry that is not READY is silent.
`dk_sample_pool_path(pool, index, buf, cap)` gives the path back in the same form, in every state but UNUSED. The pool list is not kept by the runtime: a sampler that uses the picker below gets it in its settings, per project while the `project` service is loaded. The runtime closes an entry's old generation before it publishes a new record.

A sampler machine can add the on-device sample picker with `<dk/sample/picker.h>`: include the header and call `dk_sample_picker_init(pool, files, ui, settings)` in `init` (with the handles from `dk_sample_pool_open`, `dk_files_open`, `dk_ui_open` and `dk_settings_open`; the picker keeps the 16 paths under the settings keys `pool.0` to `pool.15` and sets them again at the next init) and `dk_sample_picker_fini()` in
`fini`, and call `dk_sample_picker_open_pool(current, pick, arg)` from the click action of the SMP parameter. The picker shows the 16
slots; YES on a slot that holds a sample selects it, YES on an empty slot (or one whose load failed) opens the file browser for that slot, and YES on a file loads it there (`dk_sample_pool_set`); RIGHT on a slot in use gives REPLACE, CLEAR and INFO. `pick(arg, index)` runs after a file was loaded or a slot was selected, and the machine sets its SMP value to `index`.
`modules/machine/digikit/shot` is the example (design: [sample picker](design/sample-picker.md)). Without `core/ui` the picker does nothing.

A module with saved settings gets its SETTINGS... page from a table of fields with `<dk/settings/page.h>`. A field is a `key`, a `label`, a kind (`DK_SETTINGS_BOOL`, `DK_SETTINGS_INT` or `DK_SETTINGS_ENUM`), a default and for an INT a range (-99 to 999) or for an ENUM the option texts. In `init`, call `dk_settings_page_init(&desc, settings, ui)` with the handles from `dk_settings_open` and `dk_ui_open`; it checks the table (`DK_E_FORMAT` for a bad key, range or label) and loads the stored values. In `dk_module.menu`, call `dk_settings_page_fill(menu)`. A BOOL is a toggle, an INT a value row, and an ENUM a row that shows the option; YES on it opens the stock choice popup on the current option (`dk_ui_choice_at`, runtime 0.13.3; a module that uses the page needs that runtime). Each edit is saved under the field's key as decimal text before `changed(arg, field, value)` runs; a refused save puts the old value back and adds a NOT SAVED row. A field with `DK_SETTINGS_RESTART` adds ON NEXT RESTART. The page builds no menu of its own, so the module stays unloadable and reloadable. Enum options may only be appended: the stored number is the index. The fixture `test/settings-page` is the example; the rules are in the header.

For reusable browsing, include `<dk/platform/files.h>` and open the `dk_files` handle in `init` (`dk_chooser_*` of `<dk/chooser/chooser.h>` is the ready-made list).
`dk_files_list(files, root, path, notify, arg)` copies a canonical root-relative NUL-terminated path and returns a positive request ticket;
empty path lists the root. `DK_FILES_SAMPLES` maps to DT2 +Drive or DN2 store `samples/`, and
`DK_FILES_STORE` lists the runtime store on either device. A new request supersedes the previous one.
The public path holds at most 255 bytes; provider limits are smaller (DT2 sample paths 254 bytes,
store paths 159 bytes, DN2 nonempty sample paths 151 bytes after the virtual prefix).

`dk_files_poll(files, ticket, out, capacity)` performs no storage I/O: it returns pending (0), a copied `dk_file_entry` (1), end (2),
or a negative error. Pass space for the whole 304-byte record; only return 1 changes the output.
Rows retain the full path and file/directory kind. Check validity flags before using size or hash.
Size is physical source bytes: DT2 includes the 16-byte trailer omitted by stock ReadDir.
Hashes are typed stored metadata: SHA-256 or DT2's odd 32-bit hash in the first four bytes, big endian.
Listing neither pins contents nor validates a sample; revalidate the selected source when loading it.

An optional callback receives `(client, ticket, state, arg)` in the UI task.
It is a deferred, coalesced readiness hint: poll the supplied ticket and tolerate a stale-ticket error.
Keep `arg` in module memory, never on the stack. Cancel or request another folder without
waiting for old work; late results are discarded. Fill/action callbacks should queue or poll, not read
storage. See the [listing design](design/sdk-files.md) and
the [public boundary fixture](../tests/fixtures/modules/files-proof/src/files-proof.c).

Names a module may import (from `[[import]]` in `sdk/decl`; every one is documented in `<dk/shared/imports.h>`):

| Name | Purpose |
| --- | --- |
| `dk_fw_alloc`, `dk_fw_free`, `dk_fw_block_read` | The firmware's allocator (a large buffer, 32 MiB pool) and eMMC block read (`<dk/core/mem.h>`). |
| `memcpy`, `memset`, `memcmp`, `__muldi3`, `__udivdi3`, `__umoddi3` | Runtime helpers that the compiler calls by itself. |
| `dk_input_*` | Press a key or turn an encoder (`dk_input_open` first). They need `core/input`; without it `dk_input_open` returns `DK_E_MISSING`. |
| `dk_ui_*` | The calls of `<dk/platform/ui.h>`: menus, lists, rows and dialogs. They need `core/ui`. Without it the module still loads, `dk_ui_open` returns `DK_E_MISSING` and each call returns its failure value (`dk_ui_menu_new` NULL, the int calls -1, `dk_ui_menu_is_open` and `dk_ui_menu_checked` 0, the void calls nothing). `dk_ui_tick(ui, fn, arg, period_ms)` is a timer in the UI task: redraw a screen while a load runs; 0 stops it. |
| `dk_time_blocks` | The 1500 Hz block clock. |
| `dk_sink_set` | Sets the sink of a runtime channel (`DK_SINK_LOG`, `DK_SINK_SPAN`) for this module; one owner per channel, cleared after `fini` (`<dk/core/sink.h>`). For debug and profiling modules. |
| `dk_dsp_link_*` | Sets one per-block callback in the block interrupt (`core/dsp-link`; `dk_dsp_link_open` returns `DK_E_MISSING` without it): `void cb(const volatile u16 *rec)` gets the previous DSP reply record. Short C only; clear it in `fini`. |

A load fails with `E_IMPORT` when a name is not in the runtime's table, or when `init` returns `DK_E_MISSING` because a provider the module needs is absent.

`dk_host_register(first, count, fn)` adds SysEx commands. Call it from `init`. The range is released after `fini`. The range must lie inside a range reserved in
`sdk/decl` under `[protocol.ranges]`. Three ranges exist today; `digikit/remote` uses the first two and the probe module (`digikit/probe`) the third:

| Range | Numbers |
| --- | --- |
| `remote` | `0x38` to `0x3d` |
| `remote_state` | `0x3e` to `0x3f` |
| `probe` | `0x32` to `0x35` |

Another range is a change to `sdk/decl`. Run `mise run gen:modules` after it. A handler runs in the firmware's MIDI task. Keep it short and never
wait. The request body is at most 160 bytes. The reply body is at most 879 bytes. Return the reply length, or a negative status.


#### Card services with a local API

[Freqshift](../modules/fx/digikit/freqshift/src/module.c) uses the SDK's FX builders, whose implementation lives in the FX provider. A service can publish its own API when its author owns the function contracts and their compatibility. See [Choosing an API](ARCHITECTURE.md#choosing-an-api) for the public SDK, provider-defined imports and optional resident app queries.

The provider uses
`role = "service"` and `service = "my-service"` in `[module]`. Its module ID ends in
`/my-service`, and it installs as `services/my-service.dks`. Choose an unreserved name of at
most 50 lowercase ASCII letters, digits, hyphens or underscores. The module version is the version
of the API it provides.

The provider lists each exported global ColdFire function in its manifest and declares the same
exports from `init`. For Rust providers using `dkrt_svc_rt::service!`, use its
`exports = [("my_service_ping", api::my_service_ping)]` form. A provider that owns state is an owner
object that implements `Provider` (and the traits of the parts it adopts); its `service!` call names
them: `service!(MyService, "my-service", &[], parts = [Tick], hooks = [], fills = [], exports = [...])`.

A hook name may appear once per disjoint device set (`devices` in `[[hook]]`): the loader takes the entry for its own device and refuses a duplicate. `init` declares every hook of the file under its plain name, with no device in the Rust call: the loader matches each declaration to the manifest entry of its own device and drops the declaration of a hook that the manifest lists for another device only. A declaration that no entry of the manifest has, and an entry of its own device that was not declared, are refused (`E_DECL_KIND`).

A service can also take a patch of the firmware: `[[patch]] name = "..."` (the name is a patch site of the port file) and `patches = [("name", 4, MyService::table)]` in `service!`; the function gives the bytes from the instance `start` made. See [PATCHING](PATCHING.md) "Patches".

```toml
[[export]]
name = "my_service_ping"
```

The consumer declares the provider and minimum compatible version in its manifest. Its ColdFire
object must link every listed symbol. Put the ABI declaration in a header or Rust module shared
with consumers. The packer writes a hard service dependency and the loader binds the function
to that provider. A compatible provider has the same major version and is at least the declared
minimum. Loading the consumer selects the service. Merely placing the provider on the card does
not load it.

```toml
[[service_import]]
service = "my-service"
min_version = "1.2.0"
names = ["my_service_ping"]
```

The optional `callback_order` in the provider's `[module]` is an unsigned integer. The core
walks registered service rows after its in-image rows, in ascending order, breaking ties by service
name. It does not use this order to initialize packages or resolve dependencies. A service without
an order follows the explicitly ordered services. The services of the runtime have the numbers 100
through 700: [callback order](ARCHITECTURE.md#callback-order) says what the number decides.

Pack the service with `patchkit pack test/local-ping --device dn2 -o /tmp/local-ping.dks`.
See the working [local-ping provider](../tests/fixtures/modules/local-ping/module.toml)
and [consumer](../tests/fixtures/modules/local-ping-user/module.toml). Use `patchkit services --device dn2 FILE.dkm`
to show the providers a packed consumer needs. Add `--pack-dir DIR` to pack those providers and
their dependencies for a fresh card. For a repo service under `services/`,
`mise run module:check service/NAME` checks the crate and its declarations.

Runtime 0.11.1 adds the callback-order and local API metadata. Build these files with its
patchkit. Transfer checks that runtime minimum before uploading a selection with those
dependencies. Older metadata-less SDK packages still load on 0.11.1, and SDK-provided imports
retain their usual declarations and inference.

## 8. Build, check, pack, run

| Task | Command | What it does |
| --- | --- | --- |
| Build | `mise run module:build -- PATH [--check]` | Compiles the sources to objects in `out/cache/dko/<id>/` (`patchkit build`). `PATH` is the module folder or the module id; no path builds every module. An object whose sources did not change is skipped. `--check` fails when the objects are stale; `--force` compiles anyway. `patchkit dko show FILE` prints what an object holds. |
| Check | `mise run module:check -- ID [--device dt2\|dn2]` | See below. |
| Memory audit | `mise run module:audit -- NAME [--device dt2\|dn2]` | Packs the module and the run-time modules it requires, loads them on a ColdFire-only emulator, drives the UI and reports ColdFire stores outside the module's blocks (pc, address, the code it belongs to). It runs the Vitest device test `runtime/core/tests/memaudit-module.manual.device.test.ts` through `tools/devtools/module_audit.sh`, which first builds the patchkit CLI and the daemons when they are stale. About 1 to 2 minutes per device. |
| Pack | `mise run module:pack -- ID --device dt2\|dn2 [-o FILE] [--write-ids]` | Builds the objects that are stale and makes the `.dkm` from them in one command (no separate build step). Default: `out/patch/NAME-DEVICE.dkm`. It refuses a module that cannot be packed, for example one with no `dk_module`. `--write-ids` writes `declared_ids.txt` beside `module.toml` anew, from the declaration tables of the module (`<dk/platform/declaration.h>`). |
| Pack all | the workbench app | Builds and packs the run-time modules of a device in-process when its library is read (the Transfer page, the memory panel, the default modules), into `out/modules/<device>/<id>.dkm`. |
| Emulator | `mise run workbench` | Starts the emulator. Run it in another shell. |
| Run | `mise run dk:run -- ID --emu` | Builds, installs the module with its services, adds it to the boot selection, restarts, checks that it loaded and shows the log ([DEVELOPMENT.md](DEVELOPMENT.md#run-a-module-wb-run)). |
| Run on a device | `mise run dk:run -- ID --port Digitakt` | The same on a device that has the digikit runtime. The port is a part of the MIDI port name. |
| Iterate | `mise run dk:dev -- ID --device dn2 --keys 'tap:...,shot:NAME'` | Builds, reloads a kept emulator daemon and writes `out/runs/devreload/<dev>/NAME.png` for each `shot:NAME` (`--json` for a text report, `--watch` to rebuild on each save). A changed content module is reloaded by the runtime without a boot; a UI-only change of the runtime swaps in about 4 s; any other change boots (DN2 5 s, DT2 10 s). Iterate on DN2 and check DT2 at the end. It is no proof: finish with `module:check`. See [TESTING.md](TESTING.md). |
| Log | `mise run dk:log -- --emu follow` | The runtime log. See section 12. |
| Card | `mise run dk:store -- --emu info` | Lists the store. Prints one `capacity` line per resource. |

Every task takes `-- --help`. Hardware is a deliberate step: do not flash a device from these commands.

`module:check` runs the conformance suite on the SHARC-only rig, then one pytest process for the module's own tests. What it runs depends on the kind:

| Kind | What `module:check` runs |
| --- | --- |
| `machine` | The machine conformance of `packages/sharc-rig-kit` on both devices, or on one with `--device`. Every parameter at its limits, many notes, modulation, long notes and retriggers. The write-set check is part of it. |
| `fx` | The effect conformance of the kit: signals, parameter limits, modulation, switching and a long run. It checks returns, registers, the write set and the instruction budget. |
| `tool` | No conformance suite. It checks the objects against their sources. |
| machine and effect | Also runs `init` in the emulator and writes `[uses.dt2]`, `[uses.dn2]` and `build/gen/gallery.json`. |
| all | The module's own tests: `tests/**/test_*.py` of the module, and the digikit test files of the kinds of its `tests/scenarios/*.toml`, limited to those scenarios. These may build or launch an emulator. |

A module owns its tests. They live in the module folder and nothing else lists them:

| File | Found by |
| --- | --- |
| `tests/test_*.py` (also in subfolders) | `module:check`, `gate`, `test`. The basename must be unique in the repository (no `__init__.py`): start it with the module name, for example `test_hello_range.py`. A helper next to the test is imported by its name. The repository root and `tests/` are on `sys.path` (`tools.*`, `support.*`). Use `Path(__file__).parents[1]` for the module folder. |
| `tests/*.test.ts` | The Vitest project `module-tests` (`pnpm test:host`). |
| `tests/scenarios/*.toml` | The digikit scenario runner (`pk_digikit_scen list\|run NAME`) and the tiers, next to `tests/digikit/scenarios/`. Scenario names are unique across both places. |

A change in a module selects the module's own tests and those of the modules that depend on it. A change only in `tests/` runs the tests and no
build. A PCM pin of a module stays in that module's `tests/scenarios`. Nothing outside the module folder names a user module: `mise run
check:layers` (rule `self-contained`) fails on a module id or path in code or tests. Docs and `*.md` files may name modules. A module with
`host = true` in `[module]` is exempt: the workbench speaks its protocol (the remote control service). Tests of shared tools use the fixtures in
`tests/fixtures/modules` (`test/sine` is the small dynamic machine, `test/dyn-fx-gain` the effect; all fixtures are in the [fixture table](TESTING.md#fixture-table)), or a made-up id such as `acme/demo`.

After the tests pass, `module:check` packs the module for each device. It prints a `size` line and two more lines, `needs` and `fits`.

"Fits" means this: the load needs CPU memory, DSP memory, machine rows, voice rows, parameter rows and page rows. The `fits` line says whether an
**empty** device has enough. The limits come from `[limits]` in `devices/*.toml`.

| Limit | Digitakt II | Digitone II |
| --- | --- | --- |
| Modules at once | 8 | 8 |
| Module file | 128 KiB | 128 KiB |
| ColdFire memory, all modules | 2 MiB | 2 MiB |
| DSP area, all modules | 512 KiB | 320 KiB |
| Machine types and voice rows | 8 | 8 |
| Parameter rows | 16 | 16 |
| Page rows | none | 8 |
| Effects at once | 3 | 3 |

`fits an empty device` does not mean it fits next to your other modules. On a running emulator or device, `dk:store -- --emu info` shows what is
used and what is left. The runtime refuses a module that does not fit, with its own code, for example `E_NOMEM` or `E_DSP_NOSPACE`.

Device facts for authors are in `.agents/skills/digikit-module/references/devices.md`.

Trace marks (`DK_TRACE_LOG`, `DK_STEP`) are switched on with `--trace` on `module:pack`, `module:check` and `dk:dev`: see `sdk/README.md`, "Tracing".


## 9. What happens when a module loads

At boot the runtime gives each selected module a state: SELECTED, then PLANNED or REFUSED, then INIT, DSP LOADING and ACTIVE. FAILED and SKIPPED are the other ends. The boot plan reads only the header tables, so a REFUSED module never ran any code. A refusal and a failure each carry a load code and a reason that Transfer and the DIGIKIT menu show:

- `E_MISSING`, `E_CONTRACT`: a service the module needs is not there, or needs a newer runtime.
- `E_PLAN_FIT`: the module's `[uses]` do not fit what the modules before it in the selection left (the reason names the resource).
- `E_PLAN_KIND`, `E_PLAN_OWNER`, `E_PLAN_KEY`: a record kind has no owner, two modules own one kind, slot or hook site, or two modules give one key.
- `E_INIT`: `init` returned non-zero. `E_DECL_KIND`: the header table has record kinds, slots, hooks or exports that `init` did not declare. Both end FAILED.
- other codes (`E_NOMEM`, `E_DSP_*`): the load failed after the plan accepted the module.

In safe mode no module loads and every one is SKIPPED. The table of every code with the tests that prove it is `runtime/core/tests/refusal/refusal-table.ts`.

## 10. Versions and compatibility

[MODULES.md](MODULES.md) explains the version rule. What you do:

- Versions are per surface ([plan](plans/sdk-versioning-by-service.md)): the runtime release (`[runtime] version` in `sdk/decl`; 0.x until 1.0.0, where a MINOR may break and a PATCH only adds) for what the
  runtime serves, and one version for each service file (`services/<service>/dks/module.toml`) for its imports and the structs it owns. Each import has `since`, the version that added it, on the scale of its surface.
- `pack` writes the newest runtime-import `since` into the `.dkm` header (the runtime version the module needs; 0 when it links no runtime import) and, for each service, a need with the newest `since` of its imports.
- The runtime refuses a module when that version has another major or minor than the runtime's, or a higher patch. The error is
  `E_CONTRACT` (-48): repack the module with the runtime of the device. A service need is met by a provider of the same MINOR (0.x) and a patch at least the need's, else `E_IMPORT`.
- `[module] version` is yours. Change it for every release. The export file name carries it.
- A run-time machine has no fixed type number. The runtime assigns one at load. Never write the number into code or a test.
- The machine key and the effect ID of saved projects and kits come from the packed name and the `id` in `[[machine]]` or `[[fx]]`. Do not
  rename either after users have saved data. A pack with `--name` makes an alias with its own keys.

## 11. Export and import

```sh
mise run module:export -- AUTHOR/NAME                    # out/patch/AUTHOR-NAME-VERSION.dkmod
mise run module:import -- FILE.dkmod --dir ~/my-modules  # unpack into ~/my-modules
```

A `.dkmod` is a deterministic zip. It holds the module folder without its `build/` and `tests/` folders and without OS junk files. Entries are sorted and share one time
stamp. A top-level `package.toml` lists id, version, author, type and the SHA-256 of every file. Two exports of one tree are byte-identical. Packing, unpacking and reading live in patchkit (`patchkit dkmod export|import|read`, `packages/patchkit/src/dkmod/`). A module with a Workbench page (`workbench/index.tsx`) also carries its prebuilt page bundle `page/index.js` (listed in `[files]` and as `[page] sha256`), built by the module's `page-bundle` target; `module:export` runs it first.
A module whose crate needs a crate from outside the module folder (a `path` dependency) cannot be built from an exported package: the package holds the folder alone, and the build stops at the missing crate. Mantra is one (packages/script-vm).

A `.dkmod` holds no SDK code: it builds against the SDK of the machine that imports it (the packer links the SDK components the module calls). Build it again after an SDK update.

An export is no backup: it does not hold the module's tests. Keep the module folder under version control. An imported module builds and packs; `module:check`
runs its conformance suite and packs it, and has no tests of its own to run. A module imported under the repository's `modules/` still declares
test targets in its `project.json` for files that are not there; `README.md` can name them too.

`import` checks every hash. It refuses extra or missing files, the author `core`, the type `framework` and an id that is already known. `--replace`
allows a known id and replaces the module's folder, but keeps its `tests/` (a package made with tests in it replaces them). Without `--dir` it uses the first folder of `PATCHKIT_MODULES`. After an import, run `module:check` before you trust the code.

## 12. Logging

- ColdFire code logs with `dk_log(level, msg, value)` (`<dk/core/log.h>`; 24 characters of the message are kept). `DK_TRACE_LOG(msg, value)` of `<dk/core/trace.h>` is `dk_log` at the trace level and exists only in a `--trace` build.
  Levels: 0 error, 1 warn, 2 info, 3 debug, 4 trace.
- A DSP routine has no log call. The runtime logs its faults (`MACHINE_FAULT`, `MACHINE_DISABLED`) and a stopped DSP.
- Each event carries its level and its source, the runtime or a module. With DEBUG off in the menu, only errors are kept.
- Read the log:

  ```sh
  mise run dk:log -- --port Digitakt follow --level L --module NAME     # use --emu for the emulator
  mise run dk:log -- --port Digitakt level                              # print the levels
  mise run dk:log -- --port Digitakt level debug                        # set the default level
  mise run dk:log -- --port Digitakt level --module NAME=trace          # one module; NAME=default clears it
  ```

  `dk:run` follows the log for you. Levels are not stored on the card. They reset at boot.
- Details: [DEVELOPMENT.md, "Module loop"](DEVELOPMENT.md#module-loop) and `docs/findings/46-digikit-debug.md`.


## 13. Looking things up

| Question | Where |
| --- | --- |
| What a module is, why it is built this way | [MODULES.md](MODULES.md) |
| Version numbers, imports, log kinds, protocol numbers | `sdk/decl` |
| Imports, headers per layer, tracing | [sdk/README.md](../sdk/README.md), `<dk/shared/imports.h>` |
| Machine, effect and tool contracts | `<dk/machines/gen/machine.h>`, `<dk/fx/gen/fx.h>`, `<dk/page/page.h>`, `<dk/core/module.h>` |
| What differs between the devices | `devices/digitakt-ii.toml`, `devices/digitone-ii.toml`, `.agents/skills/digikit-module/references/devices.md` |
| Knob and parameter rules | Sections 5.2, 5.3 and 5.7, `docs/findings/02-machines-and-parameters.md` |
| DSP recipes and assembler traps | `.agents/skills/digikit-module/references/dsp-recipes.md`, `selas-pitfalls.md` |
| What each reference module taught | `docs/findings/54-module-cookbook.md` |
| The `.dkm` and registry formats | [design/digikit-dkm.md](design/digikit-dkm.md), [design/digikit-registry.md](design/digikit-registry.md) |
| `core/*` modules, patching, anchors | [modules/README.md](../modules/README.md), [PATCHING.md](PATCHING.md) |
| The module loop and tests | [DEVELOPMENT.md](DEVELOPMENT.md), [TESTING.md](TESTING.md) |
| The same workflow for coding agents | `.agents/skills/digikit-module/SKILL.md` |

The firmware reference (`mise run fw:reference`, which writes `out/reference/fw.html`) is for `core/*` adapters. Content modules do not use
firmware declarations or anchors.
