// jrs/xfade: the page-2 playhead's DSP half, included by src/dsp/xfade.s. It needs the track word of the SDK
// (sdk/dsp/contract/dk_track_word.inc, runtime 0.13.3): the render stores the cursor + 1 with DK_TRACK_WORD_STORE under XFADE_PLAYHEAD.
// For an SDK without the track word, empty this file (or drop it with its #include line) and drop src/playhead.c and src/playhead.h: the
// module then builds and plays without a playhead.
#define XFADE_PLAYHEAD
#include "dsp/contract/dk_track_word.inc"
