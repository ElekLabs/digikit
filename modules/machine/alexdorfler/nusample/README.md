# Nusample

A Digitakt II machine modelled on the sampler part of a digital groovebox: its 16 analog-style oscillators, then the sample the track's own sample slot (knob D) selects from the project's pool. Its six own controls have the original's ranges and steps, so a setting copies across
number for number.

## Controls

Page 1 is the stock knob page: A stays the stock TUNE, D the firmware's sample slot. The stock LEV is not on the page.

| Knob | Control | Range | Original |
| --- | --- | --- | --- |
| B | OSC | 0 .. 18 | OSC TYPE (see the list) |
| C | PTCH | -63 .. +63 | OSC PITCH |
| E | EDIT | 0 .. 127 | OSC EDIT |
| F | GLID | 0 .. 127 | GLIDE |
| G | IFX | 0 .. 38 | IFX TYPE (see the list) |
| H | IEDT | 0 .. 127 | IFX EDIT |

OSC 0 .. 15 are the oscillator types, 16 and 17 AUDIO IN MONO and STEREO, 18 SAMPLE: the sample knob D of the SRC page selects, from the project's pool (pick it there as on a stock track). It plays once; EDIT 0 .. 63 starts it at EDIT / 64 of its length, 64 .. 127 plays it reversed from the end, starting (EDIT - 64) / 64 in. AUDIO IN is silent: a machine has no
audio input.

Page 2 (one page down) shows the oscillator's name, the insert effect's name, and PTCH, EDIT, GLID and IEDT.
Its knobs B C E F G H are the same controls.

## Presets

Press knob B (OSC): a list of 32 presets opens. YES sets the six controls; the track's FLTR, AMP and LFO pages stay as they are. PTCH is shown
as on the display (-63 .. +63). The SAMPLE presets play the track's own sample (knob D) through an insert effect; SAMPLE REVERSE plays it backwards.

| # | Preset | OSC | PTCH | EDIT | GLID | IFX | IEDT |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | SAW LEAD | 0 | +0 | 40 | 15 | 2 | 50 |
| 1 | PULSE BASS | 1 | -12 | 60 | 0 | 14 | 60 |
| 2 | UNI PAD | 4 | +0 | 50 | 0 | 27 | 80 |
| 3 | UNI SQUARE | 5 | +0 | 40 | 0 | 27 | 60 |
| 4 | SINE SUB | 3 | -12 | 0 | 0 | 0 | 64 |
| 5 | TRI KEYS | 2 | +0 | 30 | 0 | 23 | 50 |
| 6 | SYNC LEAD | 8 | +0 | 80 | 0 | 3 | 40 |
| 7 | SYNC BELL | 11 | +12 | 60 | 0 | 23 | 60 |
| 8 | NOISE HAT | 12 | +0 | 40 | 0 | 1 | 80 |
| 9 | LOFI NOISE | 14 | +0 | 50 | 0 | 5 | 60 |
| 10 | REZ SWEEP | 15 | +0 | 30 | 0 | 13 | 60 |
| 11 | SAMPLE CRUSH | 18 | +0 | 0 | 0 | 5 | 50 |
| 12 | SAMPLE REVERSE | 18 | +0 | 64 | 0 | 0 | 64 |
| 13 | SAMPLE RADIO | 18 | +0 | 0 | 0 | 12 | 60 |
| 14 | SAMPLE DECIMATE | 18 | +0 | 0 | 0 | 4 | 60 |
| 15 | SAMPLE PUNCH | 18 | +0 | 0 | 0 | 1 | 90 |
| 16 | SQUARE BASS | 1 | -12 | 64 | 0 | 0 | 64 |
| 17 | TRI LEAD | 2 | +12 | 0 | 20 | 23 | 50 |
| 18 | UNI SINE PAD | 7 | +0 | 30 | 0 | 8 | 40 |
| 19 | SYNC BASS | 9 | -12 | 50 | 10 | 8 | 60 |
| 20 | SYNC TRI | 10 | +0 | 60 | 0 | 31 | 50 |
| 21 | SAW PHASER | 0 | +0 | 60 | 0 | 31 | 60 |
| 22 | SLICE SAW | 4 | +0 | 50 | 0 | 38 | 60 |
| 23 | TALK SAW | 0 | +0 | 50 | 0 | 17 | 40 |
| 24 | RING SINE | 3 | +0 | 0 | 0 | 6 | 60 |
| 25 | SAMPLE OCT DOWN | 18 | -12 | 0 | 0 | 0 | 64 |
| 26 | SAMPLE HALF | 18 | +0 | 32 | 0 | 0 | 64 |
| 27 | SAMPLE STUTTER | 18 | +0 | 0 | 0 | 37 | 20 |
| 28 | SAMPLE TALK | 18 | +0 | 0 | 0 | 17 | 40 |
| 29 | SAMPLE ECHO | 18 | +0 | 0 | 0 | 24 | 60 |
| 30 | SAMPLE DRIVE | 18 | +0 | 0 | 0 | 3 | 60 |
| 31 | SAMPLE RING | 18 | +0 | 0 | 0 | 6 | 50 |

## Settings that live on the Digitakt II's own pages

The original part's other controls are the track's stock ones. Set them there:

| Original | Digitakt II | How |
| --- | --- | --- |
| LEVEL | AMP page, VOL | by ear |
| PAN | AMP PAN | the same -63 .. +63 |
| FILTER TYPE, CUTOFF, RESONANCE | FLTR page: TYPE, FREQ, RESO | the stock filter; the original's models are types of the Freefx module, one for the master or a send |
| EG INT | FLTR ENV DEPTH | -63 .. +63 to -64 .. +63 |
| AMP EG ATTACK, DECAY/RELEASE | AMP ATK, DEC (REL) | by ear: the curves differ |
| EG ON/OFF | AMP ENV mode | AHD for on, a held note for off |
| MOD TYPE, SPEED, DEPTH | LFO 1 to 3 | DEST lists this machine's own knobs: Oscillator, Pitch, Edit, Glide, Insert FX, Insert Edit. For EG+ take EXPO with MODE ONE, for the BPM types a synced MULT |
| MFX | the Freefx module | one effect at a time, on the master or a send |

Not measured yet: what EDIT does on each oscillator (the original's manual only says it "adjusts the style of the sound"), the
original's PITCH step (taken as a semitone a step), its unison voice count (four here) and its glide curve. The engine is all
digital, as the original is: no drift, no analog saturation, no noise floor.

## The insert effect

IFX picks one of the original's 38 insert effects, IEDT is its control (the original's IFX EDIT). It runs on the voice, before the track's filter and amp.
What EDIT does on the original is not documented; these are this module's own curves. The tempo types follow the song's tempo and count from the note.

| IFX | Name | IEDT |
| --- | --- | --- |
| 0 | OFF | |
| 1 | PUNCH | level of the note's start, up to 4 times |
| 2, 3 | OVERDRIVE, DISTORTION | drive |
| 4 | DECIMATOR | sample rate, 48 kHz down to 750 Hz |
| 5 | BIT CRUSHER | resolution |
| 6 | RING MOD | frequency, 20 Hz to 5 kHz |
| 7, 8 | SUSTAINER, LIMITER | amount |
| 9, 10, 11 | LOW, MID, HIGH EQ | -12 to +12 dB, flat at 64 |
| 12 | RADIO EQ | the band, 400 Hz to 3.2 kHz |
| 13 | EXCITER | amount |
| 14, 15, 16 | LPF, HPF, BAND PLUS | cutoff, 30 Hz to 17 kHz |
| 17 | TALK FILTER | vowel, A E I O U |
| 18, 19, 20 | 1/4, 3/16, 1/8 SEND | the original's long delays. No effect here: a voice has no room for them. Use the track's delay send |
| 21, 22 | DELAY 1/16, ROLLER 1/32 | level |
| 23, 24 | ONE DELAY, SHORT DELAY | time, 20 to 170 ms and 10 to 80 ms |
| 25, 26 | RING DELAY 1, 2 | pitch |
| 27 | CHORUS | depth |
| 28 | FLANGER LFO | rate |
| 29, 30 | FLANGER +, - | place of the comb |
| 31, 32 | PHASER LFO 1, 2 | rate |
| 33 | PHASER MAN | place of the notches |
| 34 | TREMOLO | rate |
| 35 | OFF BEATER | how quiet the beat is |
| 36 | PUMPER | depth |
| 37 | REPEATER | slice: 1/16, 1/24, 1/32, 1/48, 1/64 |
| 38 | SLICER | length of each sixteenth |

Delay tails end with the note, because the track's amp envelope closes after the effect. Not built: the grooves (use the trigs' velocity and micro timing) and the voice assign modes (a track plays one voice).

## Oscillators

| OSC | Name | Engine |
| --- | --- | --- |
| 0 | SAW | wform |
| 1 | PULSE | wform |
| 2 | TRIANGLE | wform |
| 3 | SINE | wform |
| 4 | UNI-SAW | unison |
| 5 | UNI-SQU | unison |
| 6 | UNI-TRI | unison |
| 7 | UNI-SINE | unison |
| 8 | SYNC-SAW | sync |
| 9 | SYNC-SQU | sync |
| 10 | SYNC-TRI | sync |
| 11 | SYNC-SINE | sync |
| 12 | HPF NOISE | noise |
| 13 | LPF NOISE | noise |
| 14 | LOFI NOISE | noise |
| 15 | REZ NOISE | noise |
| 16 | AUDIO IN MN | audioin |
| 17 | AUDIO IN ST | audioin |
| 18 | SAMPLE | pcm |

## Build

The DSP (src/dsp/nusample.s) is generated with Freesynth's from one engine: edit `../freesynth/gen/engine.s.in` or `gen.py`, then run
`python3 modules/machine/alexdorfler/freesynth/gen/gen.py` from the repository root. Check with
`mise run module:check -- alexdorfler/nusample --device dt2`; the rig cases are in tests/rig/nusample.toml.
