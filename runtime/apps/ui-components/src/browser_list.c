/* core/ui-components: the browser list (<dk/ui/components/browser_list.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include <stddef.h>
#include "ui_components.h"
#include <dk/ui/components/browser_list.h>

/* The nested styles are part of `dk_browser_list_style_stock`'s size (`DK_BROWSER_LIST_STYLE_SIZE_V1`). A change to one of them changes that size: raise the version of the style and the `since` of
   the imports that read it, then these numbers, together. */
_Static_assert(sizeof(dk_selection_row_style) == DK_SELECTION_ROW_STYLE_SIZE_V1,
               "dk_selection_row_style is part of dk_browser_list_style");
_Static_assert(sizeof(dk_selection_block_style) == 16,
               "dk_selection_block_style is part of dk_browser_list_style");
_Static_assert(sizeof(dk_scrollbar_style) == DK_SCROLLBAR_STYLE_SIZE_V1,
               "dk_scrollbar_style is part of dk_browser_list_style");
_Static_assert(sizeof(dk_browser_list_style) == DK_BROWSER_LIST_STYLE_SIZE_V1,
               "dk_browser_list_style has one version");

/* A group header's row in its own box: the name cut by whole characters to the row's text room, then a one pixel rule across what is left to the right margin (the design system's list style has no stock header to follow: the stock's grouped list, GroupedModDestListView, names its group in a side column instead). */
static void browser_list_header_row(const dk_canvas *c, const dk_browser_item *it,
                                    const dk_browser_list_style *style)
{
    char line[DK_CANVAS_TEXT_MAX + 1];
    int32_t room = (int32_t)c->width - 2 * style->row.text_x, w, from;
    uint32_t n = dk_text_fit_append(line, 0, DK_CANVAS_TEXT_MAX, it->name, DK_CANVAS_TEXT_MAX);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, style->row.height - 1, 0);
    dk_text_left_out(it->name, dk_text_fit(c, line, n, room));
    c->text(c, style->row.text_x, style->row.text_y, line);
    w = line[0] ? c->text_width(c, line) : 0;
    from = style->row.text_x + w + DK_BROWSER_HEADER_GAP;
    if (from <= (int32_t)c->width - style->row.text_x - 1)
        c->fill_rect(c, from, style->row.text_y + DK_BROWSER_HEADER_RULE_Y,
                     (int32_t)c->width - style->row.text_x - 1,
                     style->row.text_y + DK_BROWSER_HEADER_RULE_Y, 1);
}

/* The text of a column of the rows' aligned columns (the bank and slot, the tag): a header has none. */
static const char *browser_list_column(const char *text, const dk_browser_item *it)
{
    return it->header ? 0 : text;
}

/* One compact row in its own box: the mark, the bank and slot in a column of `left_w` and the gap (a style with `row_left`), the name in the flex column, the gap and the tag in a column of `tag_w` (when a row shown has one). */
static void browser_list_row(const dk_canvas *c, const dk_browser_item *it, int32_t left_w,
                             int32_t tag_w, const dk_browser_list_style *style)
{
    dk_column_spec spec[3];
    dk_column_cell cell[3];
    dk_column_row_view view;
    uint32_t n = 0;
    if (it->header) {
        browser_list_header_row(c, it, style);
        return;
    }
    if (style->row_left) {
        spec[n].rule = DK_COLUMN_FIXED;
        spec[n].width = left_w;
        spec[n].gap_after = style->gap;
        cell[n].text = it->left;
        cell[n++].align = DK_ALIGN_LEFT;
    }
    spec[n].rule = DK_COLUMN_FLEX;
    spec[n].width = 0;
    spec[n].gap_after = tag_w ? style->tag_gap : 0;
    cell[n].text = it->name;
    cell[n++].align = DK_ALIGN_LEFT;
    if (tag_w) {
        spec[n].rule = DK_COLUMN_FIXED;
        spec[n].width = tag_w;
        spec[n].gap_after = 0;
        cell[n].text = it->tag;
        cell[n++].align = DK_ALIGN_RIGHT;
    }
    view.glyph = it->mark;
    view.count = n;
    view.spec = spec;
    view.cell = cell;
    dk_column_row_draw(c, &view, 0, 0, &style->row);
}

/* Row `i` of `view` into `out`, whichever source the module gave: the row function, or the array at its stride (the module's header sizeof). A field the module's struct lacks stays zero. */
void dk_browser_list_item(const dk_browser_view *view, uint32_t i, dk_browser_item *out)
{
    *out = dk_browser_item_make(0, 0, 0, 0, 0);
    if (view->item) {
        view->item(view->arg, i, out);
        return;
    }
    {
        const uint8_t *from = (const uint8_t *)view->items + (size_t)i * view->item_size;
        uint8_t *to = (uint8_t *)out;
        uint32_t n = view->item_size < sizeof *out ? view->item_size : (uint32_t)sizeof *out;
        for (uint32_t k = 0; k < n; k++)
            to[k] = from[k];
    }
}

/* The view and the style of a call, resolved once: the first `size` bytes the caller gave over a stock one. 0 after the loud refusal. Package-internal (ui_components.h): the focus's draw resolves the view once and
   calls the `_resolved` draw, so a view is not copied twice. */
int dk_browser_list_resolve(const dk_browser_view *view, dk_browser_view *v,
                            const dk_browser_list_style *style, dk_browser_list_style *s)
{
    *v = dk_browser_view_make(0, 0);
    *s = dk_browser_list_style_stock();
    if (!dk_ui_style_load(v, sizeof *v, view, DK_BROWSER_VIEW_SIZE_V1, "browser_view"))
        return 0;
    if (!v->item && v->item_size < DK_BROWSER_ITEM_SIZE_V1) {
        dk_ui_style_refuse("browser_item", v->item_size);
        return 0;
    }
    return !style || dk_ui_style_load(s, sizeof *s, style, DK_BROWSER_LIST_STYLE_SIZE_V1,
                                      "browser_list_style");
}

void dk_browser_list_advance(const dk_canvas *c, const dk_browser_view *view, dk_scroll_text *state,
                             const dk_browser_list_style *style)
{
    dk_browser_list_style s;
    dk_browser_view v;
    dk_browser_item at;
    dk_sub_canvas list, bar, block;
    uint32_t cursor;
    if (!c || !view || !state || !dk_browser_list_resolve(view, &v, style, &s))
        return;
    if ((!v.items && !v.item) || v.count == 0)
        return;
    dk_layout_list_area_w(c, s.scrollbar.width, &list, &bar);
    block = dk_canvas_sub(&list.canvas, s.block_x, s.block_y,
                          (int32_t)list.canvas.width - s.block_x, s.block_h);
    cursor = v.cursor < v.count ? v.cursor : v.count - 1;
    dk_browser_list_item(&v, cursor, &at);
    dk_selection_block_advance(&block.canvas, at.name, state, &s.block);
}

/* The widest bank and slot text and the widest tag text of the rows [from, to] (the header rows have none): the columns of the compact rows are as wide as these, so the names line up. A row is asked for
   once for its widths and again to be drawn, so the module's text need only live until its next call. */
static void browser_list_widths(const dk_canvas *list, const dk_browser_view *v, uint32_t from,
                                uint32_t to, int32_t *left_w, int32_t *tag_w)
{
    dk_browser_item it;
    *left_w = 0;
    *tag_w = 0;
    if (!list->text_width)
        return;
    for (uint32_t i = from; i <= to; i++) {
        const char *left, *tag;
        int32_t w;
        dk_browser_list_item(v, i, &it);
        left = browser_list_column(it.left, &it);
        tag = browser_list_column(it.tag, &it);
        w = left ? list->text_width(list, left) : 0;
        *left_w = w > *left_w ? w : *left_w;
        w = tag ? list->text_width(list, tag) : 0;
        *tag_w = w > *tag_w ? w : *tag_w;
    }
}

uint32_t dk_browser_list_draw_resolved(const dk_canvas *c, const dk_browser_view *v,
                                       const dk_browser_list_style *s)
{
    dk_sub_canvas list, bar, block;
    dk_browser_window win;
    dk_browser_item it;
    uint32_t above_fit, below_fit, k;
    int32_t text_h, left_w = 0, tag_w = 0, lw, tw;
    if (!c || !c->fill_rect || !c->text || c->width < 1)
        return 0;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_layout_list_area_w(c, s->scrollbar.width, &list, &bar);
    if (v->count == 0 || (!v->items && !v->item)) {
        if (v->empty && c->text_width)
            c->text(c, ((int32_t)list.canvas.width - c->text_width(c, v->empty)) / 2,
                    ((int32_t)c->height - 6) / 2, v->empty);
        return 0;
    }
    text_h = c->text_height_in ? c->text_height_in(c, DK_FONT_SMALL) : 6;
    above_fit = dk_layout_browser_above_fit(s->above_y, s->row.pitch, text_h);
    below_fit = dk_layout_browser_below_fit(s->below_y, s->row.pitch, (int32_t)c->height);
    win = dk_layout_browser_window(v->count, v->cursor, above_fit, below_fit);
    /* the rows that fit, not the rows drawn: the stock's thumb keeps its size at every cursor (finding 210 section 3). The stock counts one row more than it shows:
       8 rows for the 7 of its screen, on both devices (finding 210 section 5). */
    dk_scrollbar_draw(&bar.canvas, win.cursor, above_fit + 1 + below_fit + 1, v->count,
                      &s->scrollbar);
    /* the rows above and below the block that fit (at most DK_BROWSER_ROWS_MAX of them) are the module's rows to build */
    if (win.above > DK_BROWSER_ROWS_MAX)
        win.above = DK_BROWSER_ROWS_MAX;
    if (win.below > DK_BROWSER_ROWS_MAX)
        win.below = DK_BROWSER_ROWS_MAX;
    if (win.above) {
        browser_list_widths(&list.canvas, v, win.cursor - win.above, win.cursor - 1, &lw, &tw);
        left_w = lw;
        tag_w = tw;
    }
    if (win.below) {
        browser_list_widths(&list.canvas, v, win.cursor + 1, win.cursor + win.below, &lw, &tw);
        left_w = lw > left_w ? lw : left_w;
        tag_w = tw > tag_w ? tw : tag_w;
    }
    for (k = 1; k <= win.above; k++) {
        dk_sub_canvas row =
            dk_canvas_sub(&list.canvas, 0, s->above_y - (int32_t)(k - 1) * s->row.pitch,
                          (int32_t)list.canvas.width, s->row.height);
        dk_browser_list_item(v, win.cursor - k, &it);
        browser_list_row(&row.canvas, &it, left_w, tag_w, s);
    }
    for (k = 1; k <= win.below; k++) {
        dk_sub_canvas row =
            dk_canvas_sub(&list.canvas, 0, s->below_y + (int32_t)(k - 1) * s->row.pitch,
                          (int32_t)list.canvas.width, s->row.height);
        dk_browser_list_item(v, win.cursor + k, &it);
        browser_list_row(&row.canvas, &it, left_w, tag_w, s);
    }
    block = dk_canvas_sub(&list.canvas, s->block_x, s->block_y,
                          (int32_t)list.canvas.width - s->block_x, s->block_h);
    dk_browser_list_item(v, win.cursor, &it);
    dk_selection_block_draw(&block.canvas, it.left, it.right, it.name, v->scroll, &s->block);
    return above_fit + 1 + below_fit;
}

uint32_t dk_browser_list_draw(const dk_canvas *c, const dk_browser_view *view,
                              const dk_browser_list_style *style)
{
    dk_browser_list_style s;
    dk_browser_view v;
    if (!c || !view || !dk_browser_list_resolve(view, &v, style, &s))
        return 0;
    return dk_browser_list_draw_resolved(c, &v, &s);
}
