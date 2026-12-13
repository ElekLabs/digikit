// test/sine-blip: the DSP of test/sine with the end of its voice moved in to 3840 samples (80 ms at 48 kHz), so a hit ends well inside one step of a 2 s pass of 16 steps (125 ms).
#define SN_LIMIT 3840
#include "../../../sine/src/dsp/sine.s"
