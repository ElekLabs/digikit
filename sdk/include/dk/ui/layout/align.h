/* <dk/ui/layout/align.h>: places a child of a given size at an anchor of a box. The code is plain C over <dk/platform/sub_canvas.h>. It has no state, does not allocate and has no macro. */
#ifndef DK_UI_LAYOUT_ALIGN_H
#define DK_UI_LAYOUT_ALIGN_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** Where a child sits across the box. */
typedef enum dk_align_h {
    DK_ALIGN_LEFT,   /**< at the left edge */
    DK_ALIGN_CENTER, /**< in the middle across the box */
    DK_ALIGN_RIGHT   /**< at the right edge */
} dk_align_h;
/** Where a child sits down the box. */
typedef enum dk_align_v {
    DK_ALIGN_TOP,    /**< at the top edge */
    DK_ALIGN_MIDDLE, /**< in the middle down the box */
    DK_ALIGN_BOTTOM  /**< at the bottom edge */
} dk_align_v;

/** Where a child sits in a box, as one value: the centre (0, the default of the widgets), an edge or a corner. */
typedef enum dk_place {
    DK_PLACE_CENTER = 0,  /**< in the middle, across and down */
    DK_PLACE_TOP,         /**< centred across, at the top edge */
    DK_PLACE_BOTTOM,      /**< centred across, at the bottom edge */
    DK_PLACE_LEFT,        /**< at the left edge, centred down */
    DK_PLACE_RIGHT,       /**< at the right edge, centred down */
    DK_PLACE_TOP_LEFT,    /**< in the top-left corner */
    DK_PLACE_TOP_RIGHT,   /**< in the top-right corner */
    DK_PLACE_BOTTOM_LEFT, /**< in the bottom-left corner */
    DK_PLACE_BOTTOM_RIGHT /**< in the bottom-right corner */
} dk_place;

/**
 * Returns half of `space`, rounded towards the left or top edge. This holds for a negative `space` too:
 * a child that is larger than the box hangs out on both sides, with the extra pixel on the left or top.
 * @param space the free pixels around the child; may be negative
 * @return the offset of a centred child
 */
static inline int32_t dk_align_half(int32_t space)
{
    return space >= 0 ? space / 2 : -((-space + 1) / 2);
}

/**
 * Returns a box of `w` x `h` pixels at an anchor of `box`. The size is not cut to `box`.
 * A child that is larger than `box` hangs out, and `box` cuts it when it is drawn. A size below 0 counts as 0.
 * Centring rounds as `dk_align_half` does.
 * @param box the box to place in; NULL gives an empty box and must not be drawn on
 * @param w the child's width
 * @param h the child's height
 * @param across DK_ALIGN_LEFT, DK_ALIGN_CENTER or DK_ALIGN_RIGHT
 * @param down DK_ALIGN_TOP, DK_ALIGN_MIDDLE or DK_ALIGN_BOTTOM
 * @return the child's box, valid only while `box` lives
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
 * Does what `dk_layout_place` does, with the anchor as one `dk_place`: the box of a `w` x `h` child at the centre, an edge or a corner of `box`.
 * @param box the box to place in; NULL gives an empty box and must not be drawn on
 * @param w the child's width
 * @param h the child's height
 * @param place where the child sits; an unknown value counts as DK_PLACE_CENTER
 * @return the child's box, valid only while `box` lives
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
