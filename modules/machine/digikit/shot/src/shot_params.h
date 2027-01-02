#ifndef SHOT_PARAMS_H
#define SHOT_PARAMS_H
// SHOT parameter words, shared by src/module.c and the voices (src/voice/dsp/shot.s, src/voice/peer/shot.c).
// A voice reads the words in this order (R12 points at them on the SHARC).
#define SHOT_P_SMP 0
#define SHOT_P_START 1
#define SHOT_P_END 2
#define SHOT_P_PLAY 3
#define SHOT_P_PITCH 4
#define SHOT_P_LOOP 5
#define SHOT_P_XFD 6
#define SHOT_P_COUNT 7
// The defaults (UI units): the `default` of the parameters in src/module.c and the `shot_defaults` of the peer voice.
#define SHOT_D_SMP 0
#define SHOT_D_START 0
#define SHOT_D_END 127
#define SHOT_D_PLAY 3
#define SHOT_D_PITCH 64
#define SHOT_D_LOOP 0
#define SHOT_D_XFD 0
/* START stays at least this many raw words below END, and END above START (`above` and `min_gap` of its entry; a word is unit << 8, so 16 is 1/16 of a unit).
   Both voices play frame_of(START) .. frame_of(END), and for an END at or before START (a p-lock, LFO or CC
   can set that) the piece between them, never shorter than this gap and 2 frames (src/shot_piece.h); a loop needs two frames. A gap of g words is about frames * g / SHOT_WORD_SPAN frames
   (rounding can take one off): with 16 that is 2 frames for a sample of 4064 frames (85 ms at 48 kHz) and 24 frames for one second, so every sample a loop is used on keeps a
   region the voices play. A whole unit (256) would be a 127th of the sample and stop a zoomed page from closing a region on a long one; the gap cannot guarantee two frames for
   a sample shorter than the 85 ms, whatever its size (the words have no finer frame). */
#define SHOT_MIN_GAP_RAW 16
#endif
