#ifndef XFADE_PARAMS_H
#define XFADE_PARAMS_H
// XFADE parameter words, shared by src/module.c and src/dsp/xfade.s.
// The DSP reads the words in this order (R12 points at them). Word w is stored on the w-th DT2 knob B C E F G H, so PLAY, XFD, STRT and LEN
// sit on their own knobs, SMP (shown on D) on G and PITCH (shown on A as TUNE) on H. The page draws a stock-looking LEV on H.
#define XFADE_P_PLAY 0
#define XFADE_P_XFD 1
#define XFADE_P_START 2
#define XFADE_P_LEN 3
#define XFADE_P_SMP 4
#define XFADE_P_PITCH 5
#define XFADE_P_COUNT 6
#endif
