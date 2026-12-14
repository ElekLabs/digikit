/* <dk/ui/list_area.h>: a list beside its scrollbar. The scrollbar is a strip DK_LIST_SCROLL_W pixels wide on the right edge of the box (the width of the stock page dots
   column, x 125..127 of the 128 pixel screen, finding 188; the stock scrollbar call takes its rectangle from the caller, so the width is the SDK's choice), DK_LIST_SCROLL_GAP
   pixels from the list, which takes the rest of the width. Both are as high as the box. A box narrower than strip and gap gives a list with no pixels. Stateless plain C; no
   allocation, no static state, no macro. */
#ifndef DK_UI_LIST_AREA_H
#define DK_UI_LIST_AREA_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

enum {
    DK_LIST_SCROLL_W = 3,  /* the scrollbar strip */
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
