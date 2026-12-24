/* core/ui-components: the side panel (<dk/ui/components/side_panel.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/components/side_panel.h>

/* The tab of a panel, drawn on raw columns: the 2 x 5 notch cleared (column `at` and the one beside it toward `inward`), a 3 pixel base on column
   `base_x` and the 1 pixel apex on `apex_x`. */
static void dk_side_panel_tab(const dk_canvas *c, int32_t at, int32_t inward, int32_t base_x,
                              int32_t apex_x)
{
    /* centred in the box height: rows 29..33 on the stock 64 rows (finding 207 section 1) */
    int32_t top = ((int32_t)c->height - DK_PANEL_TAB_CLEAR_ROWS) / 2,
            bottom = top + DK_PANEL_TAB_CLEAR_ROWS - 1;
    c->fill_rect(c, at, top, at, bottom, 0);
    c->fill_rect(c, at + inward, top, at + inward, bottom, 0);
    c->fill_rect(c, base_x, top + DK_PANEL_TAB_BASE_ROW, base_x,
                 top + DK_PANEL_TAB_BASE_ROW + DK_PANEL_TAB_BASE_ROWS - 1, 1);
    c->fill_rect(c, apex_x, top + DK_PANEL_TAB_APEX_ROW, apex_x, top + DK_PANEL_TAB_APEX_ROW, 1);
}

uint32_t dk_side_panel_draw(const dk_canvas *c, const dk_side_panel_view *view,
                            const dk_side_panel_style *style)
{
    dk_side_panel_style stock;
    dk_check_list_style check_row;
    int32_t w, h, pw, x0, bar, rows, in, sep, left;
    dk_sub_canvas panel, list, strip;
    uint32_t first, shown;
    if (!c || !view || !c->fill_rect || !c->text || c->width < 1)
        return 0;
    stock = dk_side_panel_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_SIDE_PANEL_STYLE_SIZE_V1,
                                   "side_panel_style"))
        return 0;
    style = &stock;
    w = (int32_t)c->width;
    h = (int32_t)c->height;
    left = view->side == DK_PANEL_SIDE_LEFT;
    if (!view->open) { /* the edge tab */
        int32_t edge = left ? 0 : w - 1, dir = left ? 1 : -1;
        c->fill_rect(c, edge, 0, edge, h - 1, 1);
        c->fill_rect(c, edge + dir, 0, edge + dir, h - 1, 0);
        dk_side_panel_tab(c, edge, dir, edge + dir, edge);
        return 0;
    }
    pw = left ? style->left_w : style->right_w;
    x0 = left ? 0 : w - pw;
    sep = left ? pw + style->sep : x0 - 1 - style->sep;
    if (left)
        c->fill_rect(c, 0, 0, pw + style->gap - 1, h - 1, 0);
    else
        c->fill_rect(c, x0 - style->gap, 0, w - 1, h - 1, 0);
    c->fill_rect(c, sep, 0, sep, h - 1, 1);
    dk_side_panel_tab(c, sep, left ? 1 : -1, sep, sep + (left ? 1 : -1));
    rows = style->row.pitch > 0 ? h / style->row.pitch : 0;
    bar = view->count > (uint32_t)rows;
    panel = dk_canvas_sub(c, x0, 0, pw, h);
    list = panel;
    if (bar)
        dk_layout_list_area_w(&panel.canvas, style->scrollbar.width, &list, &strip);
    in = (int32_t)list.canvas.width;
    first = view->first;
    if (bar && first > view->count - (uint32_t)rows)
        first = view->count - (uint32_t)rows;
    if (!bar)
        first = 0;
    shown = view->count - first < (uint32_t)rows ? view->count - first : (uint32_t)rows;
    check_row = dk_check_list_style_of(&style->row);
    for (uint32_t i = 0; i < shown; i++) {
        dk_sub_canvas row =
            dk_canvas_sub(c, x0, (int32_t)i * style->row.pitch, in, style->row.pitch);
        const char *item = view->items ? view->items[first + i] : 0;
        int32_t room = in - style->text_trim - (view->checked ? DK_CHECK_INDENT : 0);
        char fit[DK_CANVAS_TEXT_MAX + 1];
        int sel = first + i == view->selected;
        dk_text_left_out(item, dk_text_fit(&row.canvas, fit,
                                           dk_text_fit_append(fit, 0, DK_CANVAS_TEXT_MAX, item,
                                                              DK_CANVAS_TEXT_MAX),
                                           room));
        if (view->checked)
            dk_check_list_draw(&row.canvas, view->checked[first + i], fit, sel, &check_row);
        else
            dk_selection_row_draw(&row.canvas, 0, fit, sel, &style->row);
    }
    if (bar) {
        dk_scrollbar_draw(&strip.canvas, first, (uint32_t)rows, view->count, &style->scrollbar);
    }
    return (uint32_t)rows;
}
