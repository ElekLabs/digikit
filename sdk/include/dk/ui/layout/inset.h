/**
 * @file dk/ui/layout/inset.h
 * The inset function returns a box with a margin inside another box.
 *
 * Use it to add space around what you draw. Give `dk_layout_inset` the box and the margin on each edge, and draw in the box that it returns.
 */
#ifndef DK_UI_LAYOUT_INSET_H
#define DK_UI_LAYOUT_INSET_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/**
 * Returns the part of `box` without the margins. The result has its own coordinates. A negative margin makes the box larger, and `box` cuts the part outside. Margins larger than the box give a box with width or height 0.
 * @param box the box; NULL gives an empty box, and you must not draw on it
 * @param left the pixels to remove at the left edge
 * @param top the pixels to remove at the top edge
 * @param right the pixels to remove at the right edge
 * @param bottom the pixels to remove at the bottom edge
 * @return the box; it is valid only while `box` is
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
