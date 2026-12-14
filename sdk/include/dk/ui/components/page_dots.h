/* <dk/ui/components/page_dots.h>: the page dots of the stock screens (finding 188; reference: services/machines native_page/dots.rs): a column of one pixel per page, 7 rows apart, with
   the current page as a 3x3 square. Nothing for `count` of 1 or fewer. `x` is the left column of the 3-wide column (the dots sit at x + 1) and `y` the anchor row: page 0
   is at row `y - count * 7 / 2` and each next page 7 rows lower, so the column is centred about `y` (stock: x 125, y 40 on the 128x64 screen). A `current` of
   `count` or more shows no square. `count` is capped to the pages that fit the canvas height (`height / 7`: 9 on a 64-row canvas), the first ones, so a huge `count` costs a bounded loop. */
#ifndef DK_UI_COMPONENTS_PAGE_DOTS_H
#define DK_UI_COMPONENTS_PAGE_DOTS_H
#include <dk/platform/canvas.h>

enum { DK_PAGE_DOTS_PITCH = 7, DK_PAGE_DOTS_WIDTH = 3 };

static inline void dk_page_dots_draw(const dk_canvas *c, int32_t x, int32_t y, uint32_t current,
                                     uint32_t count)
{
    int32_t first;
    if (!c || !c->fill_rect)
        return;
    if (count > c->height / DK_PAGE_DOTS_PITCH)
        count = c->height / DK_PAGE_DOTS_PITCH;
    if (count <= 1)
        return;
    first = y - (int32_t)count * DK_PAGE_DOTS_PITCH / 2;
    for (uint32_t page = 0; page < count; page++) {
        int32_t row = first + DK_PAGE_DOTS_PITCH * (int32_t)page;
        if (page == current)
            c->fill_rect(c, x, row - 1, x + 2, row + 1, 1);
        else
            c->fill_rect(c, x + 1, row, x + 1, row, 1);
    }
}
#endif
