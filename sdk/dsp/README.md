# SDK DSP kernel library

Small SHARC+ kernels for module authors. A module includes the file it needs with `#include "dsp/<concept>/<name>.inc"`; there is
no shared copy at run time, the text is assembled into each module. The module build has `sdk/` and `sdk/dsp/contract/` in its SHARC+
include path: the files of the concept folders (`osc/`, `filter/`, `dynamics/`, `delay/`, `util/`, `sample/`) are included by their
`dsp/<concept>/<name>.inc` path. `contract/` holds the call convention (`dsp/contract/call.inc`), the includes generated from
`sdk/decl` (`dk_machine.inc`, `dk_fx.inc`, `dk_filter.inc`, `dk_sample_pool.inc`) and `dk_trace.inc`; these are included by bare name.

Two forms:

- Step macros (the `.inc` files in the concept folders, table under Macros): one sample of a kernel, for a module's own block loop.
- Block routines (`contract/call.inc`, `filter/biquad.inc`, `filter/svf.inc`): whole-block routines on the stock C convention.

Style: [docs/sharc/style.md](../../docs/sharc/style.md), in particular section 5a (rules from the manuals).

New module? Start with the [DSP development loop](../../docs/MODULE-AUTHORING.md#dsp-development-loop)
for scaffolding, rig tests, opt-in tracing and checking a saved capture.

## Filter contract

The DSP side of a filter is two entry points and a descriptor: [`<dk/filters/gen/filter.h>`](../include/dk/filters/gen/filter.h),
from [sdk/decl/filter.toml](../decl/filter.toml). It follows the machine contract: same entry and return, same registers, a
descriptor with a magic and a version, module state that the caller owns and zeroes. The differences:

| Point | Machine | Filter, and why |
| --- | --- | --- |
| Entries | `note_on`, `render` | `coef` and `process`: stock has a coefficient stage and a process stage, and a stereo voice needs one set of coefficients for two channels. |
| Descriptor | parameters, voices, state | coefficient bytes, state bytes per voice and channel, one flag. A filter always has two knobs, and stock decides the voices. |
| Cleared | state at first use, some bytes at each note | both blocks at a new filter; at a note only if the filter asks: a stock filter rings on across notes. |
| Inputs | pitch, velocity, parameter words | the stock cutoff, 0.0 to 1.0, with envelope and key tracking, and the two knob values as floats: what stock holds at the filter stage. |
| Output | writes `out` | filters the stock buffer in place. |
| Promise | finite, at most DK_LEVEL_BOUND | the same. |
| Cost | `machines.voice_cost` | `coef` for each voice, `process` for each channel; the stock filter it replaces does not run. |

Include `dk_filter.inc` for the constants. On the rig, `filterSuite` of `@digi/sharc-rig-kit/suite` runs the common cases against
a filter and holds it to its claim; [digikit/resonator-bank](../../modules/filter/digikit/resonator-bank) is the example.

## Profile a module and compare two builds

Start with a case that plays a known signal on the SHARC rig. Use ordinary function labels and keep the
hardware loop's end label on its last instruction. The profiler counts the PCs and the symbol map
and static loop analysis do the attribution. A module author does not need to add a timer or a profiling
call to `note_on`, `render`, `process` or helpers.

| What to measure | How to turn it on | What runs in a normal module build |
| --- | --- | --- |
| Dispatch cost per call and block | Workbench **Include DSP block costs** or `wb profile calibrate run` | The runtime measures calls at the adapter. When idle the adapter checks whether recording is enabled, with no extra instructions inside the module. |
| SHARC hotspots per function and hardware loop | `rig_profile.ts` on an isolated case, or `wb profile record --cpu sharc` on a profiler-enabled emulator | The host counts instructions externally. No trace build or author-inserted probes are needed. |
| A log or fault breadcrumb inside a module | Add `DK_TRACE_LOG` or `DK_STEP`, then pack with `--trace` | The markers compile out of the ordinary pack. `--trace` builds a separate pack and adds its own instructions. |

The [trace API](../README.md#tracing) explains how to place a mark and choose its scratch register.
The [instrumentation guide](../../docs/INSTRUMENTATION.md#profiles) covers Workbench recording and the CLI.
Use the same instrumentation settings on both sides of a comparison. Measured instruction counts, static
instruction bounds and board cycle measurements answer different questions.

### Worked example: PLUCK

**Instruction bound.** PLUCK's `_pk_render` has a 32-trip hardware loop ending at `_pk_loop`. Its
baseline body has 23 instructions and executes 736 instructions per rendered block. Combining the
peak update and the output store in the last instruction makes the body 22 instructions and the bound
704. The store reads the already-computed sample in R8, and the ALU updates F13, so the float operation
order and stored sample are the same. This bound covers the loop body. The note-on, coefficients,
rest of the render routine and adapter have separate costs.

From the repository root after setup, build the profiler inputs if they are missing:

```sh
pnpm nx:pilot run patchkit:cli
pnpm nx:pilot run sharc-rig:build       # uses the shared core from mise run gen:core
mise run wasm:dkprof
```

Run the named reference and sound checks first. The DT2 float32 model case plays note 60 against
`ref/model-default.f32` with absolute tolerance `2e-5`. The two-note pins cover DT2 and DN2. The
checks also cover a new note, quiet termination, pitch and state independence.

```sh
pnpm nx:pilot run digikit/pluck:test-dsp
```

For an A/B without editing the source checkout, make an ignored copy of the tracked source. Use a new
output directory if the comparison has already been run. In the copy's
`modules/machine/digikit/pluck/src/dsp/pluck.s`, combine the last two instructions of `_pk_loop` as
shown. You can also point `DIGI_RIG_ROOT` at an existing checkout of build B.

```sh
comparison="$PWD/out/runs/dsp-workflow/phase4/pluck"
variant="$comparison/B-source"
mkdir -p "$variant/out"
git archive HEAD | tar -x -C "$variant"
ln -s "$PWD/out/tools" "$variant/out/tools"
```

```diff
-        F13 = MAX(F13, F0);
-_pk_loop: DM(I0, M6) = R8;
+_pk_loop: F13 = MAX(F13, F0), DM(I0, M6) = R8;
```

Profile the same two zero-based steady blocks on each target. Blocks 2 and 3 are after the trigger
and note-on on both adapters. Keep the target, note, parameter words, block selection and rig binary
matched for each A/B.

```sh
export DIGI_SHARC_RIG="$PWD/dist/bin/sharc-rig"
export DIGI_PATCHKIT="$PWD/dist/patchkit/patchkit"
for device in dt2 dn2; do
  node tools/devtools/rig_profile.ts digikit/pluck --device "$device" \
    --case limits/all-default/note60 --blocks 2,3 --out "$comparison/A/$device"
  DIGI_RIG_ROOT="$variant" node tools/devtools/rig_profile.ts digikit/pluck --device "$device" \
    --case limits/all-default/note60 --blocks 2,3 --out "$comparison/B/$device"
done
```

The report names `_pk_run` as the hottest function label and the 32-trip loop in `_pk_render`
as the biggest module loop. These are self counts of the modeled SHARC, per block.

| Scope | DT2 A → B | DN2 A → B |
| --- | ---: | ---: |
| 32-trip string loop | 736 → 704 | 736 → 704 |
| PLUCK code | 905 → 873 | 905 → 873 |
| Full rig call, including adapter | 1,939 → 1,907 | 2,105 → 2,073 |

Compare the two-note renders on each target with the existing rig report. The script below uses the
same reporter as `DIGI_RIG_REPORT=1` and compares the float32 WAV files. Both builds matched their
device's original audio pin and their samples were byte-identical on the rig. This experiment
measured no board cycles. For a board timing claim, pair the same workload on hardware and follow
the [calibration workflow](../../docs/INSTRUMENTATION.md#calibration-runs-wb-profile-calibrate-run).

```sh
for source in "$PWD" "$variant"; do
  DIGI_RIG_ROOT="$source" node --input-type=module <<'JS'
import { resolve } from 'node:path';
import { reportRigFile } from './packages/sharc-rig-kit/src/soundcheck.ts';

const file = resolve(process.env.DIGI_RIG_ROOT, 'modules/machine/digikit/pluck/tests/rig/equiv-note.toml');
const results = await reportRigFile('digikit/pluck', file);
console.log(results.join('\n'));
if (results.length !== 2 || results.some((result) => !result.includes(': pin matches'))) process.exitCode = 1;
JS
done
for device in dt2 dn2; do
  key="digikit-pluck.$device.note-60-at-the-default-parameters-is-pinned-$device"
  cmp "out/rig/$key/out.wav" "$variant/out/rig/$key/out.wav"
done
```

Use **Performance → Open capture…** with either `profile.json`. Workbench shows its functions, loops
and PCs in Profile, even with the emulator stopped. Use the same file at the CLI with `node tools/devtools/wb.mjs --format json profile report FILE`.
Rig exports carry their own symbol placement and loop analysis when `dkprof.wasm` was available.
For the original running-target captures, use **Performance → DSP blocks → Open capture…** to
see each dispatch estimate and worst block. Switch to **Timeline** for the same capture's ColdFire
events, if present.

To repeat with an effect, use its named rig case. This example drives the master test chain with a
fixed noise input and the middle knob value. To measure the effect on its actual send route, replay
its calibration case on the emulator or a connected device.

```sh
node tools/devtools/rig_profile.ts digikit/freqshift --device dt2 \
  --case params/all-mid/noise --blocks 2,3 --out out/runs/dsp-workflow/phase4/freqshift/dt2
```

### Render and compare audio from the CLI

Use the [Workbench CLI audio workflow](../../docs/INSTRUMENTATION.md#render-and-compare-audio-from-the-cli)
to save a named rig case as WAV and JSON and compare it with a later build.

### What to check on each target

Use the [generated register contract](REGISTERS.md) on both devices. Keep an explicit numerical
reference, state layout and initialization rules, buffer sizes and aliasing rules, and register
clobbers with any shared kernel. Extract a kernel once more than one caller needs that contract.

| Contract point | Digitakt II 1.17 | Digitone II 1.12 |
| --- | --- | --- |
| DSP area shared by modules | 512 KiB | 320 KiB |
| Machine gate | The declared gate drops on release. | Gate stays high. The first trigger block stages the note and the next block calls `note_on`. |
| Stereo machine output | The adapter routes R through the odd stock voice of the pair. | The adapter uses a per-slot R buffer and runs the stock stages on R. Above eight stereo slots in a block, excess slots play mono. |
| Sample backing | The runtime uses stock sample slots. | The runtime uses reserved DDR. |

Check those behaviours through the [machine contract](../../docs/MODULE-AUTHORING.md#71-machine-voice-dkgenmachineh),
[sample API](../../docs/design/sample-api-1.5.md) and device profiles for
[DT2](../../devices/digitakt-ii.toml) and [DN2](../../devices/digitone-ii.toml). Include note-on, tail or
release, and stereo or sample boundaries where the module uses them.

## Build rules for DSP sources

- **Data sections are 32-bit words.** `.SECTION/DM name;` is assembled as `.SECTION/DM/BW name;`. The assembler (the Selache fork) lays out a plain `/DM` section in 40-bit words (five bytes for each `.VAR`, symbols counted in words). A module stores 32-bit words in memory order: four little-endian bytes for each `.VAR`, symbols counted in bytes. `/BW` gives this layout. Write `.SECTION/DM name;` as before; `patchkit` makes the change (`byte_addressed_data` in `packages/patchkit/src/build/sharc_obj.rs`). A section that already names `BW` or `DOUBLE32` is not changed.
- **DO loops have no fast-loop bit.** The assembler can set the F1-active bit of a `DO` opcode by itself; `patchkit` turns this off. Write `(F)` on a `DO` that needs the bit.
- **Names must be defined or declared.** A word that is not an instruction, register or label of the source is taken as an external symbol. The object build fails for a relocation against a name that is neither defined in the source nor declared with `.EXTERN` (for example a register that SHARC+ does not have). The error gives the line.
- **`Rn = Fm` is not a plain transfer.** Write `Rn = PASS Fm` (the ALU PASS, which sets the ASTAT flags) or use R registers (`Rn = Rm` is a Ureg transfer and leaves ASTAT alone).

## Register rule for macros

Every macro names all registers it uses as arguments: inputs, outputs, temporaries and constants. The caller allocates
the registers and can see which ones the macro writes. A macro touches no other register, flag-dependent state or pointer.
Constants (0.5, 1.5, 2.0, 1/32) are passed in registers that the caller loads before the loop. The caller writes the
`;` after a macro call. A macro is several instructions separated by `;`, so a loop-end label must never be on the
first line of a macro expansion: put the label on a trailing instruction (usually the store).

The exact oscillator/noise extractions below retain inline fixed constants where the existing machine schedule
loads them. Their destination registers are explicit arguments; they do not hide any register use. Integer and
floating-point register names alias the same storage: pass the matching R aliases required by the sine macro.

Rules that apply to the loop around a macro (style.md 5a):

- A block loop has 4 or more instructions.
- Do not use a DAG register within 4 instructions of loading it.
- A multiplier input that comes from the previous instruction costs stalls (2 if both inputs, 1 if one).
- Keep data in DM.
- The stall costs are not measured in the emulator; it counts instructions.

## Macros

| File | Macro | Instructions per sample | Notes |
| --- | --- | --- | --- |
| `dynamics/gain.inc` | `DK_GAIN_STEP(OUT, IN1, GN)` | 1 | y = x g |
| `util/smooth.inc` | `DK_SMOOTH_STEP(CUR, TGT, NEAR, A, K, D, M)` | 16 per value, per block | one pole towards a target with an exact arrival; `A` sets the time (`DK_SMOOTH_A` is 22 ms) |
| `util/unit.inc` | `DK_UNIT(R, ONE, ZERO)` | 2 per value | a float taken into 0.0 to 1.0, also one that is not a number or is infinite |
| `util/simd_keep.inc` | `DK_KEEP_S_SAVE(BUF, PTR)`, `DK_KEEP_S_RESTORE` | 17 each | keep S0 to S15 around a routine that uses SIMD |
| `dynamics/gain.inc` | `DK_MIX_STEP(OUT, IA, IB, MIXV, TMP)` | 3 | y = a + m (b - a) |
| `util/ramp.inc` | `DK_RAMP_SETUP(STEP, CUR, TGT, INVN)` | 2 per block | step = (target - cur) / 32 |
| `util/ramp.inc` | `DK_RAMP_STEP(CUR, STEP)` | 1 | cur = cur + step |
| `filter/onepole.inc` | `DK_ONEPOLE_STEP(OUT, IN1, COEF, TMP)` | 3 | y = y + a (x - y) |
| `dynamics/sat.inc` | `DK_SAT_STEP(OUT, IN1, ONE, HALF, K15, TMP)` | 5 | cubic soft clip, \|y\| <= 1 |
| `util/exp2.inc` | `DK_EXP2(OUT, IN1, NI, T, CR, CF)` | 20 | 2^x, degree-5 polynomial and SCALB, relative error 2.3e-7 over \|x\| <= 30; constants are inline immediates |
| `util/tan.inc` | `DK_TAN(OUT, FN, A, B, D, CR, CF)` | 33 | tan(pi x) for x = f / fs in [0, 0.45], half-angle polynomial and DK_RECIP, relative error 1.2e-6 |
| `filter/svf_coefs.inc` | `DK_SVF_COEFS(KA1, E1, A2D, KA2, A3D, G, K, KS, T1, T2, CR, CF)` | 20 per band, per block | the coefficient record of one TPT state-variable band from g = tan(pi f / fs), k = 1 / Q and ks = k times the output gain |
| `util/recip.inc` | `DK_RECIP(OUT, IN1, TWO, TMP)` | 7 | 1 / x, 2 Newton steps |
| `util/recip.inc` | `DK_DIV(QUO, NUM, DEN, TWO, TMP, TMP2)` | 8 | n / d |
| `util/recip.inc` | `DK_RSQRT(OUT, IN1, HALF, K15, TMP, TMP2)` | 16 | 1 / sqrt(x), 3 Newton steps |
| `osc/noise.inc` | `DK_XORSHIFT32_STEP(STATE, TMP, RIGHT)` | 6 | unsigned xorshift32; RIGHT holds -17 |
| `osc/noise.inc` | `DK_XORSHIFT32_LOAD_STEP(STATE, TMP)` | 7 | same recurrence, retains BD's inline shift load |
| `osc/oscillator.inc` | `DK_SINE_POLY_STEP(OUT, X, SQUARE, COEF, OUT_BITS, COEF_BITS)` | 16 | BD/PD polynomial on already folded phase, -0.25 to +0.25 |
| `sample/float.inc` | `DK_SAMPLE_CURSOR_STEP(INDEX, FRAC, HI, LO, MASK, TMP, CARRY)` | 5 | exact split integer/fraction update for signed Q16.16 rate |
| `sample/pcm16_fetch.inc` | `DK_SAMPLE_PCM16_FETCH_WORDS(BASE, INDEX_A, INDEX_B, WORD_A, WORD_B, ADDR, DAG)` | 8 per pair | raw packed containing words; caller-owned protection and validated scalar addressing |
| `sample/pool.inc` | `DK_SAMPLE_POOL_CHECK_ADMISSION`, `_CHECK_EPOCH`, `_LATCH_EPOCH`, `_ACQUIRE`, `_RELEASE`, `_FAIL_CLOSED`, `_POISON_COUNT` | as `sample/bank.inc` | the bank macros for one of the 16 pool records of `<dk/sample/pool.h>`: the record and the control set are addressed through two I registers instead of fixed symbols |

Each file has a header with the maths, the arguments, the instruction count and the accuracy. The float32 reference
models are in `tools/patchkit/dsp_ref.py`; the tests are in `tests/patchkit/test_dsp_kernels.py`.

The extracted noise/sine references and tests are `tools/patchkit/dsp_osc_ref.py` and
`tests/patchkit/test_dsp_osc_kernels.py`. Noise seeds, state storage and float conversion remain caller-owned;
zero is an absorbing state. The sine macro approximates `-sin(2*pi*x)` on its folded input domain, with separate
float32 rounding at each operation; phase wrapping, folding and modulation remain in the machine. These macros
replace the corresponding code in BD, PD and pluck while preserving the assembled instructions and data.

## Speed

Sequential macros do not pack stages into multifunction instructions (a multiply and an add in one instruction, or a
load with a compute). The counts above are the sequential counts. For peak speed a module interleaves the stages by
hand; the block routines (below) do this inside.

Four more rules decide how fast a module runs, on the device and in the emulator:

- **Flush decaying values to zero.** An envelope tail or a filter or feedback state that keeps being multiplied
  shrinks until it is inaudible, and a product below the smallest normal float (about 1.2e-38) underflows to zero
  and sets MU and the sticky MUS. Set such a state to zero once it is inaudible (below -120 dB, about 1e-6), so the
  loop does not spend cycles on values that no longer matter. The emulator's fast tier now runs these underflowing
  multiplies itself (zero result, MU and MUS as the device sets them), so a tiny value no longer sends a loop to the
  interpreter, but flushing still saves the cycles.
- **Process the whole block in one loop.** Render `DK_BLOCK` samples (32) in one `DO` loop and keep state in
  registers across it. A routine called once per sample pays its entry cost 32 times per block.
- **Keep writable data off pages that hold code.** The emulator watches the pages it decoded code from, and a store
  into one made it recheck the decoded code. The decode watch is exact now (a store that does not hit decoded code
  costs nothing), but code and data on separate pages still keep the fast tier's code checks clean.
- **SIMD multiplies that underflow still leave the fast tier.** A multiply with PEYEN set has a second MU and a
  second sticky flag for the Y element, which the fast tier does not model, so an underflowing product there runs
  in the interpreter. Flush the state, or use scalar multiplies on values that can decay.

## SIMD in a kernel

What the reader's kernels taught (`filter/halfband_pair.inc` and `sample/sinc6_stream.inc` are the examples; PRM =
SHARC+ Core Programming Reference, see [SHARC sources](../../docs/sharc/SOURCES.md)):

- **Two channels or two neighbours.** PEx and PEy take consecutive words of one load (PRM, Memory, "Byte Address Space
  Overview of Data Accesses"): interleaved [left, right] data gives one element a channel, so one instruction is one tap of
  both; a plane gives each element every other frame, with the weights of a row in the same order, and the two sums are added
  once at the end.
- **Short words.** In byte space a SIMD (SWSE) load takes a frame and the next one, at any frame address; in short-word space
  it takes every other short word. A short-word access has no parallel compute and only M4 to M7 as modifiers: give the
  multiplies to the normal-word loads (the weights).
- **Cross elements.** A compute cannot read the other element. `R0 = S1` moves both ways in SIMD (R0 = S1 and S0 = R1) and
  may ride on a compute. A store of one register writes two words, the next element's behind it: leave a word of room behind
  the output, or store the last one with SIMD off.
- **Mode switch.** It takes effect one instruction late and costs no stall (PRM, "Pipeline Flushes and Stalls"): keep
  SIMD on over the whole loop, not per sample. The stock firmware sets it, puts a DAG modify behind it and runs its loops with
  interrupts on; the stock interrupt wrapper saves S0 to S15 and the PEy accumulators (finding 130).
- **S registers are kept registers** (REGISTERS.md): the routine that turns SIMD on, or its caller, saves what PEy writes.
  A compare or an index computation writes the S registers too, though nothing reads them.
- **Jumps** in SIMD need both elements' conditions; a conditional compute runs in each on its own. Keep the branches outside.
- **Weights in registers** (six for a symmetric 23-tap half-band) cost one instruction a tap and no second data access;
  adding the two mirrored samples first would cost three instructions for two taps.
- Module data symbols are byte addresses: reach a table's words through an I register with an offset, never by `symbol + n`.
- **Not modelled, so not used:** the register swap `Rn <-> Sm` (the emulator leaves Rn unknown), and a PM load in SIMD outside
  the dual data move.

What is known about the real chip, from the firmware and the manuals (nothing here is measured on a device):

- **SIMD short-word loads from external memory** (the sample planes): the manual allows them at short-word alignment (PRM,
  Memory, "Sizes and Alignment Restrictions in SISD and SIMD Modes"); stock never does it (no SW load between PEYEN set and
  clear in DT2 1.17 or DN2 1.12, by address order).
- **`R2 = MR0B, R0 = S1` under SIMD**: allowed. An MR move is a compute (PRM, "MR Register Data Move Operations"), a compute
  may ride with a register move (Type 5), and a move between complementary pairs runs in each element (PRM, "Conditional
  SIMD Execution Summary").
- **An interrupt inside SIMD** clears PEYEN before the stub writes R4, R8 or R12, so S4, S8 and S12 are safe: both images set
  `MMASK = 0xe0b003`, which holds bit 21, at start-up (DT2 1.17 `0x1c0f85`, DN2 1.12 `0x1c0ecf`; PRM, "Interrupt Mask Mode").

## Block routines

A block routine processes one block of `DK_BLOCK` (32) samples and uses the stock / selcc C convention, so assembly modules
and `selcc`-compiled C call it the same way. `contract/call.inc` has the macros and the full contract; the points that matter:

- Arguments R4, R8, R12; no result. Normal-word DM addresses (a C caller passes them as `int`; selcc's byte-address pointers do
  not match). The caller sets up M5 = 0, M6 = 1, M7 = -1, M14 = 1 as the module contract already guarantees.
- The register classes of a module are in [REGISTERS.md](REGISTERS.md). A caller of a block routine assumes R0, R1, R2, R4, R8,
  R12, I4, I12, MR and ASTAT are clobbered. R3, R5-R7, R9-R11, R13-R15, I0-I3, I5, M1-M3 and B3 are kept. I6 and I7 are
  restored by the routine's `RFRAME`.
- Stack: `DK_CALL(fn, return_label)` (`CJUMP` plus two pushes) builds the frame, `DK_ENTER(N)` reserves N save slots at `[I6 - 2]` downward, and
  `DK_LEAVE` returns and runs `RFRAME`.
- Every call supplies a continuation label unique within the assembled object, including repeated calls to the same routine.
  The macro defines that label and pushes its relocated address minus one through an immediate Type16a store.
  The former one-argument form is unsupported; storing the PC UREG produced an invalid manual return frame.
- Cost of a call with S saved registers: 2 S + 7 instructions on top of the work.
- Symbols: `_dk_<name>` for assembly, `dk_<name>.` for selcc C. Include `call.inc` (from `dsp/contract/`) once, then the routine files.

`DK_CALL` uses the CJUMP ABI; the machine adapter enters a module with JUMP and a different return contract.
A module calling a block routine must preserve its adapter-return registers I12/I13 and restore its exact entry I7.
Entry I7 is an exclusive stack boundary: reserve space below it before constructing the CJUMP frame, so no store
overwrites the adapter's context. This does not define a general module-call API.

| File | Routine | Instructions per sample | Per call (32 samples, with `DK_CALL`) | Notes |
| --- | --- | --- | --- | --- |
| `filter/biquad.inc` | `_dk_biquad` | 5 | 203 | transposed direct form II; R12 = 7 words b0, b1, b2, a1, a2, s1, s2; in place allowed; reads only the input block |
| `filter/svf.inc` | `_dk_svf_bp` | 6 in the band loop (6 multiplies, 6 adds) | 252 | one TPT state-variable band, bandpass with unity peak gain, added into the output block; R4 = band record of 8 words (ic1, ic2, ka1, e1, a2d, ka2, a3d), R8 = args (input block, output block), R12 unused; the band loop `filter/rbank.inc` runs the same schedule two bands at a time |
| `filter/rbank.inc` | `_dk_rbank` | two bands in one instruction | 1,121 for 4 pairs | bank of bandpass bands summed, one channel in place; private entry (CALL), not the C convention: coefficient records of 40 bytes and state of 16 bytes for each pair, R8 = pairs, F9 = the level of the input (before the state, so a change of level or Q does not scale what rings); SIMD, the caller keeps S0 to S15; needs simd.inc; test `sdk/tests/dsp/rbank.rig.test.ts` |
| `filter/rbank_coefs.inc` | `_dk_rbank_coefs` | 2 bands | about 60 per pair | the bank's records from the frequencies and k, with ks = 1; private entry, SIMD |
| `filter/svf_level.inc` | `_dk_svf_level` | - | about 130 for 8 bands | the level of R8 equally spaced bands of one Q: k / S, for `_dk_rbank`; private entry |
| `delay/delay.inc` | `_dk_delay` | 4 | 175 | linearly interpolated delay, hardware circular ring; R12 = 4 words ring base, ring length L (>= 34), write offset w, delay d (float, 1 <= d <= L - 2); in place allowed; L1 and L2 are 0 on return |
| `filter/halfband.inc` | `_dk_halfband_down` | 20 per output (2 inputs) | 701 | 2x decimator, 23-tap half-band (Kaiser window), 64 inputs to 32 outputs; R12 = 2 words history ring base (32 words), offset (unchanged by a call); coefficient table 2 c_j in DM (`.SECTION/DM`); L1 is 0 on return |
| `dynamics/gain_ramp.inc` | `_dk_gain_ramp_stereo` | 7 | ceiling 254 including three argument loads | in-place gain ramp on two 32-float buffers; R12 = pair [start, step]; writes the reached gain back to pair[0] |
| `sample/float.inc` | `_dk_sample_linear` | path-dependent | ceiling 1,380 including three argument loads | bounded mono float32 view; split cursor, clamped linear interpolation, zero tail and completion |
| `sample/pcm16.inc` | `_dk_sample_pcm16_linear` | path-dependent | ceiling 2,148 including three argument loads | packed signed PCM16 view; same cursor, interpolation and completion |
| `sample/pcm16_stereo.inc` | `_dk_sample_pcm16_stereo_linear` | path-dependent | 1,625 in range, worst measured 5,152, bound 5,428 including three argument loads | two packed PCM16 planes, one shared cursor, separate 32-float outputs; one pass for both planes, hardware loop, block cut at the end or wrap frame |
| `sample/pcm16_stereo_fine.inc` | `_dk_sample_pcm16_stereo_fine` | about 83 in range | 2,670 in range, worst measured about 4,000 (a note's first block 3,430, about 5,000 worst; a loop with a fade about 6,230, first block 10,280), including three argument loads (it keeps S0 to S14 for the caller) | as the linear reader, with six frames at twice the rate and a half-band behind them; a note at its own pitch is read by the linear reader, bit for bit; R4 = the sample [left, right, frames], to which it cuts every bound; R12 = the six-word cursor and its state (`_dk_sample_pcm16_stereo_fine_reset` clears it); a loop may have its own first frame and an equal power fade; not re-entrant |

For the older block kernels, consult their headers and `tests/patchkit/test_dsp_kernels.py` for the distinction
between static instruction counts and measured counts. The sample reader's measured evidence is described below.

## Numerical sample reader

`sample/pcm16_stereo_fine.inc` is the finer reader for a sample machine: include `dsp/contract/call.inc`, `sample/pcm16.inc`,
`sample/pcm16_stereo.inc`, then it. Call it where you call the linear reader, with the sample's frame count as a third word behind its
bases and `DK_SAMPLE_FINE_STATE_WORDS` words behind the cursor, which `_dk_sample_pcm16_stereo_fine_reset` clears at note-on. Its header gives the rule between the two ways, what it reads at the edges and what aliasing remains.
Its two stages are `sample/sinc6_stream.inc` (6-point reads) and `filter/halfband_pair.inc` (a 2x decimator for two planes, int32 in,
float out); their tables come from `node tools/patchkit/reader-table.mjs` (`--report` prints the response). Both use SIMD
(`util/simd.inc`); `sample/sinc6_window.inc` copies out the frames that lie past a piece's ends, hold and loop applied, so that
the reads have one loop and the edge rules one place (512 bytes of data).
A loop's own first frame and fade are in `sample/loop_fade.inc` (which are in force), `loop_reads.inc` with `loop_reads_short.inc`
and `loop_reads_long.inc` (the reads), `loop_mix.inc` and `loop_curve.inc`. The frames of the loop and of the fade come from
`sample/loop_piece.inc`, the SHARC form of `<dk/sample/loop_piece.h>`; a peer-CPU voice reads and mixes the fade with `<dk/peer/loop_fade.h>`.

`sample/float.inc` provides numerical playback only: it does not load files, allocate sample memory or define a sample
resource ABI. Include `dsp/contract/call.inc` first. Pass normal-word DM addresses in R4 (source), R8 (32-float output) and
R12 (six integer state words): `start`, exclusive `end`, `index`, `fraction`, signed Q16.16 `rate`, `done`.
Initialize forward playback at `(start, 0)`, reverse at `(end - 1, 0)`, and clear `done`. A zero rate holds position.

The source, state, output and stack must not overlap. The source view is immutable and its entire interval must
be mapped/addressable; see the include for integer range and register preconditions. The reader interpolates
`a + fraction/65536 * (b - a)` with separate float32 rounding and clamps the neighbor to `end - 1`. An empty or
finished interval reads no source and writes silence. Completion is recorded even when it occurs on the final
sample of a block; subsequent calls stay silent until the caller resets the state. Only index, fraction and done
are written back. The cursor uses integer arithmetic, so large frame positions do not lose fractional precision.

The reference and tests are `tools/patchkit/dsp_sample_ref.py` and `tests/patchkit/test_dsp_sample_kernels.py`.
Tests compare against an independent combined-position oracle and watch for out-of-interval reads. The two-call
harness measured 557–2,231 instructions across its cases, below its 2,761-instruction ceiling. These are concrete-core
instruction counts, not hardware cycles or a speedup claim. This first implementation is sequential and has no
anti-alias filter or boundary fades; only the PCM16 readers have a loop option (bit 1 of cursor word 5, see
`sample/pcm16.inc`). Float32 input is a numerical view, not a decision to store
all transferred PCM as float32. Resource ownership and stereo playback remain separate work.


`sample/pcm16.inc` adds `_dk_sample_pcm16_linear` (`dk_sample_pcm16_linear.` for C).
Include `dsp/contract/call.inc`, then `dsp/sample/float.inc` for its shared cursor macro, then
`dsp/sample/pcm16.inc`. It uses the same six integer state words and calling
convention. R4 addresses immutable packed normal-word DM: frame `i` is in
`base + floor(i/2)`, with even frames in the low 16 bits and odd frames in the
high 16 bits. Little-endian transport bytes store each frame's low byte first.
The backing storage has `ceil(total_frames/2)` full words; an odd frame count
still requires the final word's unused high half. Odd starts and ends need only
the containing words; the unused halves are ignored.

The selected half is sign-extended and normalized exactly as `int16/32768` in
float32, then interpolated in the same operation order as the float reader.
The neighbor clamps to `end - 1`; no containing word beyond the view is read.
Empty, completed and out-of-bounds cursors read no source and emit silence.
The caller handles resource readiness. The source base is a normal-word address,
without a firmware address, allocation policy or physical-memory mapping in this
contract. The numerical tests exercise packed transport bytes, signed extrema,
odd boundaries, extreme rates, repeated calls, preserved registers and stack
boundaries, guarded source reads and completion immediately after output 31.
The ceiling above counts instructions, not hardware cycles.

`sample/pcm16_stereo.inc` is a stand-alone kernel (it needs only `dsp/contract/call.inc`) for
two channel planes. R4 points to `[left_source, right_source]`, R8 to
`[left_output, right_output]`, and R12 to the same six-word cursor. Each output
contains 32 floats. Both channels share the cursor, which advances once. The result is bit-identical to running the mono reader once per
channel. Source pointers may be equal for mono-to-stereo playback: that case reads one plane and writes both outputs.
Output buffers must be separate; all other source, output, descriptor, cursor and stack
ranges must be disjoint and the sources/descriptors immutable during the call.
It computes the index, the neighbor index and the fraction once per frame for both planes and runs the
frames in a hardware loop without range checks. A bisection over the constant block rate finds the frame where the cursor
leaves `[start, end)`; the loop renders up to that frame, then the end rule (voice done, rest of the block zero) or the loop
rule (wrap once by the region length, see `sample/pcm16.inc`) runs and the next segment starts. The forward neighbor at end-1 is a conditional move, not a branch.
Each sample is one sign-extending short-word load (`SWSE`, byte address space, modifier M4 scaled by 2): once per block the
normal-word plane bases become byte addresses (a plane whose first frame is in the NW32 DDR alias `0x10000000` to `0x17ffffff` is read at `4 * word + 0x40000000`,
any other plane at `4 * word`, which holds for the L2 window and the L1 normal-word windows (`0x00090000` to `0x000e7fff`, data sheet tables 2 and 3), so DDR, L1 and L2 planes all work; the window at `0x04000000` is not mapped). The float arithmetic uses the multifunction
forms, and the stores and the M4 moves ride in compute instructions. A frame costs 19 instructions (14 mono-to-stereo, one plane read; 47 and 32 before
`SWSE`), a block that stays inside the region 747 (586) including the call, each crossing about 130 more.
M4 is clobbered (a caller-saved register of `call.inc`).
The routine writes 20 save slots (word slots 2 to 21 below entry I6, no nested call). The adapters give a
byte-alias I6 (a word is 4 bytes); a normal-word I6 is not supported (finding 111). The calling convention
and the mono reader's numerical bounds still apply. This is not a stereo machine-output ABI. Assembled coverage is
in `tests/patchkit/test_dsp_sample_stereo_kernels.py` (including the loop option and blocks that cross several times); actual memory ownership and
stereo routing through each device's stock processing remain adapter obligations.

## Block gain ramp and stock level

The sample kernels apply no gain and no fades. `dynamics/gain_ramp.inc` provides `_dk_gain_ramp_stereo` (`dk_gain_ramp_stereo.` for C)
for that: R4 and R8 address the left and right buffers (32 floats each), R12 addresses the pair `[start, step]`. Each
sample of both buffers is multiplied by a running gain that starts at `start` and decreases by `step` after every sample.
Step 0 is a constant gain; `start` to 0 is an end fade. The routine writes the gain it reached (`start - 32 * step`) back
to `pair[0]`, so the next block can continue the ramp. It does not clamp; the caller chooses the step. It needs only
`dsp/contract/call.inc`. `sample/float.inc` defines `DK_SAMPLE_STOCK_GAIN` (float32 bits of 0.4045, the DC gain of the stock one-shot
interpolator, -7.86 dB); use it as `start` to match the stock level.

## Raw packed PCM16 fetch

`sample/pcm16_fetch.inc` exposes only a caller-owned raw-word primitive. It reads
`BASE+floor(INDEX_A/2)` then `BASE+floor(INDEX_B/2)` as two full NW32 words, without
selecting halves or converting/interpolating samples. Raw normal-word addressing
is the SHARC backend implementation behind this SDK primitive; it adds no resource,
output-pointer or transport ABI.

The caller validates nonnegative frame indices, bounds and any clamped neighbor.
Both containing-word addresses must be valid and nonwrapping within one address
space; even an odd terminal frame needs its full containing word addressable.
Use SISD with PEYEN clear and a caller-owned linear DAG (L register zero). All
Dreg operands are distinct except that the two input indices may name the same
register. BASE/indices are preserved; outputs, address scratch, DAG and integer
condition flags are clobbered. An include guard permits repeated inclusion and
expansion, with no labels, storage or memory writes.

For example, after validating R7 and clamping its neighbor into R12, with R4
holding the source base and protection already held:

```asm
#include "dsp/sample/pcm16_fetch.inc"
DK_SAMPLE_PCM16_FETCH_WORDS(R4, R7, R12, R8, R0, R1, I4);
// R8/R0 now hold the two raw packed words; keep/copy them before clobbering.
```

The caller must own/protect both containing words throughout both reads. The
macro provides no validation, locking, atomicity, admission, allocation, lifetime
or cache policy. It is eight instructions, not a cycle/performance claim; immediate
DAG write/use is hardware-interlocked (public SHARC+ PRM Rev 1.5, printed4-63/64),
so hardware stalls are separate from model instruction counts. This qualifies the
general DAG scheduling advice above without inserting NOPs into the primitive.

The [private frame-fetch proof](../../docs/findings/99-stereo-frame-fetch-exclusion.md)
uses two expansions inside one admitted masked fetch for both stereo planes, then
releases backing and computes from private copies. Its exclusion and callback
storage ownership policy remain private experimental obligations. Existing mono
and stereo block kernels are unchanged.

## Sample-bank lifecycle

`sample/bank.inc` supplies small inline lifecycle operations with no storage,
labels or externs. Every state address, state offset, R/I register and branch
target is a caller operand; the caller retains control-flow order. Its include
guard permits multiple consumers in one translation unit. It defines no sample
capacity, backing layout, allocation, firmware address or transfer protocol.
The numerical sample readers and their six-word public state remain unchanged.

| Operation (`DK_SAMPLE_BANK_` prefix) | Effect | Instructions |
| --- | --- | --- |
| `LOCK`, `UNLOCK` | Save exact MODE1, clear IRPTEN, restore exact MODE1; two conservative NOPs after each change | 4, 3 |
| `CHECK_ADMISSION` | Reject closed admission; fault on negative or saturated reader count | 12 |
| `CHECK_EPOCH` | Reject zero or mismatched cached generation | 6 |
| `LATCH_EPOCH` | Require READY exactly one and nonzero generation; store a fresh voice's generation | 8 |
| `ACQUIRE` | Increment a validated reader count | 3 |
| `RELEASE` | Decrement a positive count, or branch to caller's fault handler | 6 |
| `FAIL_CLOSED`, `POISON_COUNT` | Set sticky fault/closed, clear open/READY; prevent a corrupt release from claiming drain | 6, 2 |
| `CLOSE` | Clear open/READY, set closed | 5 |
| `CHECK_DRAIN` | Branch if any reader remains or a fault is recorded | 4 |
| `PUBLISH` | Set open/READY after caller's generation initialization | 3 |

Every check and update requires the caller's local interrupt mask held. Keep
admission check, epoch check/latch and acquire in one short masked scope. Restore
incoming MODE1 on every success, denied and fault branch; no backing read is
allowed before acquire. Acquire protects immutable backing
until a separately masked release after the final possible read. A failed release
must fail closed and poison the count; faults never authorize backing reuse.
CLOSE followed by a successful exact drain permits the serialized producer to
reuse backing. Initialize the next generation, including its closed flag, before
publication, with closed initialized to zero only for that successor, fault zero
and a nonzero token. The caller validates the successor and never reopens a
retired generation. PUBLISH itself does not reset closed or erase faults.
CHECK_ADMISSION does not read the sticky fault: callers must maintain the
invariant that any fault implies closed is nonzero and open/READY are zero.

Only a fresh note may latch the current nonzero generation. Cached voices compare
their saved generation and cannot adopt a replacement. Token succession,
operation validation, stop-old-notes policy and the source snapshot lifetime are
runtime responsibilities. The existing runtime `sample_job::Job` retains its
source through transfer completion and publishes descriptor READY last; these
macros do not change that ownership or the public float32 ABI.

All named R temporaries and arithmetic flags are clobbered; state I registers are
read only and must already satisfy DAG latency. Distinct register operands are
required within each macro, counting R/F aliases as the same register. Control
words and cached epoch storage must not overlap one another or backing/output.
The saved MODE1 register must stay live, distinct
from every register mutated throughout the masked region, and readable in the
incoming selected register bank: do not switch banks inside that scope. LOCK and
UNLOCK change no arithmetic flags. See the include header for exact operands and
preconditions; caller supplies each trailing semicolon and branch label.

The contract assumes one core, maskable participants and one serialized producer.
Local IRPTEN masking establishes neither universal firmware/NMI exclusion nor
hardware memory ownership, cache coherence or a production allocator. The counts
above describe instructions, not hardware cycles. The standalone assembled fixture
in `tests/patchkit/test_dsp_sample_bank.py` shows complete admission, denied,
fault, release and producer paths with two independently bound banks.
