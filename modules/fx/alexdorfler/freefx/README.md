# Freefx

One effect processor of a classic groovebox, for the master or a send. TYPE picks the effect, EDIT1 and EDIT2 are its two controls, MIX blends dry
and wet. TYPE is the knob divided by 2, so every second step is a new type; 94 and above is the last.

The TYPE cell shows the effect's name in place of the knob (`glyphs/fx/type-name.glyph.mjs`; its order is that of `src/freefx.h`).

A click on TYPE (press the knob without turning it) lists 32 presets. YES sets TYPE, EDIT1, EDIT2 and MIX: DUB ECHO, SLAPBACK, RHYTHM ECHO,
SMALL ROOM, BIG HALL, STUTTER LOOP, OCTAVE LOOP, VINYL BRAKE, GATE SLICER, SLOW PHASER, JET FLANGER, RADIO, ACID FILTER, BUS GLUE, LO-FI,
WARMTH, HIGH PASS ECHO, MOD DELAY, WASH, GRAIN, RING METAL, TALK BOX, OCTAVE DOWN, DRIVE, TELEPHONE, STEP SHUFFLE, JAG FILTER, TOUCH WAH, AUTO PAN, MG FILTER, THIN OUT and XY FLANGER (values in `src/module.c`). It needs the fx service 0.10.1.

| TYPE knob | Effect | EDIT1 | EDIT2 |
| --- | --- | --- | --- |
| 0 | Reverb | time, 0.3 to 10 s | level |
| 2 | BPM sync delay | note length, 1/64 to 1/1 | depth and feedback |
| 4 | Short delay | time, 1 to 168 ms | depth and feedback |
| 6 | Mod delay | note length, 1/64 to 1/1 | depth and feedback |
| 8 | Grain shifter | speed, 2 to 96 slices a quarter note | balance |
| 10 | Chorus/flanger | speed (0 stops) | chorus to flanger |
| 12 | Phaser | speed (0 stops) | depth |
| 14 | Ring mod | frequency, 20 Hz to 5 kHz | balance |
| 16 | Talking mod | vowel, a-e-i-o-u | formant pitch, 64 is neutral |
| 18 | Pitch shifter | two octaves down to two up, 64 is off | balance |
| 20 | Compressor | sensitivity | attack |
| 22 | Distortion | gain | level |
| 24 | Decimator | sampling frequency, 48 kHz down to 750 Hz | bits, 16 down to 2 |
| 26 | EQ | low gain, 64 is flat | high gain, 64 is flat |
| 28 | LPF | cutoff | resonance |
| 30 | HPF | cutoff | resonance |
| 32 | Tape delay | note length, 1/64 to 1/1 | depth and feedback, darker with each repeat |
| 34 | High pass delay | note length, 1/64 to 1/1 | depth and feedback, thinner with each repeat |
| 36 | Hall reverb | time, 1 to 8 s | level |
| 38 | Room reverb | time, 0.15 to 1.2 s | level |
| 40 | Wet reverb | time, 0.6 to 4.8 s | dry to wet |
| 42 | Looper | loop length, 1/1 to 1/64 | 64 and above holds the loop |
| 44 | Pitch looper | loop length, 1/1 to 1/64 | 0 is off, then an octave down to one up |
| 46 | Step shifter | one of eight orders of the sixteenths | balance |
| 48 | Slicer | step length, 1/64 to 1/1 | depth |
| 50 | Jag filter | cutoff | how far it jumps on every sixteenth |
| 52 | Vinyl break | brake, 0 is off, 127 stands still | how heavy the platter is |
| 54 | Band plus filter | cutoff | resonance |
| 56 | Touch wah | rest position | how far the level opens it |
| 58 | Tube EQ | low gain, 64 is flat | high gain, 64 is flat |
| 60 | Limiter | drive, up to 24 dB | level |
| 62 | XY flanger | place of the comb | feedback |
| 64 | XY phaser | place of the notches | depth |
| 66 | Auto pan | speed (0 stops) | depth |
| 68 | LPF MS (12 dB, driven) | cutoff | resonance |
| 70 | LPF MG (24 dB) | cutoff | resonance |
| 72 | LPF P5 (24 dB, driven) | cutoff | resonance |
| 74 | LPF OB (12 dB) | cutoff | resonance |
| 76 | LPF Acid (18 dB, driven) | cutoff | resonance |
| 78 | HPF MS | cutoff | resonance |
| 80 | HPF P5 | cutoff | resonance |
| 82 | HPF OB | cutoff | resonance |
| 84 | HPF Acid | cutoff | resonance |
| 86 | BPF | cutoff | resonance |
| 88 | BPF MS | cutoff | resonance |
| 90 | BPF P5 | cutoff | resonance |
| 92 | BPF OB | cutoff | resonance |
| 94 | BPF Acid | cutoff | resonance |

The three tempo effects follow the song's tempo. EDIT1 has 16 steps there. Echoes longer than 333 ms are recorded at a lower rate and sound darker; the longest
is 2.7 s, and a longer note plays at half its length. The grain shifter follows the tempo, but its quarters do not start with the pattern's.

The ranges follow the printed manual of the original; the curves in between are our own choice. Nothing was measured on an original.

The loopers and the vinyl break remember 0.68 s at half the sampling rate; a loop that is longer plays at half its length. A looper that is switched on while it holds
records one loop first and passes the input meanwhile. The filter models follow the
type of circuit (slope, drive, reach of the resonance); they are not measured copies. The original's four sequencer effects (Seq Reverse, Seq Doubler,
Odd Stepper, Even Stepper) are missing: an effect module has no access to the sequencer.

The sound checks are `tests/rig/freefx.toml`; `pnpm nx:pilot run alexdorfler/freefx:test-dsp` runs them.
