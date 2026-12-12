# Nusample

A Digitakt II machine modelled on the sampler part of a digital groovebox: its 16 analog-style oscillators, then the module's sample pool. Its four own controls have the original's ranges and steps, so a setting copies across
number for number.

## Controls

Page 1 is the stock knob page: A stays the stock TUNE, D the firmware's sample slot, H the stock LEV.

| Knob | Control | Range | Original |
| --- | --- | --- | --- |
| B | OSC | 0 .. 33 | OSC TYPE (see the list) |
| C | PTCH | -63 .. +63 | OSC PITCH |
| E | EDIT | 0 .. 127 | OSC EDIT |
| F | GLID | 0 .. 127 | GLIDE |

OSC 0 .. 15 are the oscillator types, 16 and 17 AUDIO IN MONO and STEREO, 18 .. 33 pool entries 0 .. 15. A pool entry plays once; EDIT 0 .. 63 starts it at EDIT / 64 of its length, 64 .. 127 plays it reversed from the end, starting (EDIT - 64) / 64 in. A click on OSC opens the pool list; YES on a file loads it and sets OSC to its entry. AUDIO IN is silent: a machine has no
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
| 18 | POOL 0 | pcm |
| 19 | POOL 1 | pcm |
| 20 | POOL 2 | pcm |
| 21 | POOL 3 | pcm |
| 22 | POOL 4 | pcm |
| 23 | POOL 5 | pcm |
| 24 | POOL 6 | pcm |
| 25 | POOL 7 | pcm |
| 26 | POOL 8 | pcm |
| 27 | POOL 9 | pcm |
| 28 | POOL 10 | pcm |
| 29 | POOL 11 | pcm |
| 30 | POOL 12 | pcm |
| 31 | POOL 13 | pcm |
| 32 | POOL 14 | pcm |
| 33 | POOL 15 | pcm |

## Build

The DSP (src/dsp/nusample.s) is generated with Freesynth's from one engine: edit `../freesynth/gen/engine.s.in` or `gen.py`, then run
`python3 modules/machine/alexdorfler/freesynth/gen/gen.py` from the repository root. Check with
`mise run module:check -- alexdorfler/nusample --device dt2`; the rig cases are in tests/rig/nusample.toml.
