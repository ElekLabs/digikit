/**
 * @file dk/sample/frame_window.h
 *
 * A frame window is the part of a sample that a plot shows.
 *
 * Use it to find the column of a frame, for example to draw a marker or a playhead. You give the first visible frame, the number of visible frames and the plot width.
 * The sample viewport (<dk/ui/controls/sample_viewport.h>) gives its view as this type. The functions use no sample data and no canvas.
 */
#ifndef DK_SAMPLE_FRAME_WINDOW_H
#define DK_SAMPLE_FRAME_WINDOW_H
/* For maintainers: this header is the one owner of the frames-to-columns rule; the widgets that draw at a frame (<dk/ui/widgets/peaks.h>, range_markers.h, playhead.h) use it. The two
   conversions are in the system package (runtime/apps/ui-components/src/frame_window.c). */
#include <stdint.h>

/** The visible frames of a sample and the columns they are drawn in. */
typedef struct dk_frame_window {
    uint32_t first; /**< the first visible frame */
    uint32_t
        span; /**< the number of visible frames: the window is `first` to `first + span`; 0 counts as 1 */
    uint32_t columns; /**< the plot width in columns */
} dk_frame_window;
_Static_assert(sizeof(dk_frame_window) == 12, "dk_frame_window layout");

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
 * Returns the column of a frame: `(frame - first) * (columns - 1) / span`, rounded down. A frame before the window gives 0, one after it the last column.
 * @param w the window
 * @param frame a frame of the sample
 * @return the column, 0 to `columns - 1`; 0 when there are fewer than 2 columns
 */
int32_t dk_frame_window_column(const dk_frame_window *w, uint32_t frame);

/**
 * Returns the first frame of a column when the window is cut into `columns` equal parts: `first + span * column / columns`.
 * The frames of column x go from this frame up to the first frame of column x + 1. It is not the inverse of `dk_frame_window_column`.
 * @param w the window
 * @param column a column, 0 to `columns`
 * @return the frame
 */
uint32_t dk_frame_window_frame(const dk_frame_window *w, uint32_t column);
#endif
