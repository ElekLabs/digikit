/* <dk/ui/widgets/playhead.h>: one line at a frame of a frame window, over the full height of the box it is given. The pixels are inverted (`invert_rect`), so the line is dark over the waveform
   and light over empty space, and nothing is cleared round it. It draws nothing for a frame outside the window or on a canvas with no `invert_rect`. Call it once for each voice: it keeps
   no state, takes the window and the frame, and knows no sample. The look is <dk/ui/metrics/playhead.h>. */
#ifndef DK_UI_WIDGETS_PLAYHEAD_H
#define DK_UI_WIDGETS_PLAYHEAD_H
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/ui/metrics/playhead.h>

/** The measurement. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_playhead_style {
    int32_t width; /**< the line's width in columns */
} dk_playhead_style;

/**
 * The stock style (<dk/ui/metrics/playhead.h>).
 * @return the measurement
 */
static inline dk_playhead_style dk_playhead_style_stock(void)
{
    dk_playhead_style s = {DK_PLAYHEAD_WIDTH};
    return s;
}

/**
 * Inverts the line of `frame` over the full height of the box.
 * @param c the box; NULL or a canvas without `invert_rect` draws nothing
 * @param window the visible frames and the box's columns; NULL draws nothing
 * @param frame the frame to mark; outside the window nothing is drawn
 * @param style the measurement; NULL for the stock style
 */
static inline void dk_playhead_draw(const dk_canvas *c, const dk_frame_window *window,
                                    uint32_t frame, const dk_playhead_style *style)
{
    dk_playhead_style stock;
    int32_t x, x1;
    if (!c || !window || !c->invert_rect || window->columns < 2 || !c->height ||
        !dk_frame_window_contains(window, frame))
        return;
    if (!style) {
        stock = dk_playhead_style_stock();
        style = &stock;
    }
    x = dk_frame_window_column(window, frame);
    x1 = x + style->width - 1;
    if (x1 > (int32_t)window->columns - 1)
        x1 = (int32_t)window->columns - 1;
    c->invert_rect(c, x, 0, x1, (int32_t)c->height - 1);
}
#endif
