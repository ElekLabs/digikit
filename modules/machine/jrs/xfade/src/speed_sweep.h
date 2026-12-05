/* speed_sweep.h: where a turn of SPEED goes (src/speed_sweep.c): the pure order of the free values and the bar lengths, without the SDK. */
#ifndef XFADE_SPEED_SWEEP_H
#define XFADE_SPEED_SWEEP_H
#include <stdint.h>
#include "xfade_params.h"

#define XFADE_BARS 6 /* codes 0 .. 5: 8, 4, 2, 1, 1/2, 1/4 bars */
/* The top of a plain turn: the last free word, shown +57. */
#define XFADE_FREE_TOP (((XFADE_SPEED_SYNC - 1) << 8) | 0x7f)
/* The free words of the slowest and the fastest speed a bar length plays (src/dsp/speed.inc clamps its factor to them): 0.125x and 8x,
   0x4000 -+ 3 octaves of 8192. A bar length within XFADE_SYNC_EDGE words of them (0.14 % of the speed) is in range: the DSP plays it at the end. */
#define XFADE_SYNC_LO (0x4000 - 3 * 8192)
#define XFADE_SYNC_HI (0x4000 + 3 * 8192)
#define XFADE_SYNC_EDGE 16
/* A plain step of at most one unit stops on a bar length it passes; a faster one passes it. */
#define XFADE_SWEEP_SNAP 256

/* `stops[c]` is the free word whose speed bar length c plays now (any value: those outside 0 .. XFADE_FREE_TOP - 1 are not in the sweep), in
   speed order (stops[c + 1] = stops[c] + 8192); 0 when no region is known. A bar length in the sweep sits between its word w and w + 1. */
/* The plain turn: the free value `delta` from `raw`, or a bar length in the sweep that the step passes or reaches (|delta| <= XFADE_SWEEP_SNAP). From
   a bar length in the sweep the turn counts from its place; from one outside it (or with no region known) any turn goes to the nearest end of the
   free range (the top without a region). */
int32_t xfade_sweep_plain(int32_t raw, int32_t delta, const int32_t *stops);
/* The FUNC step: the next stop in the turn's direction: a bar length whose speed lies within 0.125x .. 8x (word XFADE_SYNC_LO .. XFADE_SYNC_HI), or 0 (the free word
   0x4000, no stretch) in its speed order among them; the value itself at the end. Without stops, the bar lengths in order, entered at one bar. */
int32_t xfade_sweep_func(int32_t raw, int32_t delta, const int32_t *stops);
/* Where the knob shows `raw`: a free value at itself, a bar length at its word (the free value just below its place), one outside the free range at
   the nearest end; without stops at the top. 0 .. XFADE_FREE_TOP. */
int32_t xfade_sweep_place(int32_t raw, const int32_t *stops);
#endif
