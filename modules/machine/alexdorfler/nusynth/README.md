# Nusynth

A Digitakt II machine modelled on the synth part of a digital groovebox: its 55 synthesis oscillators, with the module's sample pool in place of the original's PCM waves. Its four own controls have the original's ranges and steps, so a setting copies across
number for number.

## Controls

Page 1 is the stock knob page: A stays the stock TUNE, D the firmware's sample slot, H the stock LEV.

| Knob | Control | Range | Original |
| --- | --- | --- | --- |
| B | OSC | 0 .. 71 | OSC TYPE (see the list) |
| C | PTCH | -63 .. +63 | OSC PITCH |
| E | EDIT | 0 .. 127 | OSC EDIT |
| F | GLID | 0 .. 127 | GLIDE |

OSC 0 .. 54 are the synthesis types, 55 .. 70 pool entries 0 .. 15 (they loop; MIDI note 60 plays an entry at its own speed), 71 AUDIO IN. A click on OSC opens the pool list; YES on a file loads it and sets OSC to its entry. AUDIO IN is silent: a machine has no
audio input.

Page 2 (one page down) shows the oscillator's name, for a pool entry the entry's slot and its waveform, and PTCH, EDIT and GLID.
Its knobs B C E F are the same controls.

## Settings that live on the Digitakt II's own pages

The original part's other controls are the track's stock ones. Set them there:

| Original | Digitakt II | How |
| --- | --- | --- |
| LEVEL | AMP LEV (H on page 1) | the same 0 .. 127 |
| PAN | AMP PAN | the same -63 .. +63 |
| FILTER TYPE, CUTOFF, RESONANCE | FLTR page: TYPE, FREQ, RESO | the stock filter, not the original's models |
| EG INT | FLTR ENV DEPTH | -63 .. +63 to -64 .. +63 |
| AMP EG ATTACK, DECAY/RELEASE | AMP ATK, DEC (REL) | by ear: the curves differ |
| EG ON/OFF | AMP ENV mode | AHD for on, a held note for off |
| MOD TYPE, SPEED, DEPTH | LFO 1 and 2 | the dest, the speed and the depth by ear |
| IFX, MFX SEND | the track's FX sends | the effect modules come later |

Not measured yet: what EDIT does on each oscillator (the original's manual only says it "adjusts the style of the sound"), the
original's PITCH step (taken as a semitone a step), its unison voice count (four here) and its glide curve. The engine is all
digital, as the original is: no drift, no analog saturation, no noise floor.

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
| 55 | POOL 0 | pcm |
| 56 | POOL 1 | pcm |
| 57 | POOL 2 | pcm |
| 58 | POOL 3 | pcm |
| 59 | POOL 4 | pcm |
| 60 | POOL 5 | pcm |
| 61 | POOL 6 | pcm |
| 62 | POOL 7 | pcm |
| 63 | POOL 8 | pcm |
| 64 | POOL 9 | pcm |
| 65 | POOL 10 | pcm |
| 66 | POOL 11 | pcm |
| 67 | POOL 12 | pcm |
| 68 | POOL 13 | pcm |
| 69 | POOL 14 | pcm |
| 70 | POOL 15 | pcm |
| 71 | AUDIO IN | audioin |

## Build

The DSP (src/dsp/nusynth.s) is generated with Freesynth's from one engine: edit `../freesynth/gen/engine.s.in` or `gen.py`, then run
`python3 modules/machine/alexdorfler/freesynth/gen/gen.py` from the repository root. Check with
`mise run module:check -- alexdorfler/nusynth --device dt2`; the rig cases are in tests/rig/nusynth.toml.
