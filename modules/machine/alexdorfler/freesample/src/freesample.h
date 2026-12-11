/* alexdorfler/freesample: the parameter words, shared by src/module.c and the DSP (src/dsp/freesample.s reads them by position).
   A released parameter keeps its word: projects store the values by slot. */
#ifndef FREESAMPLE_H
#define FREESAMPLE_H

/* Words 0 .. 4 sit on knobs B C E F G. Knob H stays the stock LEV. */
#define FSMP_P_SMP 0   /* pool entry 0 .. 15, latched at the note-on */
#define FSMP_P_TUNE 1  /* 64 plays the note unchanged, each unit is 3/8 semitone: -24 .. +23.6 */
#define FSMP_P_START 2 /* first frame, 0 .. 127 over the whole sample */
#define FSMP_P_PLAY 3  /* 0 REV, 1 REV.L, 2 FWD.L, 3 FWD (the stock order) */
#define FSMP_P_GRIT 4  /* 0 clean; up: lower sample rate, fewer bits and a soft drive */
#define FSMP_P_COUNT 5

#define FSMP_D_SMP 0
#define FSMP_D_TUNE 64
#define FSMP_D_START 0
#define FSMP_D_PLAY 3
#define FSMP_D_GRIT 0

#endif
