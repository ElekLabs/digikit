# Tube

A valve stage for the Digitakt II master or a send. Its curve is measured: fitted to recordings of the 207 drum waves of a classic groovebox at
0, 50 and 100 % valve, aligned sample by sample (at most 1.6 % from the measured curve).

| Knob | Name | What it does |
| --- | --- | --- |
| GAIN | Valve amount, 0 .. 100 % | As on the original: 0 % is clean; up, quiet parts come up (x1.44 at 50 %, x1.76 at 100 %) and peaks are held softly. |
| LEV | Output level | 1.00 keeps the level of the original's output. |
| MIX | Dry / wet | The framework's blend. |

A click on GAIN (press the knob without turning it) lists 20 presets. YES sets GAIN, LEV and MIX: CLEAN, WARM TOUCH, GLUE, WARM BUS,
HALF BLEND, SUBTLE BLEND, LOUD BUS, QUIET DRIVE, FULL VALVE, HOT VALVE, PARALLEL HEAT, SEND WARMTH, BREATH, SOFT GLOW, TAPE FEEL, DRUM PUNCH, DRIVE BLEND, MAX GLUE, WARM BLEND and SEND HEAT (values in `src/module.c`). It needs
the fx service 0.10.1.

The curve is y = c tanh(k x), symmetric as measured, followed by a 10 Hz DC blocker.
