/* alexdorfler/freesynth: the parameter words, shared by src/module.c and the DSP (src/dsp/freesynth.s reads them by position).
   A released parameter keeps its word: projects store the values by slot. */
#ifndef FREESYNTH_H
#define FREESYNTH_H

/* Words 0 .. 4 sit on knobs B C E F G. Knob H stays the stock LEV. */
#define FS_P_WAVE 0  /* oscillator type, 0 .. FS_WAVES - 1 */
#define FS_P_EDIT 1  /* the type's own timbre control, 0 .. 127 */
#define FS_P_MOD 2   /* modulation type: destination x shape, 0 .. FS_MODS - 1 */
#define FS_P_SPEED 3 /* modulation rate, or the EG's decay, 0 .. 127 */
#define FS_P_DEPTH 4 /* modulation amount, bipolar: 64 is none */

/* Oscillator types (WAVE). EDIT does:
   0 SAW   sub-octave square level      6 SYNC   slave ratio 1 .. 8
   1 PULS  pulse width 50 % .. 5 %      7 RING   modulator ratio 0.5 .. 8
   2 TRI   wave folder                  8 FM     index (modulator 1:1)
   3 SINE  wave folder                  9 FM2    index (modulator 2:1)
   4 DSAW  detune of the second saw    10 NOIS   colour, dark .. bright
   5 DSQR  detune of the second square 11 USAW   spread of three saws */
#define FS_WAVES 12

/* Modulation types (MOD) = destination * 5 + shape.
   Destinations: 0 PITCH (+-24 semitones), 1 EDIT, 2 AMP.
   Shapes: 0 SAW (falling), 1 SQUARE, 2 TRIANGLE, 3 S&H, 4 EG (decay from the note-on). */
#define FS_MODS 15

#define FS_D_WAVE 0
#define FS_D_EDIT 0
#define FS_D_MOD 0
#define FS_D_SPEED 64
#define FS_D_DEPTH 64

#endif
