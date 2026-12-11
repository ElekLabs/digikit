# Freesynth

**Category:** machines  **Devices:** Digitakt II 1.17; Digitone II 1.12  **Status:** experimental (rig only)  **Kind:** run-time module (`.dkm`)

A groovebox synth voice: twelve oscillator types, each with one EDIT control, and a built-in modulation that picks a destination and a
shape. It runs before the track's FLTR, AMP and LFO pages, so the stock filter, envelopes and LFOs shape it as they would a sample.
TUNE and LEV stay the stock knobs.

| knob | does |
| --- | --- |
| **WAVE** | the oscillator type (table below) |
| **EDIT** | the type's timbre control |
| **MOD** | the modulation type: destination x shape (table below) |
| **SPD** | the modulation rate, 0.05 to 51 Hz; for EG the decay, from about 2.5 s down to a few milliseconds |
| **DEP** | the modulation amount, bipolar: 64 is none |

| WAVE | type | EDIT |
| --- | --- | --- |
| 0 | saw | level of a square one octave down |
| 1 | pulse | width, 50 % to 5 % |
| 2 | triangle | wave folder |
| 3 | sine | wave folder |
| 4 | dual saw | second saw 0 to 3 % higher |
| 5 | dual square | second square 0 to 3 % higher |
| 6 | sync | slave ratio 1 to 8 |
| 7 | ring | modulator ratio 0.5 to 8 |
| 8 | FM 1:1 | index |
| 9 | FM 2:1 | index |
| 10 | noise | colour, dark to open |
| 11 | unison saw | spread of three saws, up to +-2 % |

| MOD | destination | shape |
| --- | --- | --- |
| 0 to 4 | pitch, +-24 semitones | saw, square, triangle, S&H, EG |
| 5 to 9 | EDIT | saw, square, triangle, S&H, EG |
| 10 to 14 | amp | saw, square, triangle, S&H, EG |

The oscillators and the modulation restart with each note, so a bass line hits the same way every time; the EG falls from the note-on.
Saws and pulses are band-limited (polyBLEP); sync, ring and FM are plain.

Try **WAVE** 6 (sync) with **MOD** 7 (EDIT, triangle), a slow **SPD** and **DEP** at 100 for the classic sweeping sync lead, or **WAVE** 0 with
**MOD** 4 (pitch, EG), a fast **SPD** and **DEP** at 90 for a zap bass.

Cost: one voice per track. The modulation runs once per block (1,500 Hz).

```sh
mise run module:check -- alexdorfler/freesynth
pnpm exec vitest run --config vitest.host.config.ts --project module-rig modules/machine/alexdorfler/freesynth/tests/
mise run module:pack -- alexdorfler/freesynth --device dt2
```
