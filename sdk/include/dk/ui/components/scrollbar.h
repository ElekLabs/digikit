/* <dk/ui/components/scrollbar.h>: a vertical scroll bar of the lists: a one-pixel frame DK_LIST_SCROLL_W (5) wide and `h` high at (x, y) with a thumb in it (the stock scroll bar's frame and inner fill).
   `offset` is the first visible row, `visible` the rows that fit and `count` the rows in all. Nothing is drawn when `count` is not above `visible` (nothing to scroll),
   or `h` is below 5. The thumb is `visible / count` of the inside, at least 1 row, and sits at `offset / count`; an `offset` past the last page clamps to it. */
#ifndef DK_UI_COMPONENTS_SCROLLBAR_H
#define DK_UI_COMPONENTS_SCROLLBAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/scrollbar.h>

static inline void dk_scrollbar_draw(const dk_canvas *c, int32_t x, int32_t y, int32_t h,
                                     uint32_t offset, uint32_t visible, uint32_t count)
{
    uint32_t inner, thumb, top;
    if (!c || !c->fill_rect || !c->frame_rect || h < 5 || count <= visible)
        return;
    c->fill_rect(c, x, y, x + DK_LIST_SCROLL_W - 1, y + h - 1, 0);
    c->frame_rect(c, x, y, x + DK_LIST_SCROLL_W - 1, y + h - 1, 1);
    inner = (uint32_t)h - 2;
    thumb = (uint32_t)(((uint64_t)visible * inner + count / 2) / count);
    if (thumb < 1)
        thumb = 1;
    if (thumb > inner)
        thumb = inner;
    if (offset > count - visible)
        offset = count - visible;
    top = (uint32_t)(((uint64_t)offset * (inner - thumb) + (count - visible) / 2) /
                     (count - visible));
    c->fill_rect(c, x + 1, y + 1 + (int32_t)top, x + DK_LIST_SCROLL_W - 2, y + (int32_t)top + (int32_t)thumb, 1);
}
#endif
