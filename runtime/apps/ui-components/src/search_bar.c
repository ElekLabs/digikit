/* core/ui-components: the search bar (<dk/ui/components/search_bar.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/components/search_bar.h>

void dk_search_bar_draw(const dk_canvas *c, const char *value, const dk_search_bar_style *style)
{
    dk_search_bar_style stock;
    char line[DK_CANVAS_TEXT_MAX + 1];
    uint32_t n = 0, room;
    if (!c || !c->fill_rect || !c->text || !c->text_width)
        return;
    stock = dk_search_bar_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_SEARCH_BAR_STYLE_SIZE_V1,
                                   "search_bar_style"))
        return;
    style = &stock;
    dk_search_bar_chrome(c, style);
    n = dk_text_fit_append(line, 0, DK_CANVAS_TEXT_MAX, style->label, DK_CANVAS_TEXT_MAX);
    if (style->quoted)
        n = dk_text_fit_append(line, n, DK_CANVAS_TEXT_MAX, "\"", 1);
    room = style->max_chars < 0 ? 0 : (uint32_t)style->max_chars;
    const uint32_t before = n;
    n = dk_text_fit_append(line, n, style->quoted ? DK_CANVAS_TEXT_MAX - 1 : DK_CANVAS_TEXT_MAX,
                           value, room);
    dk_text_left_out(value, n - before);
    if (style->quoted)
        n = dk_text_fit_append(line, n, DK_CANVAS_TEXT_MAX, "\"", 1);
    c->text(c, style->text_x, style->text_y, line);
    dk_search_bar_hint(c, style);
}

void dk_search_bar_draw_scrolling(const dk_canvas *c, const char *value,
                                  const dk_scroll_text *scroll, const dk_search_bar_style *style)
{
    dk_search_bar_style stock;
    dk_sub_canvas box;
    if (!c || !c->fill_rect || !c->text || !c->text_width)
        return;
    stock = dk_search_bar_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_SEARCH_BAR_STYLE_SIZE_V1,
                                   "search_bar_style"))
        return;
    style = &stock;
    if (!scroll || style->quoted) {
        dk_search_bar_draw(c, value, style);
        return;
    }
    dk_search_bar_chrome(c, style);
    c->text(c, style->text_x, style->text_y, style->label);
    box = dk_search_bar_value_box(c, style);
    dk_scroll_text_draw(&box.canvas, value, scroll);
    dk_search_bar_hint(c, style);
}

void dk_search_bar_advance(const dk_canvas *c, const char *value, dk_scroll_text *scroll,
                           const dk_search_bar_style *style)
{
    dk_search_bar_style stock;
    dk_sub_canvas box;
    if (!c || !c->text_width)
        return;
    stock = dk_search_bar_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_SEARCH_BAR_STYLE_SIZE_V1,
                                   "search_bar_style"))
        return;
    style = &stock;
    if (style->quoted)
        return;
    box = dk_search_bar_value_box(c, style);
    dk_scroll_text_advance(&box.canvas, value, scroll, 0);
}
