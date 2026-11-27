#ifndef XFADE_PARAMS_H
#define XFADE_PARAMS_H
// XFADE parameter words, shared by src/module.c and src/dsp/xfade.s.
// The DSP reads the words in this order (R12 points at them). Word w is stored on the w-th DT2 knob B C E F G H, so PLAY, XFD, STRT, LEN
// and SPEED sit on their own knobs and SAMP (shown on D) on H. A is the stock TUNE, folded into the voice's pitch; the page draws a
// stock-looking LEV on H.
#define XFADE_P_PLAY 0
#define XFADE_P_XFD 1
#define XFADE_P_START 2
#define XFADE_P_LEN 3
#define XFADE_P_SPEED 4
#define XFADE_P_SAMP 5
#define XFADE_P_COUNT 6
// SPEED: unit 64 (word 16384) is 0, time stretch off; unit 64 + v plays at 2^(v / 32) of the sample's speed, v -64 .. +63.
#define XFADE_SPEED_ZERO 64
#endif
