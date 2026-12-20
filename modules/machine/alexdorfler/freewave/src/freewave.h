/* alexdorfler/freewave: the parameter words, shared by src/module.c and the DSP (src/dsp/freewave.s reads them by position).
   A released parameter keeps its word: projects store the values by slot. All are raw 0 .. 127 (<< 8). */
#ifndef FREEWAVE_H
#define FREEWAVE_H

/* Words 0 .. 5 sit on knobs B C E F G H; knob A stays TUNE. */
#define FW_P_TABLE 0 /* 8 x oscillator A's table + oscillator B's */
#define FW_P_POS 1   /* the place in both tables */
#define FW_P_WARP 2  /* the warp's amount; 0 is none */
#define FW_P_MODE 3  /* bits 0-2, 4 and 5 the warp (0 .. 7, 16 .. 23, 32 .. 39), bit 3 three detuned voices of A */
#define FW_P_OSCB 4  /* 0 off, 1 .. 63 detune up to 50 cents, 64 .. 127 an interval (/ 8) */
#define FW_P_MIX 5   /* below 64 noise, 64 none, above 64 the sub */
#define FW_P_COUNT 6

#define FW_TABLES 8
#define FW_FRAMES 6
#define FW_WARPS 24
#define FW_MODES 48

#define FW_D_TABLE 9 /* RESO + RESO */
#define FW_D_POS 48
#define FW_D_WARP 0
#define FW_D_MODE 0
#define FW_D_OSCB 12
#define FW_D_MIX 84

#endif
