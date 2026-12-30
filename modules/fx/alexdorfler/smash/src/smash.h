// alexdorfler/smash: the parameter words and the type numbers, shared by src/module.c and src/dsp/smash.s.
// Only `//` comments on their own line and decimal `#define`s (the SHARC+ assembler keeps a trailing comment in the macro text).

// Parameter words p0 .. p5: the type (the knob divided by 6) and the amount (0 .. 1) of each of the three slots; p6: the band, 0 .. 3.
#define SMASH_FX1_WORD 0
#define SMASH_AMT1_WORD 1
#define SMASH_FX2_WORD 2
#define SMASH_AMT2_WORD 3
#define SMASH_FX3_WORD 4
#define SMASH_AMT3_WORD 5
#define SMASH_BAND_WORD 6
#define SMASH_KNOBS 7
// The types. Saved kits hold these numbers: never renumber them.
#define SMASH_T_OFF 0
#define SMASH_T_GAIN 1
#define SMASH_T_SOFT 2
#define SMASH_T_HARD 3
#define SMASH_T_FUZZ 4
#define SMASH_T_HALF 5
#define SMASH_T_FULL 6
#define SMASH_T_PHASE 7
#define SMASH_T_FLANG 8
#define SMASH_T_FLANGW 9
#define SMASH_T_RING 10
#define SMASH_T_RINGW 11
// 12 .. 20: low, band and high pass, each with Q 0.5, 3 and 10.
#define SMASH_T_FILTER 12
#define SMASH_T_LAST 20
