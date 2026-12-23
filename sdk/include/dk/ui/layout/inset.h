/* <dk/ui/layout/inset.h>: a box inside a box, a margin in from each edge. Stateless plain C over <dk/platform/sub_canvas.h>; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_INSET_H
#define DK_UI_LAYOUT_INSET_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/**
 * The part of `box` left after cutting `left`, `top`, `right` and `bottom` pixels off the four edges (padding). The result is a box of `box` with its own coordinates.
 * A margin below 0 grows the box on that side (the part outside `box` is cut by `box` when drawn); margins that together exceed the box leave a box with no pixels (width
 * or height 0) at the left or top margin.
 * @param box the box to inset; NULL gives a box with no pixels that must not be drawn on
 * @param left pixels cut off the left edge
 * @param top pixels cut off the top edge
 * @param right pixels cut off the right edge
 * @param bottom pixels cut off the bottom edge
 * @return the inset box, valid only while `box` lives
 */
static inline dk_sub_canvas dk_layout_inset(const dk_canvas *box, int32_t left, int32_t top,
                                            int32_t right, int32_t bottom)
{
    int64_t w = box ? (int64_t)box->width : 0, h = box ? (int64_t)box->height : 0;
    w -= (int64_t)dk_sub_coord(left) + dk_sub_coord(right);
    h -= (int64_t)dk_sub_coord(top) + dk_sub_coord(bottom);
    return dk_canvas_sub(box, left, top, w < 0 ? 0 : (int32_t)w, h < 0 ? 0 : (int32_t)h);
}

#endif
