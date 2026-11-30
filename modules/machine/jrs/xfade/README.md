# XFADE

jrs/xfade: a stereo sample player for the Digitakt II, loaded at run time. It is a fork of digikit's SHOT machine (same pool, picker, pages
and reader) with two additions: a crossfade at the loop point, and a time stretch.

| Knob | Parameter | Word | Range and default | Meaning |
| --- | --- | --- | --- | --- |
| A | TUNE | (stock) | the stock tune | folded into the voice's pitch by the adapter; the DSP reads only the pitch (see "TUNE") |
| B | PLAY | 0 | REV, REV.L, FWD.L, FWD; default FWD | the stock PLAY glyph and order, clamped at both ends; .L loops STRT to STRT + LEN |
| C | XFD | 1 | 0 to 127, default 0 | crossfade at the loop point, 0 to half the loop (FWD.L and REV.L) |
| D | SAMP | (stock) | the stock sample slot | the stock ONESHOT SAMP: list, preview, +Drive, quick assign, p-locks, LFO (see "SAMP") |
| E | STRT | 2 | 0 to 127, default 0 | first frame and loop start, spread over the whole sample |
| F | LEN | 3 | 0 to 127, default 127 | the end is STRT + LEN, clamped to the sample's end (as stock); a turn applies at the loop point |
| G | SPEED | 4 | -64 to +63, default 0 | 0: no time stretch; v: the sample's time at 2^(v / 32) (0.25 to 3.9), the pitch kept |
| H | LEV | (stock) | the track level | the stock LEV |

Page 1 is the stock SRC page with the module's glyphs over it (PLAY icon, SPEED's signed value under G; TUNE, SAMP and LEV are stock). Page 2
shows the waveform with the dotted START and END markers and the inverted playhead, the mini TUNE, PLAY, XFD and SAMP on top, and STRT,
LEN, SPEED, ZOOM (H, a page-local control) and a mini LEV at the bottom.

## TUNE

The DSP reads `dk_voice_in.pitch`, which holds the note and the stock tune of knob A. Both canvas pages bind A to the stock TUNE with
`dk_page_bind_stock` (runtime 0.13.4, a local SDK addition, `src/stock_tune.h`): A turns like the stock TUNE (FUNC snaps octaves, p-locks),
page 1 shows the stock TUNE widget and page 2 the value in semitones. For an SDK without the binding, drop `src/stock_tune.h`: A then shows
the stock TUNE glyph at its rest value and does nothing, and the pitch follows the note only.

## Crossfade

The loop is [START, END) with END = STRT + LEN. In FWD.L, over the last X frames before END, the X frames before START fade in linearly
(out = A + g (B - A), g rising 0 to 1), so the jump from END to START joins that audio to itself (SFZ `loop_crossfade`). X = round(XFD *
(END - START) / 254). With fewer than X frames before START (STRT near 0), the loop's own head [START, START + X) fades in instead and
the wrap re-enters at START + X, so every wrap is faded and the loop after the first pass is X - START frames shorter; X is then at most
a third of END, which keeps the fade at most half the loop that plays. REV.L does the same at START with the frames after END (the top
of the loop, and at most a third of the frames above START, when the end is near the sample's end). The first pass keeps its attack. FWD
and REV play as in SHOT, and with XFD 0 both loops are SHOT's bit for bit, over the whole sample too (rig cases).

As in stock, a turn of STRT or LEN does not move the loop under the playhead: the playhead carries on and the change applies at the loop
point. FWD.L and REV.L latch per loop cycle (from the note's start, or a wrap, to the next wrap): the end (START in REV.L) and X when the
cycle starts, the loop start the playhead jumps to (END in REV.L) when the block first reaches the fade zone. So the crossfade always reads
one region and the wrap joins it without a click, also while STRT moves the end. A playhead outside the new loop carries on into it.

## Time stretch

SPEED 0 is the plain reader above, bit for bit: the note and TUNE change speed and pitch together. Any other SPEED is a two-grain
overlap-add with a similarity search (WSOLA-lite), grown from capicola's Granule (github.com/heavylight-industries/capicola, `lib/Granule.h`,
AGPL-3.0, by heavylight industries): a grid cursor runs at the sample's speed times 2^(SPEED / 32) and is the time; a read head runs at
the pitched rate. When the head is more than 512 frames off the grid, out of the region, or within a splice's reach of the bound it runs
to (checked at each block's first sample), a new head starts near the grid and the two crossfade over 1024 samples with a raised cosine
(Hann grains of 2048 samples, 43 ms). The new head's start is the best of 17 candidates 8 frames apart around the grid: the one whose
source correlates best with what the old head plays next (16 points 8 frames apart, the left plane), so the grains overlap in phase.
SPEED and TUNE are independent. Loops: the grid wraps; a head past the loop's end reads on into the audio there while it fades out, so
every wrap is a splice. One-shots end when the grid leaves the region; the last grains hold the sample's end. XFD does not apply while
stretching; STRT, LEN and PLAY are live (a grid outside a new region moves into it, the head follows with a splice), and a p-lock of SPEED
from 0 starts the stretch at the cursor.

Measured on the rig's model (`tests/xfade_model.py`, sines, before the one-shot's end): no sample step above the plain sine's (no clicks);
the worst level dip at a splice is 0.6 dB (the search keeps the grains in phase; without it a splice dips 6 to 9.5 dB). Cost per block
(rig instructions): the plain reader 2490, a stretch block 3600, a block that searches and splices at most 7760. A SPEED p-locked
back to 0 during a splice drops the fading-in grain at once (not measured for a click).

## SAMP

Knob D is the track's stock SAMP, as on the stock ONESHOT machine (manual 9.7, 9.7.1, 13.6.1): both canvas pages bind it with
`dk_page_bind_stock(page, DK_PAGE_STOCK_SAMPLE, 3)` (`src/stock_sample.h`, a device-test SDK addition), so the firmware's
`SourcePageView` runs its own flow: a turn of D opens the project's sample list and scrolls it, the track's TRIG previews the outlined
sample, YES selects, NO leaves, FUNC + YES goes to the +Drive (quick assign: preview, YES loads to the track and the pool). SAMP takes
p-locks and the LFO's Sample Slot like stock. The DSP's note-on reads the track's slot from the frame copy (knob 3, `& 0x3ff`) and plays
it from the stock DSP slot table (`src/dsp/stock_sample.inc`; core/dyndsp exports the table and its pool base). SAMP OFF is silent (it
falls back to the module pool's entry 0, which only the DSP rig fills). The module pool, list and picker of the upstream build are gone;
page 2 draws the stock slot's waveform from `dk_sample_stock_peaks` (a device-test import: core/sample-pool reads the file the slot's key
names in the background, `src/stock_view.c`; a zoom stretches that overview), with the markers and the playhead (the DSP stores it as a
Q24 fraction of the sample).

## PARA (device-test build)

With core/voice-pool's PARA on the track, a note over the track's voices joins one of them as a second note: `_xfade_note2` (the entry
the render offers with `DK_PARA_OFFER`, `sdk/dsp/contract/dk_para.inc`) runs `_xfade_render` once more on a second playhead of the voice,
with the note's pitch and the voice's parameter words (the same sample, PLAY, STRT, LEN, XFD loop and SPEED stretch), and adds it to the
voice's block before the filter. The voice's level follows the first note's velocity on the stock curve (40 dB over 1 to 127), so the
second note plays at 10^((v2 - v1) / 63) of it (at most 24 dB above). A new second note ramps in over a block; the one it replaces ramps out
in the same block (two playheads per voice), and the last block of a note ramps it out. A first note that ends (FWD, REV) keeps the voice
while its second note sounds. The voice state is three playheads (960 bytes); a note-on clears only the first.

## Playhead and the upstream SDK

The page-2 playhead uses the track word, a local SDK addition (`dk_dsp_link_track_word`, `DK_TRACK_WORD_STORE`). It sits in its own
files: `src/playhead.c`, `src/playhead.h` and `src/dsp/playhead.inc`. For an SDK without it, drop `src/playhead.c` from module.toml,
delete `src/playhead.h` (pages.c and module.c test for it with `__has_include`) and empty `src/dsp/playhead.inc`: the module builds and
plays without a playhead.

## Checks

- `mise run module:check -- jrs/xfade`: conformance on the rig, the DSP cost (`[uses.dt2]`) and the device tests.
- `pnpm nx:pilot run jrs/xfade:test-dsp`: `tests/rig/xfade.toml`. SPEED 0 equals SHOT's loop table bit for bit; the crossfade and stretch
  cases match `tests/xfade_model.py` within 1e-6 (STRT turned both ways mid-note in FWD.L and REV.L with XFD 64, STRT 0 with XFD 64 and
  127, and the stretch at half, double and quarter speed, an octave up, in REV, REV.L and FWD.L: the tables are continuous, the largest
  step at most 1.5 times the steady sine's, which `rig_refs_gen.py` asserts; pitch kept within 5 to 10 cents, the length 1 / rate).
  Tables: `uv run python -m tools.devtools.rig_refs modules/machine/jrs/xfade`.
- `pnpm nx:pilot run jrs/xfade:test-device`: the playhead on page 2 (`tests/playhead.device.test.ts`), and
  the stock SAMP (`tests/samp-list.device.test.ts`: the same keys on XFADE and on a stock ONESHOT track give the same screens and slot,
  quick assign, preview, a p-locked slot), page 2's waveform against ONESHOT's on the same slot (`tests/waveform.device.test.ts`) and
  pattern changes to another kit, DIRECT JUMP, STOP / PLAY and fast picks against a stock ONESHOT track (`tests/xfade-jump.device.test.ts`).
