/* <dk/ui/widgets/dotted_frame.h>: the dotted outline of an empty place: a pixel in every second column of the top and bottom edges (the 1st, 3rd, 5th ..., so the corners and the last column
   of an even width stay clear) and in every second row of the left and right edges (finding 203 section 7 [D] for the 17 x 17 empty knob cell, finding 211 for the 13 x 13 unused track
   cell: the same rule, measured on DT2 1.17 and DN2 1.12). It draws in the box it is given, at the rectangle `x`, `y`, `w` x `h`. Display only. */
#ifndef DK_UI_WIDGETS_DOTTED_FRAME_H
#define DK_UI_WIDGETS_DOTTED_FRAME_H
#include <dk/platform/canvas.h>

/**
 * Draws the dotted outline of the rectangle `w` x `h` with its top-left pixel at `x`, `y` in `c`.
 * @param c the box to draw in; NULL or a canvas without `fill_rect` draws nothing
 * @param x the left column of the outline
 * @param y the top row of the outline
 * @param w the width of the outline in pixels
 * @param h the height of the outline in pixels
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
