/* The one proportion of the sample code: frames to columns (frame_window.c), and the view and the markers of the sample viewport (viewport.c). */
#ifndef DK_SDK_SAMPLE_FRACTION_H
#define DK_SDK_SAMPLE_FRACTION_H
#include <stdint.h>

/** `value * n / d`, rounded down, exact and without a 64-bit product, for `d >= 1`. The result is taken modulo 2^32; the callers keep it within a frame or a column count. */
uint32_t dk_sample_fraction(uint32_t value, uint32_t n, uint32_t d);

#endif
