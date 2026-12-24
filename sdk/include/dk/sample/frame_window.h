/* <dk/sample/frame_window.h>: which frames of a sample are visible, the one owner of that rule. A window is `columns` columns over the frames `first ..= first + span` (both ends inside
   the sample, so a marker at the last frame is visible). Pure data and pure functions: no sample, no canvas, no device. The sample viewport (<dk/ui/controls/sample_viewport.h>)
   gives its view as this type, and the widgets that draw something at a frame (<dk/ui/widgets/peaks.h>, range_markers.h, playhead.h) place it with `dk_frame_window_column`; nothing
   else converts between frames and columns. */
#ifndef DK_SAMPLE_FRAME_WINDOW_H
#define DK_SAMPLE_FRAME_WINDOW_H
#include <stdint.h>

/** The visible frames of a sample and the columns they are drawn in. */
typedef struct dk_frame_window {
    uint32_t first; /**< the first visible frame */
    uint32_t span;  /**< the visible frames; the window is first ..= first + span; 0 is read as 1 */
    uint32_t columns; /**< the columns the window is drawn in (the plot width) */
} dk_frame_window;
_Static_assert(sizeof(dk_frame_window) == 12, "dk_frame_window layout");

/* Internal: floor(value * n / d), exact, in 32 bits, for d >= 1 and any n (the result is taken modulo 2^32; the callers keep it within a frame count or a column count). The quotient
   q = value / d and the remainder r = value % d are taken apart: q * n is one product, and r * n / d is built from the bits of n, top first, doubling a quotient and a remainder that both
   stay below d (a doubling that would pass 2^32 is compared as rem >= d - rem) and adding r for each set bit. There is no 64-bit product and no rounding: this is the algorithm of `fraction`
   in packages/dkcontrols/src/sample_viewport.rs, step for step (one rule in two spellings, since an inline header cannot call the crate), and both are tested against the 64-bit product. */
static inline uint32_t dk_frame_window_scale(uint32_t value, uint32_t n, uint32_t d)
{
    uint32_t q = value / d, r = value % d, hi = 0, rem = 0;
    int bit = 32;
    while (bit > 0 && !((n >> (bit - 1)) & 1u))
        bit--;
    while (bit > 0) {
        uint32_t carry;
        bit--;
        carry = rem >= d - rem;
        rem = carry ? rem - (d - rem) : rem + rem;
        hi = (hi << 1) + carry;
        if ((n >> bit) & 1u) {
            carry = r >= d - rem;
            rem = carry ? r - (d - rem) : rem + r;
            hi += carry;
        }
    }
    return q * n + hi;
}

/**
 * Tells whether a frame is visible.
 * @param w the window
 * @param frame a frame of the sample
 * @return 1 when `first <= frame <= first + span`, else 0
 */
static inline int dk_frame_window_contains(const dk_frame_window *w, uint32_t frame)
{
    return frame >= w->first && frame - w->first <= (w->span ? w->span : 1);
}

/**
 * The column a frame is drawn in: a frame before the window is column 0 and one after it the last column. Exact for any number of columns: the column is floor((frame - first) * (columns - 1) / span).
 * @param w the window
 * @param frame a frame of the sample
 * @return the column, 0 to columns - 1 (0 when the window has no column)
 */
static inline int32_t dk_frame_window_column(const dk_frame_window *w, uint32_t frame)
{
    uint32_t span = w->span ? w->span : 1;
    if (w->columns < 2 || frame < w->first)
        return 0;
    if (frame - w->first > span)
        return (int32_t)w->columns - 1;
    return (int32_t)dk_frame_window_scale(frame - w->first, w->columns - 1, span);
}

/**
 * The first frame of a column: the frames of column x are from here up to the first frame of column x + 1.
 * @param w the window
 * @param column a column, 0 to columns
 * @return the frame
 */
static inline uint32_t dk_frame_window_frame(const dk_frame_window *w, uint32_t column)
{
    return w->first +
           dk_frame_window_scale(w->span ? w->span : 1, column, w->columns ? w->columns : 1);
}
#endif
