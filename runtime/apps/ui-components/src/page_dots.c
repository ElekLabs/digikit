/* core/ui-components: the page dots (<dk/ui/components/page_dots.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/components/page_dots.h>

void dk_page_dots_draw(const dk_canvas *c, uint32_t current, uint32_t count,
                       const dk_page_dots_style *style)
{
    dk_page_dots_style stock;
    int32_t first, left, side;
    if (!c || !c->fill_rect)
        return;
    stock = dk_page_dots_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_PAGE_DOTS_STYLE_SIZE_V1,
                                   "page_dots_style"))
        return;
    style = &stock;
    if (style->pitch < 1)
        return;
    if (count > c->height / (uint32_t)style->pitch)
        count = c->height / (uint32_t)style->pitch;
    if (count <= 1)
        return;
    side = style->width / 2;
    left = ((int32_t)c->width - style->width) / 2 + side; /* the dots' column */
    first = (int32_t)c->height / 2 - (int32_t)count * style->pitch / 2;
    for (uint32_t page = 0; page < count; page++) {
        int32_t row = first + style->pitch * (int32_t)page;
        if (page == current)
            c->fill_rect(c, left - side, row - side, left + side, row + side, 1);
        else
            c->fill_rect(c, left, row, left, row, 1);
    }
}
