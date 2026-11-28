# WAVE

jrs/wave: a wavetable synth for the Digitakt II, loaded at run time. One voice reads two wavetables, A and B, of up to 64 frames of 2048
samples, and blends them. The tables are entries of the module's sample pool, so any sample of the +Drive can be a table. The track's own
filter, amp, LFOs and effects shape the voice as they shape a sample.

| Knob | Parameter | Word | Range and default | Meaning |
| --- | --- | --- | --- | --- |
| A | TUNE | (stock) | the stock tune | folded into the voice's pitch by the adapter; shown at rest, not editable from these pages (see "TUNE") |
| B | POS A | 0 | 0 to 127, default 0 | reader A's frame, over the frames of table A; frames between two positions are mixed |
| C | POS B | 1 | 0 to 127, default 0 | reader B's frame, over the frames of table B |
| D | TBL | 5 | 1 to 8, default 1 | the table pair: tables nA and nB; p-lockable, latched at the note; a click opens the TBL list |
| E | BLND | 2 | 0 to 127, default 0 | the mix of reader A (0) and reader B (127) |
| F | WARP | 3 | -64 to +63, default 0 | bends the phase of both readers: above 0 the wave is pushed to the edges of the cycle, below 0 to its middle |
| G | DET | 4 | -64 to +63, default 0 | detunes reader B against reader A, by 1200 v\|v\| / 3969 cents: fine around 0, 302 cents at 32, an octave at 63 |
| H | LEV | (stock) | the track level | drawn like stock (the TBL word on knob 7 fixes the track's level) |

POS A, POS B, BLND, WARP and DET are plain parameter words: a p-lock holds them (see "What the upstream SDK does not allow" for the
LFOs). Every one of them ramps inside the 32-sample block, and a reader moves at most one frame a block, so a jump (a trigless lock, a
fast turn) glides: a POS jump over the whole table takes 43 ms, the others 0.67 ms. A new note starts on its values. Without table B,
reader B reads table A: POS A and POS B are then two positions in one table.

A voice does not end by itself: the track's amp envelope closes it, as for the upstream synth machines, and it keeps its place in the
DSP's block from the track's first note on (see "Checks" for the cost). A pair without a usable table A is silent and the voice ends.

Page 1 is the stock SRC page with the module's glyphs over it (the TUNE box, the TBL box with the pair number, the signed values of WARP
and DET under F and G, LEV). Page 2 shows the frame reader A plays, the frame reader B plays and their mix as the DSP forms it (BLND
and WARP applied), and holds the table tools' values:

| Knob | Page 2 | |
| --- | --- | --- |
| A | SEED | 0000 to 9999, the seed of GEN; FUNC + turn steps by 100 (page-local) |
| B, C | POS A, POS B | the parameters, with their values in the top row |
| D | TBL | the parameter; a click opens the TBL list |
| E, F | BLND, WARP | the parameters |
| G | mode | the conversion of CONVERT: FRMS, PTCH, SPEC (page-local) |
| H | frames | the frame count of GEN and CONVERT: 8, 16, 32, 64 (page-local) |

## Tables

A table is a mono sample of the +Drive in a pool entry. The pool has 16 entries, eight pairs: entry 2 (n - 1) is table nA, the next one
table nB. Two kinds of sample play:

- **A table with mips**, what GEN and CONVERT write: n frames (1 to 64), each in 11 band-limited copies. Level k keeps the harmonics 1 to
  1024 >> k, in frames of 2048 samples up to level 4 and of 32768 >> k samples above (16 samples for every harmonic pair). All frames of
  level 0 come first, so the file starts with a standard wavetable of n frames of 2048 samples; the levels 1 to 10 follow. A frame takes
  12,256 samples with its levels: a 64-frame table is 1.5 MB. The reader picks the level whose top harmonic stays below half the sample
  rate at the note's pitch (times DET, times the steepest slope of WARP), so the voice does not alias: at note 108 the harmonics that
  would fold back are more than 60 dB under the fundamental (`tests/rig/wave.toml`).
- **A raw table**: any other sample, read as frames of 2048 samples from its start (a standard wavetable file as it is; 64 frames at most,
  a sample shorter than 2048 samples is no table). It has no mips: it plays right for the lowest notes and aliases above them. CONVERT in
  mode FRMS gives it its mips.

The file is `WAVE/<name>` on the +Drive, written through the SDK's file calls (`dk_files_create` on the samples root, which needs
`core/plusdrive-write` in the image; without it the tools show NO +DRIVE WRITE and raw tables still play). The build runs once, on the
runtime's I/O task, never in the audio path; the DSP only reads.

### The table tools

The TBL list (a click on D, on either page) shows the 16 tables as 1A, 1B, 2A .. 8B with their names and frame counts (`64`, or `16R` for
a raw table, `SMP` for a sample too short to be one):

| Keys | |
| --- | --- |
| UP, DOWN | move the outline; the list opens on the track's pair, marked with `>` |
| YES | TBL becomes the outlined table's pair |
| NO | leaves, nothing changes |
| FUNC + YES | the +Drive browser for the outlined table (the SDK picker): YES on a file loads it into that entry |
| RIGHT | the tools for the outlined table: GEN, CONVERT, CLEAR |

- **GEN** writes a random table of the page's frame count from the page's seed: four random harmonic spectra (a tilt, a harmonic limit,
  all, odd or even-heavy harmonics, two formants) morphed smoothly from frame to frame, every frame normalised, at most 256 harmonics.
  The same seed and frame count give the same table, bit for bit. The file is `WAVE/GEN-<seed>-<frames>`.
- **CONVERT** turns the sample in the outlined entry into a table of the page's frame count, in the page's mode, and loads it in its
  place. The file is `WAVE/<name>-F<frames>`, `-P` or `-S`.
  - FRMS: frames of 2048 samples as they are, for a standard wavetable file: whole frames spread evenly over the file (all of them when
    the file has no more than the frame count), at 7/8 of the file's level (the lower levels of a full-scale frame overshoot it).
  - PTCH: at each position the pitch is found (first on every fourth sample of 4096, then on two periods at the full rate;
    periods of 32 to 1024 samples: 47 Hz to 1.5 kHz), one cycle is cut at a rising zero crossing, resampled to 2048 samples and closed;
    every frame is normalised. A position without a clear pitch takes the period of the one before.
  - SPEC: at each position the magnitudes of a 2048-point spectrum (Hann window) become the harmonics 1 to 1023 of the frame, with fixed
    phases; every frame is normalised. The table plays the sample's spectrum, moved to the note.
- **CLEAR** empties the entry.

A table is always a file: GEN and CONVERT save as they build, so there is no separate SAVE, and a project finds its tables again (the pool
list is kept in the module's settings, as the SDK picker keeps it). While a table is built, page 2 shows a progress bar. GEN takes a
few seconds; CONVERT about 1.4 s a frame in the emulator (22 s for 16 frames, a minute and a half for 64), nearly all of it the read of
the sample ("What the upstream SDK does not allow").

## Envelope

Branch `jrs/wave-env` only; not in the upstream build. H on page 2 switches the page between the tables and the machine's own envelope
(the Digitakt II takes two canvas pages for a machine, a third makes the load fail, so the envelope has no page of its own; on this branch
page 2 gives up its POS A, POS B, BLND and WARP knobs for it: A SEED, F mode, G frames in the table view).

| Knob | Envelope view | |
| --- | --- | --- |
| A, B, E | ATK, DEC, REL | 0 to 127: the level moves towards its goal by 2^(-v / 9.5) of the distance a block: 0.67 ms at 0, 7 s at 127 |
| C | SUS | 0 to 127: the level the decay ends on while the note is held |
| F | AMT | -64 to +63: how far the envelope moves the destination, the whole range at the ends |
| G | DEST | OFF, POSA, POSB, BLND, WARP |

The DSP runs it once a block (`_wave_env`, `src/dsp/wave.s`): up to 1 in ATK, down to SUS in DEC, down to 0 in REL once the gate is off,
and AMT times the level is added to the destination's target before the block's ramps, so it glides like any other move. It reads the
track's six words from `_dk_page_word` (core/dsp-link, written by `dk_dsp_link_page_word_set` in this device-test build). The page keeps the words per track in the module's settings (`src/wave_env.c`), and
`publish` there sends each change; core/dsp-link puts the track's eight words into the frame tail while no transfer runs (three times, a
few blocks). Without core/dsp-link the words stay 0 and the envelope is off. `tests/motion.rig.test.ts` plays the envelope by writing the words on the
rig; `tests/wave-env.device.test.ts` turns the view's knobs on the emulator.

## The second note (PARA)

`_wave_note2` (`src/dsp/wave.s`) adds a second oscillator to a block of a voice: its own pitch, gain and POS offsets, the voice's tables,
BLND, WARP and DET. The interface is at the routine. In this device-test build render offers it (`DK_PARA_OFFER`,
sdk/dsp/contract/dk_para.inc) and core/voice-pool calls it for a slot that carries a second note (SETTINGS > DIGIKIT > PARA).
`tests/motion.rig.test.ts` plays it.

## TUNE

The DSP reads `dk_voice_in.pitch`, which holds the note and the track's stock TUNE. The upstream SDK has no way for a canvas page to put
the stock TUNE on an encoder, so knob A of page 1 shows the TUNE glyph at its rest value (0) and a turn of A does nothing. The pitch
still follows the track's TUNE wherever it is set: a p-lock of TUNE, or the stock page where the device has one. The proposal that
closes this is `dk_page_bind_stock` (branch `jrs/sdk-param-step-tempo`,
[docs/plans/machine-param-step-and-tempo.md](https://github.com/ElekLabs/digikit/blob/jrs/sdk-param-step-tempo/docs/plans/machine-param-step-and-tempo.md)).

## What the upstream SDK does not allow

- **An envelope of its own, live.** A machine has six parameter words on the Digitakt II and WAVE uses them all; a page-local control
  stays in the ColdFire, because no call passes a value of a page to the machine's DSP. This branch has the envelope on both sides
  (see "Envelope") without the call between them. The proposal is a block of page words per track that the DSP reads:
  [docs/plans/machine-page-words.md](../../../../docs/plans/machine-page-words.md).
- **The track's LFOs on the words.** On the Digitakt II 1.17 the MOD page's DEST list of a track with a module machine offers Sample
  Slot, Sample Bank and Tune in its SRC group, not the machine's words, and the DEST CC snaps to the same three (seen in the emulator,
  with and without the canvas pages). So an LFO reaches the pitch (TUNE) but not POS A, POS B, BLND, WARP or DET; a p-lock does.
- **Table B as a second knob.** For the same reason TBL picks a pair, and the list loads a file into its A or its B.
- **Reading a pool sample from the ColdFire.** CONVERT reads the sample through `dk_sample_pool_peaks_window`, 128 one-frame columns a
  call (a column of one frame holds min(0, v) and max(0, v), whose sum is the sample). It is exact for a mono sample, a rough mix for
  a stereo one, and slow (a call is a round trip to the loader worker). The proposal `dk_sample_pool_read` is in the same plan.
- **TRIG preview** in the list and the browser: the SDK has no call that auditions a sample.

## Table start

Upstream, on the Digitakt II 1.17, the record of a pool entry gave a plane base 1024 bytes (512 samples) past the first sample of the
PCM, and `_wave_shape` looked for the file header 1088 bytes before the base to move the table start. The cause is in the pool adapter:
the stock packet pointers lie 0x400 bytes before the pool offset (finding 81), and `sp_geometry` left that out, for mono and stereo. In
this device-test build core/sample-pool takes the lead, the base is the first sample, and `_wave_shape` uses it as it is (the header
search is gone: it read 1088 bytes before a right base, which for the first block of the pool lies outside it).

## Checks

- `mise run module:check -- jrs/wave`: conformance on the rig, the DSP cost (`[uses.dt2]`) and the device test.
- `pnpm nx:pilot run jrs/wave:test-dsp`: `tests/rig/wave.toml` (pitch within a cent from note 33 to 96, the level of the table, no alias at
  notes 108 and 120, POS, BLND, DET, WARP, the pair's table B, the end of a voice without a table, the cost of a block) and
  `tests/motion.rig.test.ts` (jumps and stepped sweeps of every parameter without a click, the second note).
- `pnpm nx:pilot run jrs/wave:test-host`: `tests/wt.test.ts` builds `tests/wt-host.c` with the table builder: the FFT round trip, the
  band limit of every level, GEN's reproducibility and smoothness, and the three conversions.
- `pnpm nx:pilot run jrs/wave:test-device`: `tests/wave.device.test.ts` on the DT2 1.17 emulator with the `device` patch set (it has
  `core/plusdrive-write`), about 20 minutes: the pages and the list, a raw table, CONVERT in the three modes and GEN through the +Drive
  (GEN again from the same seed sounds the same, another seed differs), TBL from the list, a knob sweep and a p-lock at the DSP, the MOD
  page's DEST list, and the DSP's cycles. The frames and the captures go to `out/runs/wave/`.

Cost of a block on the rig (instructions, without the adapter's part of the call, about 1,030): one reader 1,770, both readers 2,940,
the second note 1,720 with one reader. In the emulator the DSP's block grows by 970 cycles for the first voice with one reader, by 2,040
with both, and by 58,070 for 16 voices with both (3,630 each; a stock sample voice costs about 6.9k in the same measure), 40 % of the
block with what the stock engine does besides. The emulator counts instructions, not the stalls of the hardware. The table for the rig
cases is written by `tests/wt-host.c` (`uv run python -m tools.devtools.rig_refs modules/machine/jrs/wave`).
