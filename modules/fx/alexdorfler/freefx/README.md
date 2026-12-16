# Freefx

One effect processor of a classic groovebox, for the master or a send. TYPE picks the effect, EDIT1 and EDIT2 are its two controls, MIX blends dry
and wet. TYPE is the knob divided by 8.

| TYPE knob | Effect | EDIT1 | EDIT2 |
| --- | --- | --- | --- |
| 0 | Reverb | time, 0.3 to 10 s | level |
| 8 | BPM sync delay | not written yet: passes the input | |
| 16 | Short delay | time, 1 to 168 ms | depth and feedback |
| 24 | Mod delay | not written yet | |
| 32 | Grain shifter | not written yet | |
| 40 | Chorus/flanger | speed (0 stops) | chorus to flanger |
| 48 | Phaser | speed (0 stops) | depth |
| 56 | Ring mod | frequency, 20 Hz to 5 kHz | balance |
| 64 | Talking mod | vowel, a-e-i-o-u | formant pitch, 64 is neutral |
| 72 | Pitch shifter | two octaves down to two up, 64 is off | balance |
| 80 | Compressor | sensitivity | attack |
| 88 | Distortion | gain | level |
| 96 | Decimator | sampling frequency, 48 kHz down to 750 Hz | bits, 16 down to 2 |
| 104 | EQ | low gain, 64 is flat | high gain, 64 is flat |
| 112 | LPF | cutoff | resonance |
| 120 | HPF | cutoff | resonance |

The ranges follow the printed manual of the original; the curves in between are our own choice. Nothing was measured on an original.

The sound checks are `tests/rig/freefx.toml`; `pnpm nx:pilot run alexdorfler/freefx:test-dsp` runs them.
