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

- A place that runs card code on the SHARC once when the filter service loads and before it unloads. A master-effect row did it here. The
  `core/dsp-link` windows cannot: they write inside our own areas only. The four DSP slots of `core/dsp-link` belong to the machines and effect
  services, so the filters service needs one of them to call it. **[O]**
- Take back first, wait one block, then free the handler. Each entry is one aligned 32-bit write, and either value is valid code, so an interrupt or
  a block between the two writes is harmless if the process handler checks its own state.
- The ColdFire side (list, name, knobs, the loader's bound of 7) is patched from the card, as the draft says.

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
