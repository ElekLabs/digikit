/* <dk/ui/layout/align.h>: place a child of a given size at an anchor of a box. Stateless plain C over <dk/platform/sub_canvas.h>; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_ALIGN_H
#define DK_UI_LAYOUT_ALIGN_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** Where a child sits across the box. */
typedef enum dk_align_h { DK_ALIGN_LEFT, DK_ALIGN_CENTER, DK_ALIGN_RIGHT } dk_align_h;
/** Where a child sits down the box. */
typedef enum dk_align_v { DK_ALIGN_TOP, DK_ALIGN_MIDDLE, DK_ALIGN_BOTTOM } dk_align_v;

/**
 * Half of `space`, rounded down (towards the left or top edge), also for a negative `space` (a child larger than the box hangs out on both sides, the extra pixel on the
 * left or top).
 * @param space the free pixels around the child; may be negative
 * @return the offset of a centred child
 */
static inline int32_t dk_align_half(int32_t space)
{
    return space >= 0 ? space / 2 : -((-space + 1) / 2);
}

/**
 * A box of `w` x `h` pixels placed at an anchor of `box`. The size is kept as given (it is not cut to `box`: a child larger than `box` hangs out and is cut by `box` when
 * drawn); a size below 0 counts as 0. Centring rounds as `dk_align_half`.
 * @param box the box to place in; NULL gives an empty box and must not be drawn on
 * @param w the child's width
 * @param h the child's height
 * @param across DK_ALIGN_LEFT, DK_ALIGN_CENTER or DK_ALIGN_RIGHT
 * @param down DK_ALIGN_TOP, DK_ALIGN_MIDDLE or DK_ALIGN_BOTTOM
 * @return the child's box, borrowing `box`
 */
static inline dk_sub_canvas dk_layout_place(const dk_canvas *box, int32_t w, int32_t h,
                                            dk_align_h across, dk_align_v down)
{
    int32_t bw = box ? (int32_t)box->width : 0, bh = box ? (int32_t)box->height : 0;
    int32_t x, y;
    w = w < 0 ? 0 : dk_sub_coord(w);
    h = h < 0 ? 0 : dk_sub_coord(h);
    x = across == DK_ALIGN_CENTER ? dk_align_half(bw - w) : across == DK_ALIGN_RIGHT ? bw - w : 0;
    y = down == DK_ALIGN_MIDDLE ? dk_align_half(bh - h) : down == DK_ALIGN_BOTTOM ? bh - h : 0;
    return dk_canvas_sub(box, x, y, w, h);
}

#endif
