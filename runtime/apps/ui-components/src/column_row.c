/* core/ui-components: the column row (<dk/ui/components/column_row.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/components/column_row.h>

void dk_column_row_advance(const dk_canvas *c, const dk_column_row_view *view,
                           dk_scroll_text *scroll, const dk_selection_row_style *style)
{
    dk_selection_row_style stock;
    dk_sub_canvas room, box[8];
    uint32_t flex;
    if (!c || !scroll || view->count > 8)
        return;
    stock = dk_selection_row_style_stock_compact();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_SELECTION_ROW_STYLE_SIZE_V1,
                                   "selection_row_style"))
        return;
    style = &stock;
    flex = dk_column_row_flex(view);
    if (flex == view->count)
        return;
    room = dk_column_row_room(c, view, style);
    dk_layout_row_columns(&room.canvas, view->count, view->spec, box);
    dk_scroll_text_advance(&box[flex].canvas, view->cell[flex].text, scroll, 0);
}

void dk_column_row_draw(const dk_canvas *c, const dk_column_row_view *view,
                        const dk_scroll_text *scroll, int selected,
                        const dk_selection_row_style *style)
{
    dk_selection_row_style stock;
    dk_sub_canvas room, box[8];
    char line[DK_SUB_TEXT_MAX + 1];
    uint32_t flex, n;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text || !c->text_width || c->width < 1 ||
        view->count > 8)
        return;
    stock = dk_selection_row_style_stock_compact();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_SELECTION_ROW_STYLE_SIZE_V1,
                                   "selection_row_style"))
        return;
    style = &stock;
    dk_selection_row_draw(c, view->glyph, 0, 0, style);
    room = dk_column_row_room(c, view, style);
    dk_layout_row_columns(&room.canvas, view->count, view->spec, box);
    flex = dk_column_row_flex(view);
    for (uint32_t i = 0; i < view->count; i++) {
        const dk_canvas *b = &box[i].canvas;
        const char *text = view->cell[i].text;
        int32_t x = 0;
        if (!text)
            continue;
        if (i == flex) {
            dk_scroll_text_draw(b, text, scroll);
            continue;
        }
        n = dk_text_fit_append(line, 0, DK_SUB_TEXT_MAX, text, DK_SUB_TEXT_MAX);
        dk_text_fit(
            b, line, n,
            (int32_t)b
                ->width); /* a fixed column's text that is wider than its box is cut by whole characters */
        if (view->cell[i].align == DK_ALIGN_RIGHT) {
            x = (int32_t)b->width - b->text_width(b, line);
            x = x < 0 ? 0 : x;
        }
        b->text(b, x, 0, line);
    }
    if (selected)
        c->invert_rect(c, 0, 0, (int32_t)c->width - 1, style->height - 1);
}
