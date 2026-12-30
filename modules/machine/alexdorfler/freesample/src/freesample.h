/* alexdorfler/freesample: the parameter words, shared by src/module.c and the DSP (src/dsp/freesample.s reads them by position).
   A released parameter keeps its word: projects store the values by slot. The controls are those of a classic groovebox sample part, in its
   ranges: a bipolar value v (-63 .. +63) is stored as v + 64 (1 .. 127). */
#ifndef FREESAMPLE_H
#define FREESAMPLE_H

/* Words 0 .. 3 sit on knobs B C E F. Knob A stays the stock TUNE, D the firmware's sample slot (the sample that plays: the track's entry of the
   stock-slot table), H the stock LEV (the part's LEVEL). */
#define FSMP_P_PITCH 0 /* -63 .. +63 (stored + 64): +-6 one semitone, +-39 one octave, +-63 two octaves (the original's table) */
#define FSMP_P_START 1 /* START POINT, 0 .. 127 over the whole sample */
#define FSMP_P_REV 2   /* REVERSE: 0 off, 1 on */
#define FSMP_P_GLIDE 3 /* GLIDE 0 .. 127: the time a new note's pitch takes to arrive; 0 is none */
#define FSMP_P_COUNT 4

#define FSMP_D_PITCH 64
#define FSMP_D_START 0
#define FSMP_D_REV 0
#define FSMP_D_GLIDE 0

#endif
