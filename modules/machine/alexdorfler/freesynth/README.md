# Freesynth

**Category:** machines  **Devices:** Digitakt II 1.17; Digitone II 1.12  **Status:** experimental (rig only)  **Kind:** run-time module (`.dkm`)

The oscillator section of a classic groovebox synth part: sixteen oscillator types, each with a WAVE choice and two edit controls,
then GLIDE and LEVEL. The values follow the original's ranges, so a part set up on the original box can be copied knob by knob.
Filter, amp EG and modulation are the track's own FLTR, AMP and LFO pages (conversion table below).

| knob | does | values |
| --- | --- | --- |
| A **TUNE** | stock track tune | |
| B **TYPE** | the oscillator type (table below) | 0 .. 15 |
| C **WAVE** | the type's wave | 0 .. 19 |
| E **ED1** | OSC EDIT1 | 0 .. 127 |
| F **ED2** | OSC EDIT2; a bipolar control reads 64 as 0 | 0 .. 127 |
| G **GLID** | glide time; 0 is none | 0 .. 127 |
| H **LEV** | level | 0 .. 127 |

The TYPE cell shows the type's name in place of the fader (`glyphs/osc/type-name.glyph.mjs`). Page 2 (press the page key once more) has the same
controls without TUNE and names the type, its wave and, for Chord, the chord.

**Copying a value:** a 0 .. 127 control is the same number. A bipolar control (-63 .. +63 on the original) is that value plus 64
(-63 = 1, 0 = 64, +63 = 127). WAVE counts from 0: the original's first wave is 0.

| TYPE | type | WAVE | ED1 | ED2 |
| --- | --- | --- | --- | --- |
| 0 | Wave Form | 0 Saw, 1 Pulse, 2 Tri, 3 Sin | shape (saw to square, pulse width to 0, tri and sin fold up) | osc 2 pitch, bipolar; 64 = osc 2 off |
| 1 | Dual | 20 pairs: 5 x osc 1 (Saw Squ Tri Sin) + osc 2 (Saw Squ Tri Sin Noise) | balance | osc 2 pitch, bipolar |
| 2 | Chord | 0 Saw, 1 Square, 2 Tri, 3 Sin | chord: value / 8 (Major, 6th, 7th, M7, m7(b5), minor, m6, m7, mMaj7, dim, dim7, m7(b5), aug, aug7, sus4, sus7) | voicing -3 .. +3 (7 steps over 0 .. 127) |
| 3 | Unison | 4 x waves (Saw Squ Tri Sin) x 3, 4, 4, 4 voices | detune | osc 1 pitch, bipolar |
| 4 | Ring Mod | 20 pairs as Dual | ring depth | modulator pitch, bipolar |
| 5 | Osc Sync | 0 Saw, 1 Pulse, 2 Tri, 3 Sin (slave) | slave shape | slave pitch 0 .. +4 octaves |
| 6 | VPM | 0 Saw, 1 Squ, 2 Tri, 3 Sin (carrier) | depth | modulator harmonic 0.25 .. 32 |
| 7 | WS | 0 Type1, 1 Type2 | shape depth | osc 2 pitch, bipolar; 64 = off |
| 8 | Cross Mod | 20 pairs as Dual | depth | modulator pitch, bipolar |
| 9 | Additive | 0 Saw, 1 Squ, 2 Tri, 3 Sin | osc 2 harmonic 0.25 .. 32 | osc 3 harmonic 0.25 .. 32 |
| 10 | Formant | - | formant width | formant offset, bipolar |
| 11 | Comb | 0 Saw, 1 Squ, 2 Tri, 3 Sin, 4 Noise | feedback | comb pitch 0 .. +4 octaves |
| 12 | Noise | - | rate (higher is slower) | colour LPF .. HPF, bipolar |
| 13 | PCM+Comb | pool entry 0–15: click WAVE to load a sample | feedback | comb pitch 0 .. +4 octaves |
| 14 | Audio In+Comb | not possible: a machine gets no audio input; sample the input and use PCM+Comb (silent) | | |
| 15 | PCM+WS | pool entry 0–15: click WAVE to load a sample | shape depth | character, Type1 (0) .. Type2 (127) |

Pitch controls: +-47 is +-1 octave and +-63 +-2 octaves; 0 .. 127 pitches have 31 steps per octave (127 is four).

**Not measured yet** (taken from the manual, to be checked against recordings of the original): the order of TYPE, the exact
first m7(b5) chord, the curves of detune, glide time, harmonics, formant frequencies and comb feedback.

## The other pages (conversion table, a first version)

| original | Digitakt II |
| --- | --- |
| Filter TYPE LPF / HPF / BPF / BPF+ | FLTR: filter type |
| CUTOFF, RESONANCE | FLTR: FREQ, RESO |
| EG INT +-63 | FLTR: ENV DEPTH |
| DRIVE | AMP: overdrive |
| EG TIME, AMP EG (decay / hold) | AMP: DECAY, and FLTR envelope DECAY |
| MOD TYPE, DEST, SPEED, DEPTH, BPM SYNC | LFO: WAVE, DEST (including ED1 and ED2), SPD, DEP, sync |
| SYNTH TUNE +-50 cents | TUNE fine |
| PAN, FX SEND | AMP: PAN; the track's FX sends |

## Checks

```sh
mise run module:check -- alexdorfler/freesynth --device dt2
pnpm exec vitest run --config vitest.host.config.ts --project module-rig modules/machine/alexdorfler/freesynth/tests/
```

The worst block costs about 8,900 of the 12,140 instructions a voice may use, so effects fit beside it. Unison stops at four voices:
five and six cost over 10,000 and left no room for an effect.

## Samples for PCM+Comb and PCM+WS

The original's PCM list is not copied: these two types play a sample of the module's own pool (16 entries) instead.

- **Pick:** turn WAVE to 0–15. A WAVE above 15 plays entry 15. An empty entry plays the nearest loaded one below it, else the one above.
- **Load:** click WAVE. The pool list opens. YES on an entry opens the file browser, YES on a file loads it, sets WAVE to that entry and returns to the page.
- **Play:** the whole sample loops. MIDI note 60 plays it at its own speed. A stereo sample plays its left channel.
- **Change:** a new WAVE or a newly loaded sample takes effect at the next note, as the sample slot does.
- **Page 2** with these two types shows the pool entry of WAVE (dotted: empty) and its waveform. A click on WAVE opens the pool list there too.
- **Single-cycle waves** (one period per file) play like an oscillator. Longer samples play like a looped PCM wave.

## Presets

Press knob B (TYPE): a list of the presets opens, in two pages (the firmware's list takes at most 32 rows): the last row, MORE PRESETS, turns to presets 31 to 47, and FIRST PRESETS turns back. YES sets the six controls; the track's FLTR, AMP and LFO pages stay as they are. None uses PCM+COMB or PCM+WS,
so all sound without a loaded sample. FORMANT carries some DC on high notes, so FORMANT VOX is meant for low and middle notes.

| # | Preset | TYPE | WAVE | ED1 | ED2 | GLID | LEV |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | FAT SAW | 3 | 1 | 40 | 64 | 0 | 100 |
| 1 | FIFTH LEAD | 0 | 1 | 50 | 91 | 20 | 75 |
| 2 | OCTAVE BASS | 1 | 1 | 64 | 17 | 0 | 100 |
| 3 | MINOR CHORD | 2 | 0 | 40 | 64 | 0 | 90 |
| 4 | MAJ7 PAD | 2 | 2 | 24 | 80 | 0 | 100 |
| 5 | RING BELL | 4 | 18 | 100 | 83 | 0 | 100 |
| 6 | SYNC SCREAM | 5 | 0 | 30 | 70 | 0 | 100 |
| 7 | VPM KEYS | 6 | 3 | 40 | 54 | 0 | 100 |
| 8 | GROWL | 7 | 0 | 80 | 64 | 0 | 100 |
| 9 | CROSS METAL | 8 | 3 | 70 | 90 | 0 | 100 |
| 10 | ADD ORGAN | 9 | 3 | 54 | 73 | 0 | 100 |
| 11 | FORMANT VOX | 10 | 0 | 60 | 70 | 0 | 80 |
| 12 | COMB STRING | 11 | 0 | 110 | 0 | 0 | 100 |
| 13 | WIND | 12 | 0 | 10 | 40 | 0 | 100 |
| 14 | SUB GLIDE | 0 | 3 | 0 | 64 | 60 | 100 |
| 15 | DETUNE DUAL | 1 | 0 | 64 | 65 | 0 | 100 |
| 16 | ACID SAW | 0 | 0 | 20 | 64 | 30 | 100 |
| 17 | THIN PULSE | 0 | 1 | 90 | 64 | 0 | 90 |
| 18 | HOOVER | 3 | 1 | 90 | 64 | 40 | 100 |
| 19 | SINE UNISON | 3 | 13 | 30 | 64 | 0 | 100 |
| 20 | SEVENTH CHORD | 2 | 0 | 16 | 64 | 0 | 90 |
| 21 | SUS CHORD | 2 | 1 | 112 | 90 | 0 | 85 |
| 22 | DIM STAB | 2 | 0 | 72 | 40 | 0 | 90 |
| 23 | RING LOW | 4 | 3 | 70 | 40 | 0 | 100 |
| 24 | SYNC SWEEP | 5 | 1 | 60 | 40 | 0 | 80 |
| 25 | VPM BASS | 6 | 0 | 45 | 54 | 0 | 100 |
| 26 | SOFT FOLD | 7 | 1 | 40 | 64 | 0 | 100 |
| 27 | CROSS BELL | 8 | 18 | 90 | 100 | 0 | 100 |
| 28 | ADD BRIGHT | 9 | 0 | 54 | 65 | 0 | 100 |
| 29 | ADD BELL | 9 | 3 | 63 | 80 | 0 | 100 |
| 30 | COMB BELL | 11 | 1 | 100 | 31 | 0 | 127 |
| 31 | NOISE SNARE | 12 | 0 | 0 | 90 | 0 | 100 |
| 32 | SQUARE BASS | 0 | 1 | 0 | 64 | 0 | 100 |
| 33 | TRI LEAD | 0 | 2 | 30 | 111 | 15 | 90 |
| 34 | BREATHY SAW | 1 | 4 | 40 | 64 | 0 | 100 |
| 35 | SQUARE OCTAVES | 1 | 6 | 64 | 17 | 0 | 100 |
| 36 | MAJOR STAB | 2 | 1 | 0 | 64 | 0 | 90 |
| 37 | MIN7 PAD | 2 | 2 | 60 | 80 | 0 | 100 |
| 38 | AUG RISE | 2 | 0 | 100 | 64 | 0 | 90 |
| 39 | UNI SQUARE | 3 | 5 | 40 | 64 | 0 | 100 |
| 40 | UNI TRI PAD | 3 | 9 | 30 | 64 | 0 | 100 |
| 41 | RING TRI | 4 | 12 | 90 | 91 | 0 | 100 |
| 42 | SYNC PULSE | 5 | 1 | 30 | 100 | 0 | 90 |
| 43 | VPM BELL | 6 | 3 | 60 | 100 | 0 | 100 |
| 44 | HARD FOLD | 7 | 1 | 90 | 64 | 0 | 90 |
| 45 | CROSS BASS | 8 | 13 | 40 | 17 | 0 | 100 |
| 46 | COMB PLUCK | 11 | 4 | 100 | 40 | 0 | 100 |
| 47 | NOISE HAT | 12 | 0 | 0 | 120 | 0 | 90 |

