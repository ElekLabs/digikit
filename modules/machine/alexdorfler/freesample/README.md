# Freesample

The sample part of a classic groovebox for the Digitakt II, with the original's controls and ranges, so a part's settings copy across 1:1.
No samples ship with it: it plays the sample knob D selects from the project's sample pool, as a stock track does.

## Page 1 (the normal SRC page)

| Knob | Name | Range | What it does |
| --- | --- | --- | --- |
| A | TUNE | stock | The Digitakt II's own tune. |
| B | PTCH | 1–127 = −63…+63 | The original's PITCH table: ±6 one semitone, ±39 one octave, ±63 two octaves. |
| C | STRT | 0–127 | START POINT over the whole sample. |
| D | SLOT | stock | The sample slot (A001…): the sample this machine plays, from the project's pool. |
| E | REV | OFF/ON | REVERSE: plays from the end down to START POINT. |
| F | GLID | 0–127 | GLIDE: a new note starts at the last note's pitch and slides; 0 is none. |
| H | LEV | stock | The part's LEVEL (0–127, the same numbers). |

**Copying a value:** a bipolar original value v (−63…+63) is entered as v + 64. PITCH 0 is 64, +39 is 103, −12 is 52.

## Presets

Press knob B (PTCH): a list of 32 presets opens, ways to play the track's sample. YES sets PTCH, STRT, REV and GLID; the slot, TUNE and LEV
stay as they are. PTCH is shown as on the display (−63…+63, the original's table).

| # | Preset | PTCH | STRT | REV | GLID |
| --- | --- | --- | --- | --- | --- |
| 0 | NORMAL | +0 | 0 | OFF | 0 |
| 1 | OCTAVE DOWN | -39 | 0 | OFF | 0 |
| 2 | TWO OCT DOWN | -63 | 0 | OFF | 0 |
| 3 | OCTAVE UP | +39 | 0 | OFF | 0 |
| 4 | FIFTH UP | +24 | 0 | OFF | 0 |
| 5 | FOURTH DOWN | -18 | 0 | OFF | 0 |
| 6 | CHIPMUNK | +63 | 0 | OFF | 0 |
| 7 | REVERSE | +0 | 0 | ON | 0 |
| 8 | REVERSE DOWN | -39 | 0 | ON | 0 |
| 9 | REVERSE HALF | +0 | 64 | ON | 0 |
| 10 | SKIP ATTACK | +0 | 8 | OFF | 0 |
| 11 | MID START | +0 | 64 | OFF | 0 |
| 12 | TAIL ONLY | +0 | 100 | OFF | 0 |
| 13 | SLIDE | +0 | 0 | OFF | 40 |
| 14 | SLOW SLIDE | +0 | 0 | OFF | 90 |
| 15 | SLIDE BASS | -39 | 0 | OFF | 50 |
| 16 | MINOR THIRD UP | +12 | 0 | OFF | 0 |
| 17 | MAJOR THIRD UP | +15 | 0 | OFF | 0 |
| 18 | FOURTH UP | +18 | 0 | OFF | 0 |
| 19 | FIFTH DOWN | -24 | 0 | OFF | 0 |
| 20 | OCT FIFTH UP | +53 | 0 | OFF | 0 |
| 21 | SLIGHT SHARP | +1 | 0 | OFF | 0 |
| 22 | SEMITONE DOWN | -6 | 0 | OFF | 0 |
| 23 | REVERSE UP | +39 | 0 | ON | 0 |
| 24 | REVERSE SHORT | +0 | 96 | ON | 0 |
| 25 | REVERSE SLIDE | +0 | 0 | ON | 40 |
| 26 | QUARTER START | +0 | 32 | OFF | 0 |
| 27 | MID DOWN | -39 | 64 | OFF | 0 |
| 28 | TAIL DOWN | -39 | 100 | OFF | 0 |
| 29 | FAST SLIDE | +0 | 0 | OFF | 15 |
| 30 | SLIDE HIGH | +39 | 0 | OFF | 40 |
| 31 | SUB SLIDE | -63 | 0 | OFF | 30 |

## Page 2

PITCH as the original shows it (−63…+63), the START POINT as a mark on a bar over the whole sample, and STRT, REV, GLID along the bottom.

## The rest of the part on the Digitakt II's own pages

| Original | Digitakt II | Note |
| --- | --- | --- |
| AMP EG decay | AMP: ATK 0, HOLD 0, DEC from EG TIME | Not measured yet: set by ear. |
| AMP EG non-decay | AMP: HOLD to the note length, DEC from EG TIME | Not measured yet. |
| PAN L63…R63 | AMP PAN −64…+63 | The same numbers. |
| Filter, EG INT | FLTR page (MULTI-MODE) | Type by the morph: LP, BP, HP. |
| Modulation (SPEED, DEPTH, TYPE, DEST, BPM SYNC) | LFO page | |
| ROLL | Trig retrig (RTRG) | |
| FX SELECT / FX SEND | Later: the FX modules on the send bus | |

**Not part of this machine:** stretch and slice parts (they need the tempo, which a machine does not get), the audio-in part (a machine gets
no audio input), and the per-sample settings of the original's sample mode (end and loop points). Load the edited WAV instead.

Measured against the original: nothing yet. GLIDE's curve and the reverse start are from the manual's text.
