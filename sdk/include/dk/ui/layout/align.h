/**
 * @file dk/ui/layout/align.h
 * The align functions place a box of a given size at an anchor of another box: the centre, an edge or a corner.
 *
 * Use them to find where to draw an item of a known size. Give `dk_layout_place_at` the outer box, the size and the place, and draw in the box that it returns.
 */
#ifndef DK_UI_LAYOUT_ALIGN_H
#define DK_UI_LAYOUT_ALIGN_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** The horizontal place of a child box. */
typedef enum dk_align_h {
    DK_ALIGN_LEFT,   /**< at the left edge */
    DK_ALIGN_CENTER, /**< in the centre, from left to right */
    DK_ALIGN_RIGHT   /**< at the right edge */
} dk_align_h;
/** The vertical place of a child box. */
typedef enum dk_align_v {
    DK_ALIGN_TOP,    /**< at the top edge */
    DK_ALIGN_MIDDLE, /**< in the centre, from top to bottom */
    DK_ALIGN_BOTTOM  /**< at the bottom edge */
} dk_align_v;

/** The place of a child box, as one value. */
typedef enum dk_place {
    DK_PLACE_CENTER = 0,  /**< in the centre (0) */
    DK_PLACE_TOP,         /**< at the top edge, centred */
    DK_PLACE_BOTTOM,      /**< at the bottom edge, centred */
    DK_PLACE_LEFT,        /**< at the left edge, centred */
    DK_PLACE_RIGHT,       /**< at the right edge, centred */
    DK_PLACE_TOP_LEFT,    /**< in the top left corner */
    DK_PLACE_TOP_RIGHT,   /**< in the top right corner */
    DK_PLACE_BOTTOM_LEFT, /**< in the bottom left corner */
    DK_PLACE_BOTTOM_RIGHT /**< in the bottom right corner */
} dk_place;

/**
 * Returns half of `space`, rounded down, also when `space` is negative. So a centred child gets the odd free pixel at the right or bottom. A child that is too large hangs out 1 pixel more at the left or top.
 * @param space the free pixels around the child; can be negative
 * @return the offset of a centred child
 */
static inline int32_t dk_align_half(int32_t space)
{
    return space >= 0 ? space / 2 : -((-space + 1) / 2);
}

/**
 * Returns a box of `w` x `h` pixels at a place in `box`. The size is not cut to `box`; a child that is larger hangs out, and `box` cuts it when you draw. A size below 0 counts as 0.
 * @param box the outer box; NULL gives an empty box, and you must not draw on it
 * @param w the width of the child
 * @param h the height of the child
 * @param across `DK_ALIGN_LEFT`, `DK_ALIGN_CENTER` or `DK_ALIGN_RIGHT`
 * @param down `DK_ALIGN_TOP`, `DK_ALIGN_MIDDLE` or `DK_ALIGN_BOTTOM`
 * @return the box of the child; it is valid only while `box` is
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

/**
 * Does the same as `dk_layout_place`, with the place as one `dk_place`.
 * @param box the outer box; NULL gives an empty box, and you must not draw on it
 * @param w the width of the child
 * @param h the height of the child
 * @param place the place of the child; an unknown value counts as `DK_PLACE_CENTER`
 * @return the box of the child; it is valid only while `box` is
 */
static inline dk_sub_canvas dk_layout_place_at(const dk_canvas *box, int32_t w, int32_t h,
                                               dk_place place)
{
    const int left =
        place == DK_PLACE_LEFT || place == DK_PLACE_TOP_LEFT || place == DK_PLACE_BOTTOM_LEFT;
    const int right =
        place == DK_PLACE_RIGHT || place == DK_PLACE_TOP_RIGHT || place == DK_PLACE_BOTTOM_RIGHT;
    const int top =
        place == DK_PLACE_TOP || place == DK_PLACE_TOP_LEFT || place == DK_PLACE_TOP_RIGHT;
    const int bottom =
        place == DK_PLACE_BOTTOM || place == DK_PLACE_BOTTOM_LEFT || place == DK_PLACE_BOTTOM_RIGHT;
    return dk_layout_place(box, w, h,
                           left    ? DK_ALIGN_LEFT
                           : right ? DK_ALIGN_RIGHT
                                   : DK_ALIGN_CENTER,
                           top      ? DK_ALIGN_TOP
                           : bottom ? DK_ALIGN_BOTTOM
                                    : DK_ALIGN_MIDDLE);
}

#endif
