/* core/ui-components: the scroll bar (<dk/ui/components/scrollbar.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/components/scrollbar.h>

void dk_scrollbar_draw(const dk_canvas *c, uint32_t offset, uint32_t visible, uint32_t count,
                       const dk_scrollbar_style *style)
{
    dk_scrollbar_style stock;
    uint32_t n, size, top;
    int32_t h, right, x, y;
    if (!c || !c->fill_rect || !c->frame_rect)
        return;
    stock = dk_scrollbar_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_SCROLLBAR_STYLE_SIZE_V1,
                                   "scrollbar_style"))
        return;
    style = &stock;
    h = (int32_t)c->height;
    if (h < style->min_height || h < 1 || (count <= visible && !style->when_fits))
        return;
    right = style->width - 1;
    c->fill_rect(c, 0, 0, right, h - 1, 0);
    for (x = 1; x < right; x++) /* the track: a checkerboard, flipped for each column */
        for (y = (x & 1) ? 0 : 1; y < h; y += 2)
            c->fill_rect(c, x, h - 1 - y, x, h - 1 - y, 1);
    n = count;
    if (n <= visible) {
        /* a list that fits, as the preset browser draws it (finding 210 section 5 [V]): at as many rows as shown the thumb is the whole strip, at fewer it runs off the bottom, so no bottom edge */
        c->fill_rect(c, 0, 0, right, h - 1, 0);
        c->fill_rect(c, 0, 0, right, 0, 1);
        c->fill_rect(c, 0, 0, 0, h - 1, 1);
        c->fill_rect(c, right, 0, right, h - 1, 1);
        if (n == visible)
            c->fill_rect(c, 0, h - 1, right, h - 1, 1);
        return;
    }
    if (offset > n - visible)
        offset = n - visible;
    top = (uint32_t)(((uint64_t)n / 2 + (uint64_t)h * offset) / n);
    size = (uint32_t)(((uint64_t)n / 2 + (uint64_t)h * visible) / n);
    if (size == 0)
        size = 2;
    if (top + size > (uint32_t)h)
        size = (uint32_t)h - top;
    c->fill_rect(c, 0, (int32_t)top, right, (int32_t)(top + size - 1), 0);
    c->frame_rect(c, 0, (int32_t)top, right, (int32_t)(top + size - 1), 1);
}
