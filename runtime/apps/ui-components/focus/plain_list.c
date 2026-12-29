/* core/ui-components: the plain list of a focus (<dk/ui/components/browser_list.h>, `dk_focus_list_draw_plain`), the stock sample browser's look (finding 234 [D]). The list's cursor and its window are the
   focus's, so this draw reads them. Linked into the system package and compiled by the host stories; see browser_list.c. */
#include "focus_internal.h"
#include <dk/ui/components/browser_list.h>

/* The widest `left` and `right` text of the rows shown: the columns of the rows are as wide as these, so the names line up. A row is asked for twice (the widths, then the draw): the module's text need
   only live until its next call. */
static void plain_list_widths(const dk_canvas *c, const dk_browser_view *v, uint32_t from,
                              uint32_t to, int32_t *left_w, int32_t *right_w)
{
    dk_browser_item it;
    *left_w = 0;
    *right_w = 0;
    if (!c->text_width)
        return;
    for (uint32_t i = from; i < to; i++) {
        int32_t w;
        dk_browser_list_item(v, i, &it);
        w = it.left ? c->text_width(c, it.left) : 0;
        *left_w = w > *left_w ? w : *left_w;
        w = it.right ? c->text_width(c, it.right) : 0;
        *right_w = w > *right_w ? w : *right_w;
    }
}

static void plain_list_row(const dk_canvas *c, const dk_browser_item *it, int32_t left_w,
                           int32_t right_w, int selected, const dk_browser_list_style *style)
{
    dk_column_spec spec[3];
    dk_column_cell cell[3];
    dk_column_row_view view;
    uint32_t n = 0;
    if (left_w) {
        spec[n].rule = DK_COLUMN_FIXED;
        spec[n].width = left_w;
        spec[n].gap_after = style->gap;
        cell[n].text = it->left;
        cell[n++].align = DK_ALIGN_LEFT;
    }
    spec[n].rule = DK_COLUMN_FLEX;
    spec[n].width = 0;
    spec[n].gap_after = right_w ? style->tag_gap : 0;
    cell[n].text = it->name;
    cell[n++].align = DK_ALIGN_LEFT;
    if (right_w) {
        spec[n].rule = DK_COLUMN_FIXED;
        spec[n].width = right_w;
        spec[n].gap_after = 0;
        cell[n].text = it->right;
        cell[n++].align = DK_ALIGN_RIGHT;
    }
    view.glyph = it->mark;
    view.count = n;
    view.spec = spec;
    view.cell = cell;
    dk_column_row_draw(c, &view, 0, selected, &style->row);
}

/* The plain list's own look: the stock measurements with compact rows of pitch 8 and no tall block (the stock sample browser, finding 234). Only the row style and the scroll bar are read. */
static dk_browser_list_style plain_style(void)
{
    dk_browser_list_style s = dk_browser_list_style_stock();
    s.row = dk_selection_row_style_stock_compact();
    s.scrollbar.when_fits =
        0; /* the stock bar shows only when the folder has more rows than the box holds */
    return s;
}

uint32_t dk_focus_list_draw_plain(const dk_canvas *c, dk_focus *focus, dk_component list,
                                  const dk_browser_view *rows, const dk_browser_list_style *style)
{
    dk_browser_list_style plain = plain_style(), s;
    dk_browser_view v;
    dk_sub_canvas area, bar, row;
    uint32_t visible, top, selected, last, k;
    int32_t left_w, right_w;
    if (!c || !rows || !c->fill_rect || !c->text || c->width < 1)
        return 0;
    if (!dk_browser_list_resolve(rows, &v, style ? style : &plain, &s))
        return 0;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    visible = s.row.pitch > 0 ? c->height / (uint32_t)s.row.pitch : 0;
    if (v.count == 0 || (!v.items && !v.item) || visible == 0) {
        if (v.empty && c->text_width)
            c->text(c, ((int32_t)c->width - c->text_width(c, v.empty)) / 2,
                    ((int32_t)c->height - 6) / 2, v.empty);
        return 0;
    }
    /* the bar takes its columns only when the rows do not fit (the stock's text is 5 narrower then) */
    if (v.count > visible)
        dk_layout_list_area_w(c, s.scrollbar.width, &area, &bar);
    else
        area = dk_canvas_sub(c, 0, 0, (int32_t)c->width, (int32_t)c->height);
    dk_focus_list_shown(focus, list, visible);
    selected = dk_focus_list_selected(focus, list, rows);
    top = dk_focus_list_top(focus, list);
    last = top + visible < v.count ? top + visible : v.count;
    plain_list_widths(&area.canvas, &v, top, last, &left_w, &right_w);
    for (k = top; k < last; k++) {
        dk_browser_item it;
        row = dk_canvas_sub(&area.canvas, 0, (int32_t)(k - top) * s.row.pitch,
                            (int32_t)area.canvas.width, s.row.height);
        dk_browser_list_item(&v, k, &it);
        plain_list_row(&row.canvas, &it, left_w, right_w, k == selected, &s);
    }
    if (v.count > visible)
        dk_scrollbar_draw(&bar.canvas, top, visible, v.count, &s.scrollbar);
    return visible;
}
