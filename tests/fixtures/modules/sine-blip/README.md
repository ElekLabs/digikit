# SINE-BLIP (test)

The machine of `test/sine` with a short voice: it ends after 80 ms (3840 samples), less than one step (125 ms) of a 2 s pass of 16 steps. Tests that count which steps of a sequenced pass sound select it instead of `test/sine`, whose voice rings 2 s (the whole pass). The DSP is `test/sine`'s source built with `SN_LIMIT` lowered (`src/dsp/sine-blip.s`); `test/sine` is unchanged.
