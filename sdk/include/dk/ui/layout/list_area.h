/**
 * @file dk/ui/layout/list_area.h
 * The list area functions split a box into a list and the strip for its scroll bar at the right.
 *
 * Use them for a list that has a scroll bar. Give `dk_layout_list_area` the box, then draw the rows in the list part and `dk_scrollbar_draw` in the strip. One clear pixel stays between them.
 *
 * Limits: in a box that is too narrow for the strip and the gap, the list part is empty.
 */
#ifndef DK_UI_LAYOUT_LIST_AREA_H
#define DK_UI_LAYOUT_LIST_AREA_H
/* For maintainers: the stock compact menu (finding 188 section 3.1) has a 5 pixel strip and draws the bar only when the list has more items than rows; some stock lists use 4 pixels. */
#include <stdint.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/metrics/scrollbar.h>

/**
 * Splits `box` into the list at the left and a strip of `bar_w` columns at the right.
 * @param box the box to split
 * @param bar_w the width of the strip, for example the `width` of a scroll bar style
 * @param list receives the list part, as high as `box`; NULL to skip
 * @param bar receives the strip, as high as `box`; NULL to skip
 */
static inline void dk_layout_list_area_w(const dk_canvas *box, int32_t bar_w, dk_sub_canvas *list,
                                         dk_sub_canvas *bar)
{
    int32_t w, h, lw;
    w = box ? (int32_t)box->width : 0;
    h = box ? (int32_t)box->height : 0;
    if (bar_w < 0)
        bar_w = 0;
    lw = w - bar_w - DK_LIST_SCROLL_GAP;
    if (lw < 0)
        lw = 0;
    if (list)
        *list = dk_canvas_sub(box, 0, 0, lw, h);
    if (bar) {
        int32_t bw = w < bar_w ? w : bar_w;
        *bar = dk_canvas_sub(box, w - bw, 0, bw, h);
    }
}

/**
 * Splits `box` into the list at the left and the stock strip of `DK_LIST_SCROLL_W` columns at the right.
 * @param box the box to split
 * @param list receives the list part; NULL to skip
 * @param bar receives the strip; NULL to skip
 */
static inline void dk_layout_list_area(const dk_canvas *box, dk_sub_canvas *list,
                                       dk_sub_canvas *bar)
{
    dk_layout_list_area_w(box, DK_LIST_SCROLL_W, list, bar);
}

#endif
