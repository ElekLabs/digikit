/**
 * @file dk/ui/widgets/dotted_frame.h
 * A dotted frame is an outline of dots that marks an empty place.
 *
 * Use it where a cell holds nothing, for example an empty knob cell or an empty track cell. Give `dk_dotted_frame_draw` the rectangle. The corners stay dark.
 */
#ifndef DK_UI_WIDGETS_DOTTED_FRAME_H
#define DK_UI_WIDGETS_DOTTED_FRAME_H
/* For maintainers: the stock rule is finding 203 section 7 (the empty knob cell) and finding 211 (the unused track cell). */
#include <dk/platform/canvas.h>

/**
 * Draws the dotted outline of a rectangle: every second pixel of each edge, without the corners.
 * @param c the box to draw in; NULL or a canvas without a `fill_rect` call draws nothing
 * @param x the left column of the rectangle
 * @param y the top row of the rectangle
 * @param w the width in pixels
 * @param h the height in pixels
 */
static inline void dk_dotted_frame_draw(const dk_canvas *c, int32_t x, int32_t y, int32_t w,
                                        int32_t h)
{
    if (!c || !c->fill_rect)
        return;
    for (int32_t i = 1; i < w - 1; i += 2) {
        c->fill_rect(c, x + i, y, x + i, y, 1);
        c->fill_rect(c, x + i, y + h - 1, x + i, y + h - 1, 1);
    }
    for (int32_t j = 1; j < h - 1; j += 2) {
        c->fill_rect(c, x, y + j, x, y + j, 1);
        c->fill_rect(c, x + w - 1, y + j, x + w - 1, y + j, 1);
    }
}

#endif
