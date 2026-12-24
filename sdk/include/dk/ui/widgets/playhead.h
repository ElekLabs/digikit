/* <dk/ui/widgets/playhead.h>: one line at a frame of a frame window, over the full height of the box it is given. The pixels are inverted (`invert_rect`), so the line is dark over the waveform
   and light over empty space, and nothing is cleared round it. It draws nothing for a frame outside the window or on a canvas with no `invert_rect`. Call it once for each voice: it keeps
   no state, takes the window and the frame, and knows no sample. The look is <dk/ui/metrics/playhead.h>.
   The drawing is the system package's (runtime/apps/ui-components/src/playhead.c): `dk_playhead_draw` is an import. */
#ifndef DK_UI_WIDGETS_PLAYHEAD_H
#define DK_UI_WIDGETS_PLAYHEAD_H
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/ui/metrics/playhead.h>

/** The size of the first version of `dk_playhead_style`: the least `size` it may have. Never changes. */
enum { DK_PLAYHEAD_STYLE_SIZE_V1 = 8 };

/** The measurement. Plain data: copy the stock value, change a field, pass it. It crosses into the system package, so `size` comes first (the growth rule is on `dk_param_row_style`). */
typedef struct dk_playhead_style {
    uint32_t size; /**< bytes of this struct, written by `dk_playhead_style_stock` */
    int32_t width; /**< the line's width in columns */
} dk_playhead_style;

/**
 * The stock style (<dk/ui/metrics/playhead.h>), with the `size` of this module's struct.
 * @return the stock measurement
 */
static inline dk_playhead_style dk_playhead_style_stock(void)
{
    return (dk_playhead_style){(uint32_t)sizeof(dk_playhead_style), DK_PLAYHEAD_WIDTH};
}

/**
 * Inverts the line of `frame` over the full height of the box. An import of the system package.
 * @param c the box; NULL or a canvas without `invert_rect` draws nothing
 * @param window the visible frames and the box's columns; NULL draws nothing
 * @param frame the frame to mark; outside the window nothing is drawn
 * @param style the measurement, made by `dk_playhead_style_stock`; NULL for the stock style
 */
void dk_playhead_draw(const dk_canvas *c, const dk_frame_window *window, uint32_t frame,
                      const dk_playhead_style *style);
#endif
