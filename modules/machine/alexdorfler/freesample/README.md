# Freesample

A groovebox sampler voice for the Digitakt II: pick a pool sample, set its start, direction and pitch, and turn up GRIT for the colour of an
early sampler. The stock FLTR, AMP and LFO pages work as on any track. No samples ship with it: load your own WAVs into its 16-slot pool.

| Knob | Name | What it does |
| --- | --- | --- |
| B | SMP | Pool slot 0 .. 15. Click it to open the slot list and load a file. |
| C | TUNE | 64 is the note unchanged; 3/8 semitone per step (-24 .. +23.6). C4 plays the sample at its own speed. |
| E | STRT | Start point, 0 .. 127 over the whole sample. |
| F | PLAY | REV, REV.L, FWD.L, FWD. |
| G | GRIT | 0 is clean; up lowers sample rate (to 3 kHz) and bits (to about 6) and adds a soft drive. |
| H | LEV | The stock level. |

Modulation comes from the track LFOs: set the destination to TUNE, STRT, cutoff, volume or pan; BPM sync works as usual.
The pool, slot list and reader follow digikit/shot.
