/**
 * @file dk/ui/widgets/playhead.h
 * The playhead is a vertical line that shows the play position in a waveform.
 *
 * Use it on your own waveform plot, or give the frame to `dk_waveform_draw`. Call `dk_playhead_draw` one time for each voice. The line inverts the pixels, so you can see it on the peaks and on the empty space.
 */
#ifndef DK_UI_WIDGETS_PLAYHEAD_H
#define DK_UI_WIDGETS_PLAYHEAD_H
/* For maintainers: the stock line is finding 207 section 6. The drawing is in runtime/apps/ui-components/src/playhead.c, in the system package. */
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/ui/metrics/playhead.h>

/** The smallest `size` that a `dk_playhead_style` can have. It never changes. */
enum { DK_PLAYHEAD_STYLE_SIZE_V1 = 8 };

/** The measurements of the playhead. Get the stock values with `dk_playhead_style_stock`, change the fields that you need, and give the struct to `dk_playhead_draw`. */
typedef struct dk_playhead_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_playhead_style_stock` sets it; do not change it */
    int32_t width; /**< the width of the line in columns */
} dk_playhead_style;

/**
 * Returns the style of the stock playhead, 1 column wide.
 * @return the style
 */
static inline dk_playhead_style dk_playhead_style_stock(void)
{
    return (dk_playhead_style){(uint32_t)sizeof(dk_playhead_style), DK_PLAYHEAD_WIDTH};
}

/**
 * Draws the playhead at `frame`, over the full height of the box `c`.
 * @param c the box of the plot; NULL or a canvas without an `invert_rect` call draws nothing
 * @param window the visible frames and the number of columns; NULL, or fewer than 2 columns, draws nothing
 * @param frame the frame to mark; outside the window, nothing is drawn
 * @param style the measurements; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.6
 */
void dk_playhead_draw(const dk_canvas *c, const dk_frame_window *window, uint32_t frame,
                      const dk_playhead_style *style);
#endif
