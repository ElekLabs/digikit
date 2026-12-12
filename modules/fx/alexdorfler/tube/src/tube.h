// alexdorfler/tube: the parameter words of the effect, shared by src/module.c and src/dsp/tube.s.
// Only `//` comments on their own line and decimal `#define`s: the SHARC+ assembler keeps a trailing comment in the
// macro text and upper-cases it.

// Parameter word p0: GAIN, the drive into the valve, 0 .. 1.27.
#define TUBE_GAIN_WORD 0
// Parameter word p1: LEVEL, the output, 0 .. 1.27.
#define TUBE_LEVEL_WORD 1
// Parameter words the effect reads.
#define TUBE_KNOBS 2
