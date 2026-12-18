# Nusynth

A Digitakt II machine modelled on the synth part of a digital groovebox: its 55 synthesis oscillators (the original's PCM waves are factory samples and are left out). Its six own controls have the original's ranges and steps, so a setting copies across
number for number.

## Controls

Page 1 is the stock knob page: A stays the stock TUNE, D the firmware's sample slot. The stock LEV is not on the page.

| Knob | Control | Range | Original |
| --- | --- | --- | --- |
| B | OSC | 0 .. 56 | OSC TYPE (see the list) |
| C | PTCH | -63 .. +63 | OSC PITCH |
| E | EDIT | 0 .. 127 | OSC EDIT |
| F | GLID | 0 .. 127 | GLIDE |
| G | IFX | 0 .. 38 | IFX TYPE (see the list) |
| H | IEDT | 0 .. 127 | IFX EDIT |

OSC 0 .. 54 are the synthesis types, 55 AUDIO IN, 56 SAMPLE: the sample knob D of the SRC page selects from the project's pool, looped (load one of your PCM waves there). AUDIO IN is silent: a machine has no audio input.

Page 2 (one page down) shows the oscillator's number and name, the insert effect's name, and PTCH, EDIT, GLID and IEDT.
Its knobs B C E F G H are the same controls.

## Presets

**The list is off for now:** a press on knob B does nothing. The turn to the second page crashed the Digitakt II (2026-12-18, a firmware heap fault, the same as Freewave's list), so the list stays off until the cause is found; the presets below stay in the source.

With the list on: press knob B (OSC): a list of the 48 presets opens, in two pages (the firmware's list takes at most 32 rows): the last row, MORE PRESETS, turns to presets 31 to 47, and FIRST PRESETS turns back. YES sets the six controls; the track's FLTR, AMP and LFO pages stay as they are. PTCH is shown
as on the display (-63 .. +63).

| # | Preset | OSC | PTCH | EDIT | GLID | IFX | IEDT |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | BOOST LEAD | 1 | +0 | 60 | 20 | 2 | 60 |
| 1 | UNI PAD | 13 | +0 | 50 | 0 | 27 | 80 |
| 2 | OCT BASS | 9 | -12 | 40 | 0 | 9 | 90 |
| 3 | CHIP ARP | 23 | +12 | 40 | 0 | 4 | 80 |
| 4 | CHIP DRUM | 24 | +0 | 60 | 0 | 1 | 90 |
| 5 | SYNC SCREAM | 17 | +0 | 90 | 0 | 3 | 50 |
| 6 | RING METAL | 25 | +0 | 80 | 0 | 0 | 64 |
| 7 | X-SAW GROWL | 29 | -12 | 60 | 0 | 15 | 10 |
| 8 | VPM KEYS | 41 | +0 | 40 | 0 | 27 | 50 |
| 9 | VPM BELL | 43 | +12 | 70 | 0 | 23 | 60 |
| 10 | ADD ORGAN | 46 | +0 | 50 | 0 | 31 | 40 |
| 11 | SINE SUB | 4 | -12 | 0 | 0 | 0 | 64 |
| 12 | TALK SAW | 0 | +0 | 50 | 0 | 17 | 40 |
| 13 | LOFI NOISE | 53 | +0 | 50 | 0 | 5 | 60 |
| 14 | RES NOISE | 54 | +0 | 60 | 0 | 15 | 50 |
| 15 | PUMP PAD | 5 | +0 | 30 | 0 | 36 | 60 |
| 16 | CHORUS PAD | 5 | +0 | 60 | 0 | 27 | 90 |
| 17 | SQUARE BASS | 6 | -12 | 40 | 0 | 2 | 40 |
| 18 | TRI LEAD | 3 | +12 | 0 | 20 | 23 | 50 |
| 19 | OCT SQUARE | 10 | +0 | 50 | 0 | 14 | 80 |
| 20 | UNI SQUARE | 14 | +0 | 60 | 0 | 31 | 50 |
| 21 | SYNC BASS | 17 | -12 | 50 | 10 | 8 | 60 |
| 22 | SYNC SINE | 20 | +0 | 70 | 0 | 15 | 10 |
| 23 | CHIP BASS | 21 | -12 | 0 | 0 | 0 | 64 |
| 24 | RING BELL | 28 | +12 | 70 | 0 | 25 | 50 |
| 25 | VPM BASS | 37 | -12 | 50 | 0 | 15 | 10 |
| 26 | VPM GLASS | 42 | +12 | 60 | 0 | 27 | 60 |
| 27 | ADD BRASS | 48 | +0 | 70 | 0 | 13 | 50 |
| 28 | ADD FLUTE | 44 | +12 | 20 | 10 | 34 | 30 |
| 29 | SLICE SAW | 13 | +0 | 50 | 0 | 38 | 60 |
| 30 | HPF HATS | 51 | +0 | 40 | 0 | 13 | 80 |
| 31 | STUTTER CHIP | 23 | +0 | 50 | 0 | 37 | 20 |
| 32 | SAW BASS | 0 | -12 | 0 | 0 | 14 | 40 |
| 33 | PULSE LEAD | 2 | +0 | 40 | 10 | 15 | 10 |
| 34 | DUAL FLANGE | 5 | +0 | 40 | 0 | 28 | 20 |
| 35 | DUAL TRI ECHO | 7 | +12 | 30 | 0 | 21 | 50 |
| 36 | OCT SINE | 12 | +0 | 40 | 0 | 9 | 70 |
| 37 | UNI SINE PHASE | 16 | +0 | 40 | 0 | 31 | 50 |
| 38 | DUAL SQU LEAD | 6 | +12 | 40 | 10 | 2 | 50 |
| 39 | SYNC TRI PHASE | 19 | +12 | 50 | 0 | 33 | 60 |
| 40 | CHIP HAT | 24 | +12 | 80 | 0 | 15 | 90 |
| 41 | RING TREM | 26 | +0 | 60 | 0 | 34 | 50 |
| 42 | X-SQUARE BASS | 32 | -12 | 50 | 0 | 7 | 40 |
| 43 | X-TRI RADIO | 33 | +0 | 60 | 0 | 12 | 60 |
| 44 | X-SINE DRONE | 36 | +0 | 70 | 0 | 24 | 40 |
| 45 | VPM RING | 39 | +0 | 50 | 0 | 6 | 30 |
| 46 | ADD OFFBEAT | 49 | +0 | 40 | 0 | 35 | 60 |
| 47 | NOISE SWEEP | 52 | +0 | 50 | 0 | 26 | 50 |

The cross (X-) oscillators and VPM-SINE 1 carry DC at most EDIT settings; X-SAW GROWL takes it out with the HPF insert at its lowest cutoff.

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
| 1 | BOOST-SAW | dual |
| 2 | PULSE | wform |
| 3 | TRIANGLE | wform |
| 4 | SINE | wform |
| 5 | DUAL-SAW | dual |
| 6 | DUAL-SQU | dual |
| 7 | DUAL-TRI | dual |
| 8 | DUAL-SINE | dual |
| 9 | OCT-SAW | dual |
| 10 | OCT-SQU | dual |
| 11 | OCT-TRI | dual |
| 12 | OCT-SINE | dual |
| 13 | UNI-SAW | unison |
| 14 | UNI-SQU | unison |
| 15 | UNI-TRI | unison |
| 16 | UNI-SINE | unison |
| 17 | SYNC-SAW | sync |
| 18 | SYNC-SQU | sync |
| 19 | SYNC-TRI | sync |
| 20 | SYNC-SINE | sync |
| 21 | CHIP-TRI 1 | wform |
| 22 | CHIP-TRI 2 | wform |
| 23 | CHIP-PULSE | wform |
| 24 | CHIP-NOISE | noise |
| 25 | RING-SAW | ring |
| 26 | RING-SQU | ring |
| 27 | RING-TRI | ring |
| 28 | RING-SINE | ring |
| 29 | X-SAW 1 | cross |
| 30 | X-SAW 2 | cross |
| 31 | X-SQUARE 1 | cross |
| 32 | X-SQUARE 2 | cross |
| 33 | X-TRI 1 | cross |
| 34 | X-TRI 2 | cross |
| 35 | X-SINE 1 | cross |
| 36 | X-SINE 2 | cross |
| 37 | VPM-SAW | vpm |
| 38 | VPM-SQUARE | vpm |
| 39 | VPM-TRI | vpm |
| 40 | VPM-SINE 1 | vpm |
| 41 | VPM-SINE 2 | vpm |
| 42 | VPM-SINE 3 | vpm |
| 43 | VPM-SINE 4 | vpm |
| 44 | SYN-SINE 1 | add |
| 45 | SYN-SINE 2 | add |
| 46 | SYN-SINE 3 | add |
| 47 | SYN-SINE 4 | add |
| 48 | SYN-SINE 5 | add |
| 49 | SYN-SINE 6 | add |
| 50 | SYN-SINE 7 | add |
| 51 | HPF NOISE | noise |
| 52 | LPF NOISE | noise |
| 53 | LOFI NOISE | noise |
| 54 | RES NOISE | noise |
| 55 | AUDIO IN | audioin |
| 56 | SAMPLE | pcm |

## Build

The DSP (src/dsp/nusynth.s) is generated with Freesynth's from one engine: edit `../freesynth/gen/engine.s.in` or `gen.py`, then run
`python3 modules/machine/alexdorfler/freesynth/gen/gen.py` from the repository root. Check with
`mise run module:check -- alexdorfler/nusynth --device dt2`; the rig cases are in tests/rig/nusynth.toml.
