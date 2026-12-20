# Freewave

A Digitakt II wavetable synth: two oscillators that morph through their tables, eight phase warps, three-voice unison, a sub and noise. The track's
own FLTR, AMP and LFO pages follow it, as on a sample. All wavetables are computed from formulas (`gen/gen.py`); none is recorded or copied.

## Controls

Page 1 is the stock knob page: A stays the stock TUNE, D the firmware's sample slot (not used by this machine).

| Knob | Control | Range | What it does |
| --- | --- | --- | --- |
| B | TABL | 0 .. 63 | the tables: 8 x oscillator A's + oscillator B's; the display shows both names |
| C | POS | 0 .. 127 | the place in both tables; moves smoothly through six waves |
| E | WARP | 0 .. 127 | the amount of the warp on oscillator A |
| F | MODE | 0 .. 47 | the warp (table below); each group of eight comes again with three detuned voices (UNI) |
| G | OSCB | 0 .. 127 | oscillator B: 0 off, 1 .. 63 detuned up to 50 cents, from 64 an interval |
| H | N/S | 0 .. 127 | 64 nothing, below it noise, above it a sine one octave down |

All six are LFO destinations and take parameter locks.

## Presets

Press knob B (TABL): a scrolling list of the 44 presets below opens. YES sets the six controls; the track's FLTR, AMP and LFO pages stay as they are.

| # | Preset | TABL | POS | WARP | MODE | OSCB | N/S |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | SUPERSAW | 0 | 51 | 0 | 8 | 12 | 64 |
| 1 | SYNC LEAD | 0 | 51 | 77 | 0 | 0 | 64 |
| 2 | VOX PAD | 18 | 40 | 0 | 8 | 20 | 64 |
| 3 | TALK BASS | 18 | 0 | 0 | 0 | 72 | 110 |
| 4 | ORGAN | 27 | 80 | 0 | 0 | 96 | 64 |
| 5 | FM BELL | 36 | 70 | 40 | 6 | 112 | 64 |
| 6 | FM BASS | 32 | 30 | 30 | 6 | 72 | 100 |
| 7 | RESO SWEEP | 9 | 64 | 53 | 0 | 8 | 64 |
| 8 | HOLLOW PWM | 45 | 50 | 93 | 3 | 0 | 90 |
| 9 | METAL RING | 54 | 60 | 80 | 7 | 88 | 64 |
| 10 | FOLD GROWL | 56 | 90 | 70 | 1 | 72 | 64 |
| 11 | BIT SQUARE | 4 | 76 | 100 | 5 | 0 | 64 |
| 12 | ASYM PLUCK | 1 | 51 | 90 | 4 | 1 | 64 |
| 13 | NOISE HIT | 62 | 100 | 60 | 7 | 120 | 20 |
| 14 | SUB BASS | 0 | 0 | 0 | 0 | 0 | 127 |
| 15 | WIDE FOLD | 63 | 60 | 30 | 9 | 104 | 64 |
| 16 | UNI SQUARE | 0 | 76 | 0 | 8 | 96 | 64 |
| 17 | FIFTH LEAD | 0 | 51 | 61 | 0 | 88 | 64 |
| 18 | RESO ACID | 9 | 90 | 0 | 0 | 0 | 100 |
| 19 | VOWEL MORPH | 18 | 64 | 40 | 1 | 4 | 64 |
| 20 | CHOIR | 19 | 30 | 0 | 8 | 96 | 64 |
| 21 | DRAWBAR BASS | 27 | 20 | 0 | 0 | 72 | 100 |
| 22 | E-PIANO | 32 | 20 | 25 | 6 | 96 | 64 |
| 23 | GLASS KEYS | 36 | 40 | 20 | 6 | 120 | 64 |
| 24 | BREATH FLUTE | 45 | 20 | 0 | 0 | 0 | 50 |
| 25 | PWM STRINGS | 0 | 76 | 97 | 11 | 6 | 64 |
| 26 | METAL BELL | 54 | 30 | 0 | 0 | 104 | 64 |
| 27 | RING BELL | 0 | 0 | 100 | 7 | 104 | 64 |
| 28 | FOLD BASS | 56 | 40 | 61 | 0 | 72 | 110 |
| 29 | LOFI STEPS | 4 | 51 | 110 | 5 | 0 | 64 |
| 30 | BENT SAW | 0 | 51 | 120 | 2 | 0 | 64 |
| 31 | WIND NOISE | 0 | 0 | 0 | 0 | 0 | 0 |
| 32 | MIRROR LEAD | 0 | 51 | 90 | 18 | 6 | 64 |
| 33 | FLIP ORGAN | 27 | 60 | 40 | 17 | 96 | 64 |
| 34 | CLIP BASS | 0 | 30 | 110 | 19 | 72 | 100 |
| 35 | WARM SAW | 0 | 51 | 40 | 28 | 8 | 64 |
| 36 | TUBE VOX | 18 | 50 | 100 | 21 | 0 | 80 |
| 37 | RECT GROWL | 56 | 60 | 50 | 22 | 72 | 100 |
| 38 | SELF ACID | 0 | 51 | 60 | 23 | 0 | 90 |
| 39 | THIN REED | 1 | 51 | 90 | 24 | 8 | 64 |
| 40 | STOMP LEAD | 0 | 51 | 70 | 34 | 6 | 64 |
| 41 | TAPE BASS | 0 | 20 | 90 | 35 | 72 | 110 |
| 42 | FOLD BELL | 0 | 0 | 40 | 38 | 104 | 64 |
| 43 | DARK FOLD | 0 | 25 | 30 | 47 | 8 | 90 |

| Table | Waves |
| --- | --- |
| 0 BASIC | sine, triangle, saw, square, pulse 25 %, pulse 8 % |
| 1 RESO | a saw behind a resonant filter that opens |
| 2 VOX | six vowels |
| 3 ORGAN | drawbar mixes, few to many |
| 4 FM | two-operator spectra, soft to harsh |
| 5 HOLLOW | odd harmonics with a moving notch |
| 6 METAL | widely spaced high harmonics |
| 7 FOLD | a sine driven into a wave folder |

| MODE | Warp | WARP turns |
| --- | --- | --- |
| 0 SYNC | hard sync | the ratio, 1 to 16, fine at the start |
| 1, 2 BEND -, BEND + | both halves of the period bend to or from the middle | the amount |
| 3 PWM | the wave is squeezed, then rests | the squeeze, up to silence |
| 4, 16 ASYM -, ASYM + | the middle of the wave moves back or forward | the place, 50 to 90 % or 50 to 10 % |
| 5 QUANT | the phase moves in steps | 2048 down to 2 steps |
| 6 FM | oscillator B modulates A's phase | the depth |
| 7 RING | A is multiplied by oscillator B | dry to ring |
| 17 FLIP | a part of the period has its sign turned | from nothing over the whole wave to nothing |
| 18 MIRR | the wave runs forward, then backward | the place of the wave's middle in each way, 5 to 95 % |
| 19 HARD CLIP | gain into a hard limit | 1 to 5 times |
| 20 SOFT SAT | gain into a soft knee | 1 to 17 times |
| 21 TUBE | a saturation that ends near a square | the amount |
| 22 RECT | both halves on one side, with gain | 1 to 21 times |
| 23 PD SELF | A's own output moves its phase | the depth |
| 32 LPF | a one-pole low-pass, fixed in Hz | 47 Hz to beyond the audible |
| 33 HPF | a one-pole high-pass, fixed in Hz | 47 Hz to beyond the audible |
| 34 STOMP | gain up to a knee, then a gentle slope | 1 to 8 times |
| 35 TAPE | gain into a rounded knee | 1 to 4 times |
| 36 ZERO SQR | the wave lifted away from 0 into a soft knee: towards a square | the lift |
| 37 DIODE | a strong saturation, already at the start | the hardness |
| 38 LIN FOLD | gain into a triangle folder; loud parts are compressed first | 1 to about 2100 times |
| 39 SINE FOLD | the same into a cosine folder | 1 to about 2100 times |

MODE 8 .. 15 are 0 .. 7 with three voices, 24 .. 31 are 16 .. 23, 40 .. 47 are 32 .. 39. With three voices the folders fold the voices' mean once, not each voice: that keeps them inside the DSP budget, and sounds a little different from folding each voice.

The curves of all warps but QUANT, FM and RING were fitted to measurements of a reference synth (an offline host, its own test tone in, the output read back); `tests/gen_warps.py` holds them as formulas.

FM and RING use oscillator B also while OSCB is 0: B then runs at A's pitch and is not heard itself.

OSCB from 64, in steps of 8: -24, -12, +5, +7, +12, +19, +24, +36 semitones.

Page 2 (one page down) shows the names, the warp, oscillator A's wave at POS (before the warp) and the values. Its knobs are the same controls.

## Limits

- Mono, as every Digitakt II machine voice of this kind; unison is detuned, not spread.
- A module file may be 128 KiB, so the tables are fixed at eight. Own wavetables are not loaded.
- Worst measured voice cost: see `machines.voice_cost` in `module.toml` (the budget is 12,140 instructions a block).

## Build

    uv run --with numpy python modules/machine/alexdorfler/freewave/gen/gen.py   # writes src/dsp/freewave.s and src/shapes.h
    mise run module:check -- alexdorfler/freewave --device dt2
    mise run module:pack -- alexdorfler/freewave --device dt2
