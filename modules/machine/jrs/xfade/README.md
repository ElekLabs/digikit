# XFADE

jrs/xfade: a stereo sample player for the Digitakt II, loaded at run time. It is a fork of digikit's SHOT machine (same pool, picker, pages
and reader) with two additions: a crossfade at the wrap of the forward loop, and a time stretch.

| Word | Parameter | Knob | Range and default | Meaning |
| --- | --- | --- | --- | --- |
| 0 | PLAY | B | 0 to 7, default 3 | 0 REV, 1 REV.L, 2 FWD.L, 3 FWD; .L loops STRT to STRT + LEN; 4 to 7 the same with STRETCH; a click on B toggles STRETCH (an S on the page) |
| 1 | XFD | C | 0 to 127, default 0 | loop crossfade, 0 to half the loop (FWD.L and REV.L) |
| 2 | STRT | E | 0 to 127, default 0 | first frame and loop start, spread over the whole sample |
| 3 | LEN | F | 0 to 127, default 127 | the end is STRT + LEN, clamped to the sample's end (as stock); LEN 0 plays nothing |
| 4 | SAMP | D | 0 to 15, default 0 | pool entry that plays, shown as A1 to A16; click to pick a file |
| 5 | TUNE | A | 40 to 88, default 64 | one semitone per unit, -24 to +24 semitones |

The SRC page follows the stock one-shot page (H shows the track level as a stock-looking LEV); the second page shows the waveform with
the STRT and end markers and a ZOOM on G, as in SHOT.

## Crossfade

The loop is [START, END) with END = STRT + LEN. In FWD.L, over the last X frames before END, the X frames before START fade in linearly
(out = A + g (B - A), g rising 0 to 1), so the jump from END to START joins that audio to itself (SFZ `loop_crossfade`). X = round(XFD *
(END - START) / 254). With fewer than X frames before START (STRT near 0), the loop's own head [START, START + X) fades in instead and
the wrap re-enters at START + X, so every wrap is faded and the loop after the first pass is X - START frames shorter; X is then at most
a third of END, which keeps the fade at most half the loop that plays. REV.L does the same at START with the frames after END (the top
of the loop, and at most a third of the frames above START, when the end is near the sample's end). The first pass keeps its attack. FWD
and REV play as in SHOT.

As in stock, a turn of STRT or LEN does not move the loop under the playhead: the playhead carries on and the change applies at the loop
point. FWD.L and REV.L latch per loop cycle (from the note's start, or a wrap, to the next wrap): the end (START in REV.L) and X when the
cycle starts, the loop start the playhead jumps to (END in REV.L) when the block first reaches the fade zone. So the crossfade always reads
one region and the wrap joins it without a click, also while STRT moves the end. A playhead outside the new loop carries on into it. Blocks
that do not reach the zone cost about the same as SHOT.

## Stretch

STRETCH off: TUNE and the note change speed and pitch together (pitching down slows the sample). STRETCH on: the sample keeps its own
speed and TUNE changes only the pitch. The reader follows capicola's Granule (github.com/heavylight-industries/capicola, `lib/Granule.h`,
AGPL-3.0, by heavylight industries): a grid cursor runs at the sample's speed, a read head at the pitched rate; when the head is more than
1024 frames off the grid a new head starts on the grid and fades in over 1024 samples with SmoothStep. Uniform frames stand in for
capicola's extrema keyframes, and there is no transient punch yet. Loops wrap every cursor; a one-shot ends when the grid reaches its end.
XFD does not apply while STRETCH is on. Stretch blocks cost more than plain ones (the rig's ceiling case covers them).

## Checks

- `mise run module:check -- jrs/xfade`: conformance on the rig and the DSP cost (`[uses.dt2]`).
- `pnpm nx:pilot run jrs/xfade:test-dsp`: `tests/rig/xfade.toml`. XFD 0 equals SHOT's loop table bit for bit; the crossfade and stretch cases match
  `tests/xfade_model.py` within 1e-6 (STRT turned both ways mid-note in FWD.L and REV.L with XFD 64, and STRT 0 with XFD 64 and 127 on a sine whose period divides no loop: the tables are continuous, the largest
  step at most 1.5 times the steady sine's, which `rig_refs_gen.py` asserts; stretch on a 300 Hz sine: speed kept, pitch at 600 and 150 Hz, splices, reverse, the end) (the DSP's 1 / X is a Newton reciprocal). Tables: `uv run python -m tools.devtools.rig_refs modules/machine/jrs/xfade`.
