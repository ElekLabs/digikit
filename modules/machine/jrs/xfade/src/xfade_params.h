#ifndef XFADE_PARAMS_H
#define XFADE_PARAMS_H
// XFADE parameter words, shared by src/module.c and src/dsp/xfade.s.
// The DSP reads the words in this order (R12 points at them). Word w is stored on the w-th DT2 knob B C E F G, so PLAY, XFD, STRT, LEN
// and SPEED sit on their own knobs. A is the stock TUNE, folded into the voice's pitch; D is the stock SAMP (the sample slot the DSP reads
// from the frame, src/dsp/stock_sample.inc) and H the stock LEV.
#define XFADE_P_PLAY 0
#define XFADE_P_XFD 1
#define XFADE_P_START 2
#define XFADE_P_LEN 3
#define XFADE_P_SPEED 4
#define XFADE_P_COUNT 5
// SPEED: a fine value (dk_param_fine: the raw word, unit * 256, moves in 1/256 steps). Below XFADE_SPEED_SYNC it is free: word 0x4000 + w plays at
// 2^(w / 8192) of the sample's speed (unit 64 + v at 2^(v / 32), 0.25x .. 3.5x); where it rounds to unit 64 (shown 0, word 0x3f80 .. 0x407f) the time stretch is off.
// Units XFADE_SPEED_SYNC .. 127 are synced (src/dsp/speed.inc): the loop region lasts 8, 4, 2, 1, 1/2, 1/4 bars at the tempo. FUNC + turn snaps to
// them (src/speed.c); the stored value is the bar length, so it follows the tempo and START and LEN.
#define XFADE_SPEED_ZERO 64
#define XFADE_SPEED_SYNC 122
// The page word (sdk/dsp/contract/dk_page_word.inc) that holds the tempo, BPM x 120, for the DSP (src/speed.c).
#define XFADE_PW_TEMPO 7
// The page word that holds XFADE_MAPS_ON once the DSP's onset-map directory is written (src/map.c): the stretch reads the directory only then.
#define XFADE_PW_MAPS 6
#define XFADE_MAPS_ON 0x584d4150
#endif
