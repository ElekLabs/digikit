/* alexdorfler/freesynth: the parameter words, shared by src/module.c and the DSP (src/dsp/freesynth.s reads them by position).
   A released parameter keeps its word: projects store the values by slot. All six take raw values 0 .. 127. */
#ifndef FREESYNTH_H
#define FREESYNTH_H

/* Words 0 .. 5 sit on knobs B C E F G H; knob A stays TUNE. */
#define FS_P_TYPE 0  /* oscillator type, 0 .. FS_TYPES - 1 */
#define FS_P_WAVE 1  /* the type's wave list, 0 .. FS_WAVES - 1 (a type with fewer waves holds at its last) */
#define FS_P_EDIT1 2 /* the type's first control */
#define FS_P_EDIT2 3 /* the type's second control; a bipolar one reads 64 as 0 */
#define FS_P_GLIDE 4 /* time to reach a new note's pitch; 0 is none */
#define FS_P_LEVEL 5

/* Types (TYPE)       WAVE                                   EDIT1           EDIT2
   0 WAVE FORM        Saw Pulse Tri Sin                      shape           osc 2 pitch (bipolar, 64 = osc 2 off)
   1 DUAL             20 pairs: osc 1 Saw Squ Tri Sin        balance         osc 2 pitch (bipolar)
                      x osc 2 Saw Squ Tri Sin Noise (index 5 a + b)
   2 CHORD            Saw Square Tri Sin                     chord (/ 8)     voicing -3 .. +3 (7 steps)
   3 UNISON           3..6 Saw, 3..6 Squ, 3..6 Tri, 3..6 Sin detune          osc 1 pitch (bipolar)
   4 RING MOD         20 pairs as DUAL                       ring depth      modulator pitch (bipolar)
   5 OSC SYNC         Saw Pulse Tri Sin                      slave shape     slave pitch 0 .. +4 octaves
   6 VPM              Saw Squ Tri Sin                        depth           modulator harmonic 0.25 .. 32
   7 WS               Type1 Type2                            shape depth     osc 2 pitch (bipolar, 64 = off)
   8 CROSS MOD        20 pairs as DUAL                       depth           modulator pitch (bipolar)
   9 ADDITIVE         Saw Squ Tri Sin                        osc 2 harmonic  osc 3 harmonic
   10 FORMANT         -                                      formant width   formant offset (bipolar)
   11 COMB            Saw Squ Tri Sin Noise                  feedback        comb pitch 0 .. +4 octaves
   12 NOISE           -                                      rate            colour LPF .. HPF (bipolar)
   13 PCM+COMB        pool entry 0 .. 15 (click: the pool list) feedback   comb pitch 0 .. +4 octaves
   14 AUDIO IN+COMB   silent: a machine has no audio input
   15 PCM+WS          pool entry 0 .. 15 (click: the pool list) shape depth character Type1 (0) .. Type2 (127) */
#define FS_TYPES 16
#define FS_WAVES 20

#define FS_D_TYPE 0
#define FS_D_WAVE 0
#define FS_D_EDIT1 0
#define FS_D_EDIT2 64
#define FS_D_GLIDE 0
#define FS_D_LEVEL 100

#endif
