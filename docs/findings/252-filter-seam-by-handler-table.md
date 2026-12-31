# A filter module without a flash: the stock handler tables are data

DT2 OS 1.17 and DN2 OS 1.12, emulator. Question: the filter design draft says a filter module needs a flash, because no flashed hook covers the
stock filter's two dispatches on the SHARC. DSP code of ours from the card already runs there, so it can write memory itself. Marks: **[V]** a
second agent checked it against image bytes, **[D]** read or measured once here, **[O]** open, **[C]** corrects an earlier claim. Nothing here is
**[V]**. No device was used.

## Result

No flash is needed for the seam on DT2 or DN2, and no code is patched. Both dispatches jump through a table of handler addresses in DATA memory.
Card code on the SHARC writes entry 0 of both tables, and puts the stock value back.

## The tables **[D]**

| | DT2 1.17 | DN2 1.12 |
| --- | --- | --- |
| Type table (type to S), 8 words | 0x2567a0 | 0x25d728 |
| Its words, types 0 to 7 | 1 3 2 4 5 6 0 0 | 1 3 2 4 5 6 0 0 |
| Coefficient handlers, 7 words | 0x8055c858 | 0x8052dba4 |
| Process handlers, 7 words | 0x8055c874 | 0x8052dbc0 |
| Entry 0 (the skip target), coefficients / process | 0x1c69ed / 0x1c6eb7 | 0x1c927e / 0x1c98b9 |

- All of them are loader data of the boot stream: DT2 block 101 (handlers, DDR) and block 19 (type table, at the system alias 0x282567a0), DN2
  blocks 93 and 17. **[C]** [Finding 148](148-filter-machines.md) says the type table is not in the image and is filled at run time; the search
  missed the alias.
- Who fills them again: only the boot loader, at each start of the DSP. The one literal reference to the type table in the DSP program is the
  converter's read, and a query of the DSP database found no literal store to the handler tables. A project load or a change of filter does not
  write them; the converter only reads the type table, each frame.
- Types 6 and 7 give S = 0 (no filter). No stock sound has them: the loader bounds the type to 0..5. Stock dispatch bounds S below 7, so S = 0 is
  the only free value, and one handler serves every module filter. Which filter a track has must come from a row of our own.
- Types 16 to 31 of the design draft do not work this way: they read words of other structures, S is 7 or more, and both dispatches skip. Use type 6
  (word 8 and word 13 of the table are also 0: they belong to the machine table behind it).

## The dispatch

Coefficient stage: `compu(S, 7)`, `JUMP IF GE` over the stage, then `I12 = DM(table + S)`. Process stage: the same, with the process table
([finding 148](148-filter-machines.md), "DSP link"). Both reach entry 0 with S = 0, so data alone reaches both loops. A handler is entered by a
jump and leaves by a jump to the stock skip target. On DT2 the voice buffer is in I3 at the process handler, on DN2 in I5.

## The trial **[D]**

A test effect (one DSP object, loaded from the card through `core/dsp-link`, on the master route) passed the audio through and, on a command,
wrote the addresses of two stubs into the two entries 0, or the stock values. The coefficient stub counts and skips; the process stub halves the
voice's 32 samples, then skips. The effect's rows were driven with `dsp.patch`; the tables were written by the card code. A type that reaches the
DSP as S = 0 was made by setting type table word 1 to 0 and choosing LP4 on track 1 (the chooser lists stock types only). `dk:dev --test`, DSP
mode `sharc`, a fresh boot per case, a sine note on track 1, 96,000 samples, the same trigger frame.

| DT2 case | Against | Result |
| --- | --- | --- |
| Stubs installed, track 1 on Multi-Mode | stock | bit-equal; the stubs never ran |
| Stubs installed, then taken back, Multi-Mode | stock | bit-equal |
| Track 1 filter is ours, stubs installed | the same, not installed | halved: RMS 0.044185 to 0.022092, every sample within 2.4e-10 of half |
| Track 1 filter is ours, installed and taken back | not installed | bit-equal |

The two voices of track 1 had S = 0 and the other 30 had S = 1. Each stage ran 3,144 times, both voices counted.

| DN2 case | Against | Result |
| --- | --- | --- |
| Stubs installed, track 1 on Multi-Mode | stock | bit-equal; the stubs never ran |
| Stubs installed, then taken back, Multi-Mode | stock | bit-equal |
| Track 1 filter is ours, stubs installed | the same, not installed | halved: RMS 0.018908 to 0.009454, every sample within 2.4e-10 of half |
| Track 1 filter is ours, installed and taken back | not installed | bit-equal |

Each DN2 stage ran 1,570 times for the one note. The DN2 voice records were not read back.

A further DT2 case, with our filter set on a silent track 2 while track 1 played, did not apply the filter to track 2 (the panel script), so it
proves nothing; "other tracks" rests on the S read-back and the counters. **[O]** Also open: a stereo machine on DN2 (the right channel), and
a module filter on type 6 itself (no panel path sets it yet).

Cost: the halving stub is about 112 instructions for each voice and block on both devices (static count, 32-sample loop included, one counter; not profiled). The seam itself
adds none: the stock dispatch loads the same table word.

## Emulator

The generated core reads the table from guest memory, so it honours the change with no rebuild. The handler lies in the loaded area and runs in the
interpreter, as every module's DSP code does; stock speed does not change. A test of a filter needs DSP mode `sharc`; `link` runs no DSP code.

## Changing code instead: possible, not needed

- The dispatch code is in L1 block 3 (short words from 0x1c0000; [finding 06](06-sharc-engine-and-startup.md)), written by the boot loader. L1 has
  parity (ADSP-2156x hardware reference, "Parity Error Detection for L1 Accesses"), which a core write keeps. A data write reaches it through the
  byte alias of the same block (`packages/emulator/sharc-peer/src/dsp_patch.rs`: byte 0x28000000 + 2 * pc). **[D]**
- The instruction cache does not hold L1 code (SHARC+ PRM: cache stores only L2 and L3 based code and data). The instruction-conflict cache could,
  and would need `FLUSH CACHE`. **[D]**
- A 48-bit instruction is three 16-bit parcels, so one jump is not one write. It would have to be written at a point where no voice stage can run.
  **[O]**
- No stock run-time write into code memory is known: the DT2 DSP database has no store with a literal address in L1 block 3. Stores through
  computed pointers are not covered. **[O]**

## What the design needs on top of the seam

- A place that runs card code on the SHARC once when the filter service loads and before it unloads: see "Run once through a borrowed slot".
  No slot of its own and no flash.
- Take back first, wait one block, then free the handler. Each entry is one aligned 32-bit write, and either value is valid code, so an interrupt or
  a block between the two writes is harmless if the process handler checks its own state.
- The ColdFire side (list, name, knobs, the loader's bound of 7) is patched from the card, as the draft says.

## Run once through a borrowed slot **[D]**

The system package already writes the four DSP slot words over `core/dsp-link`. It can lend one to a service routine: write the routine's pc
into the slot, then write the former pc back. No service needs a slot of its own, and none needs the machines or effect service.

**Slot: `fx_send`.** Its stub is the first instruction of the master function and runs once in every block: 801 or 802 runs in as many frames during a note on both devices, and on DT2
205 runs in 205 frames before any note. `fx_entry` does the same. `fx_send` is the better one because only the send routes depend on it.
`voice_render` runs per voice and the block hook reads it too; `voice_unpack` is in the converter; neither was tried. The stubs belong to
`core/fx`, so the image must hold it.

**What the routine must do.** It is entered with M13 = 0 and I12 = its own pc; R0, M13 and I12 are saved by the stub, and the flags are dead.
It saves any other register it uses. It leaves in one of two ways:

- with a former occupant: `I12 = former; JUMP (M13, I12);`
- without one: restore M13 and I12 from `_fx_sv_m13` and `_fx_sv_i12`, then `JUMP _fxs_idle` (the stub's empty path).

The trial gave the former pc in word 4 of the slot block, which no stub reads. `_dl_slots`, `_fx_sv_m13`, `_fx_sv_i12` and `_fxs_idle` are
already DSP imports of `core/dyndsp`, so no image change is needed.

**Trial.** The routine writes (or takes back) entry 0 of both tables, counts, and leaves as above. `dsp.patch` wrote the slot between steps, in
place of the link write. The card had a sine machine and two master effects (the probe and a gain of 0.5). DT2 results, 96,000 samples each,
against a run with no slot write; the same held on `fx_send` and `fx_entry`:

| Case | Runs | Audio |
| --- | --- | --- |
| Install, 100 frames, removal, during a note | 3, then 6; tables written, then stock | bit-equal |
| Install, install, removal, removal | 12; tables stock | bit-equal |
| Routine never taken out (the ack that does not come) | every block | bit-equal |
| No former pc (empty path), against the slot at 0 for the same 2 frames | 3 | bit-equal |

A slot at 0 for 2 blocks changes 192 samples on `fx_entry`, so a routine that does not chain is audible.

DN2 gave the same on both slots: install and removal 2 then 5 runs with the tables written and put back, 11 runs for twice in a row, 801 runs
in 801 frames when left in, 2 runs on the empty path, and every capture bit-equal to its reference. A slot at 0 for 2 blocks changes 128 samples
on `fx_entry`. The count before any note was taken on DT2 only.

- It runs at least once, usually more than once (3 runs for a 2 frame wait), so it must be safe to repeat.
- A lost ack leaves it in the slot, where it runs each block and chains. The loader must then keep the service's code, not free it.
- The slot word cannot change under a stub: the link's own DSP code writes it at the end of the block handler, on the same core, after the
  master function, and each stub reads it once. **[D]** (read from the source)
- The two writes are two link transfers. The second cannot be sent before the first is acknowledged, a frame later, so the master function runs
  between them. **[O]** Not run through the real link: the trial did not use the ColdFire's write path or the installer.

**Cost and interface (not built).** The loader already sends slot words as a link sequence; a run-once step adds a header item, three word
writes and a wait. Estimate 300 to 600 bytes of ColdFire code in the system package (its text is 383 KB). **[O]** Owner: the DSP side of the
package loader, which alone writes slot words. A service declares only:

```toml
[[once]]
space = "dsp"
install = "_filters_on"
remove = "_filters_off"
```

The slot and the former-pc word stay private to the loader; an include of `sdk/dsp/contract` gives the routine's exit.

## Why #689 had a flash

Its three stubs (converter, coefficients, process) were added by commit 229098355a to `core/dsp-voice`, which patches the image. History holds no
other version. Its results are emulator runs (finding 159 of that branch), and the pull request lists the device check as still to do. So "it worked
without flashing" matches the emulator, where `dk:dev` boots a patched image and reloads the filter module live. **[D]**

## Only a device can show

- That the writes take effect as in the emulator (DDR data through the data cache of the same core; the emulator has no caches), and that card DSP
  code loads at all on a Digitone II, where `core/dsp-link` has only run in the emulator.
- The smallest check: load the test module, set one track to type 6, listen for half level; remove it and listen again; switch off and on. The
  change is in RAM only and no flash is written, so switching off removes it. Worst case: the DSP stops or plays noise until the power cycle. Turn
  the volume down, and do not leave the module selected for boot.

## Syntakt (read only)

The filter `FUN_400019d6` is called at 0x40000a94 in the second ColdFire's RAM, and our voice code from the card already runs in that interrupt
before the call ([finding 197](197-syntakt-peer-voice-pre-amp.md)). It could replace the `jsr` operand at 0x40000a96 there and put it back, then
push and invalidate both caches (`cpushl`, as `renderer.h` does): no flash. Not tried; digital voice lanes only. **[O]**

## The hardware check module **[D]**

`tests/fixtures/modules/filter-seam` (not product code) is a master effect for a real Digitakt II or Digitone II. With its knob at 50 or more it
installs the stubs for one block at a time: the effect writes the two handler words and the type table word of Lowpass 4 (S = 0) and puts its
undo routine into `fx_send`; the routine writes the stock words back in the next block and chains. So the words come back by themselves when the
knob goes to 0 or the module is unloaded. It writes nothing when the words are not the stock ones. Lowpass 4 stands for "our type": the debug
module's SETUP refuses types from 6 up, and a content module cannot call the firmware's setter.

Emulator, both devices, runtime of `lane/shot-loop` with SHOT loaded, installed and loaded with `mise run transfer`: a Lowpass 4 track with FREQ
open goes to half level (RMS 0.04418 to 0.02209 on DT2, 0.03012 to 0.01506 on DN2), knob 0 and unload bring it back, and on DT2 a Multi-Mode
track keeps its level. Stereo material on DN2 was not tried. Not run on a device.
