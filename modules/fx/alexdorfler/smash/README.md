# Smash

Three effect slots in a row for the Digitakt II master, on the whole signal or on one of three bands.

| Knob | Name | What it does |
| --- | --- | --- |
| FX1, FX2, FX3 | Type of a slot | See the table below. A click on FX1 (press the knob without turning it) lists 26 presets. |
| AMT1, AMT2, AMT3 | Amount of a slot | 0 .. 1 |
| BAND | What is processed | ALL, LOW (below 264 Hz), MID, HIGH (above 5 kHz). The other bands pass unchanged. |
| MIX | Dry / wet | The framework's blend. |

| Type | Amount |
| --- | --- |
| OFF | none |
| GAIN | -24 .. +24 dB, the middle is 0 dB |
| SOFT | soft clipper, u / (1 + \|u\|) with u = x / (1 - a / 2) |
| HARD | hard clipper at 0.5 - 0.4 sqrt(a) |
| FUZZ | hard clipper, the negative side at half the level |
| HALF, FULL | the negative half wave down to nothing, or folded up |
| PHASE | sine folding, 1 to 25 periods |
| FLANG, FLANGW | flanger of 0.2 Hz with feedback -0.8, half or all wet |
| RING, RINGW | ring modulator, 111 to 1114 Hz, half or all wet |
| LPF, BPF, HPF | state-variable filter, 20 Hz to 20 kHz, each with Q 0.5, 3 or 10 |

A DC blocker follows the slots. When the effect is switched on it passes the input for two blocks (1.3 ms) while it clears its delay lines.
It needs the fx service 0.10.1. It runs on the master only: the device has two send rows for module effects, which freefx and tube take.

The formulas are in `tests/gen_ref.py` in float64; `tests/rig/smash.toml` holds the DSP routine to them, 26 cases, to 3e-4 or better.
