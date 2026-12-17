/* <dk/ui/layout/list_area.h>: a list beside its scrollbar, as the stock compact menu draws it (finding 188 section 3.1, with the addresses; CompactVerticalMenuView paint): the
   scrollbar is a strip DK_LIST_SCROLL_W = 5 pixels wide, flush with the right edge of the list rectangle (x+w-5 .. x+w-1), and the item text is w-6 wide, so DK_LIST_SCROLL_GAP = 1
   pixel lies between list and strip. Both are as high as the box. Some stock lists (sample, mod destination, machine) use a 4 pixel strip; this is the menu-style width. The stock
   draws the scrollbar only when the list has more items than rows: that is the caller's decision, the split is the same either way. A box narrower than strip and gap gives a list
   with no pixels. Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_LIST_AREA_H
#define DK_UI_LAYOUT_LIST_AREA_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/metrics/scrollbar.h>

/**
 * Splits `box` into the list area and a scrollbar strip of `bar_w` columns at its right edge.
 * @param box the box to split
 * @param bar_w the strip's width (a scrollbar style's `width`)
 * @param list written: the list area (left), as high as `box`; NULL to skip; empty for a NULL `box`
 * @param bar written: the scrollbar strip (right), as high as `box`; NULL to skip; empty for a NULL `box`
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
 * Splits `box` into the list area and the stock scrollbar strip (DK_LIST_SCROLL_W) at its right edge.
 * @param box the box to split
 * @param list written: the list area (left), as high as `box`; NULL to skip; empty for a NULL `box`
 * @param bar written: the scrollbar strip (right), as high as `box`; NULL to skip
 */
static inline void dk_layout_list_area(const dk_canvas *box, dk_sub_canvas *list,
                                       dk_sub_canvas *bar)
{
    dk_layout_list_area_w(box, DK_LIST_SCROLL_W, list, bar);
}

#endif
