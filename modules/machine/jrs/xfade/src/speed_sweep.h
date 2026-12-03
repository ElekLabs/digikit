/* speed_sweep.h: where a turn of SPEED goes (src/speed_sweep.c): the pure order of the free values and the bar lengths, without the SDK. */
#ifndef XFADE_SPEED_SWEEP_H
#define XFADE_SPEED_SWEEP_H
#include <stdint.h>
#include "xfade_params.h"

#define XFADE_BARS 6 /* codes 0 .. 5: 8, 4, 2, 1, 1/2, 1/4 bars */
/* The top of a plain turn: the last free word, shown +57. */
#define XFADE_FREE_TOP (((XFADE_SPEED_SYNC - 1) << 8) | 0x7f)
/* A plain step of at most one unit stops on a bar length it passes; a faster one passes it. */
#define XFADE_SWEEP_SNAP 256

/* `stops[c]` is the free word whose speed bar length c plays now (any value: those outside 0 .. XFADE_FREE_TOP - 1 are not in the sweep), in
   speed order (stops[c + 1] = stops[c] + 8192); 0 when no region is known. A bar length in the sweep sits between its word w and w + 1. */
/* The plain turn: the free value `delta` from `raw`, or a bar length in the sweep that the step passes or reaches (|delta| <= XFADE_SWEEP_SNAP). From
   a bar length in the sweep the turn counts from its place; from one outside it (or with no region known) any turn goes to the nearest end of the
   free range (the top without a region). */
int32_t xfade_sweep_plain(int32_t raw, int32_t delta, const int32_t *stops);
/* The FUNC step: the next bar length in the turn's direction whose speed lies within 0.25x .. 4x (word 0 .. 0x8000), the value itself at the end.
   Without stops, the bar lengths in order, entered at one bar. */
int32_t xfade_sweep_func(int32_t raw, int32_t delta, const int32_t *stops);
#endif
