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

/* Internal: value * n / d without a 64-bit product. */
static inline uint32_t dk_frame_fraction(uint32_t value, uint32_t n, uint32_t d)
{
    while (n && (value % d) > UINT32_MAX / n && d > 1) {
        value >>= 1;
        d >>= 1;
    }
    return (value / d) * n + (value % d) * n / d;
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
 * The column a frame is drawn in: a frame before the window is column 0 and one after it the last column.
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
    return (int32_t)dk_frame_fraction(frame - w->first, w->columns - 1, span);
}

/**
 * The first frame of a column: the frames of column x are from here up to the first frame of column x + 1.
 * @param w the window
 * @param column a column, 0 to columns
 * @return the frame
 */
static inline uint32_t dk_frame_window_frame(const dk_frame_window *w, uint32_t column)
{
    return w->first + dk_frame_fraction(w->span ? w->span : 1, column, w->columns ? w->columns : 1);
}
#endif
