/* <dk/ui/list_area.h>: a list beside its scrollbar, as the stock compact menu draws it (finding 188; CompactVerticalMenuView paint, DT2 0x40110970, DN2 0x401122e4, ST 0x400f572c): the
   scrollbar is a strip DK_LIST_SCROLL_W = 5 pixels wide, flush with the right edge of the list rectangle (x+w-5 .. x+w-1), and the item text is w-6 wide, so DK_LIST_SCROLL_GAP = 1
   pixel lies between list and strip. Both are as high as the box. Some stock lists (sample, mod destination, machine) use a 4 pixel strip; this is the menu-style width. The stock
   draws the scrollbar only when the list has more items than rows: that is the caller's decision, the split is the same either way. A box narrower than strip and gap gives a list
   with no pixels. Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_LIST_AREA_H
#define DK_UI_LIST_AREA_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

enum {
    DK_LIST_SCROLL_W = 5,  /* the scrollbar strip */
    DK_LIST_SCROLL_GAP = 1 /* between the list and the strip */
};

/**
 * Splits `box` into the list area and the scrollbar strip at its right edge.
 * @param box the box to split
 * @param list written: the list area (left), as high as `box`; NULL to skip
 * @param bar written: the scrollbar strip (right), as high as `box`; NULL to skip
 */
static inline void dk_layout_list_area(const dk_canvas *box, dk_sub_canvas *list,
                                       dk_sub_canvas *bar)
{
    int32_t w, h, lw;
    if (!box)
        return;
    w = (int32_t)box->width;
    h = (int32_t)box->height;
    lw = w - DK_LIST_SCROLL_W - DK_LIST_SCROLL_GAP;
    if (lw < 0)
        lw = 0;
    if (list)
        *list = dk_canvas_sub(box, 0, 0, lw, h);
    if (bar) {
        int32_t bw = w < DK_LIST_SCROLL_W ? w : DK_LIST_SCROLL_W;
        *bar = dk_canvas_sub(box, w - bw, 0, bw, h);
    }
}

#endif
