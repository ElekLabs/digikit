/* shortcuts_screen: see shortcuts_screen.h. */
#include "shortcuts_screen.h"

enum {
    SHORTCUTS_ROWS_MAX = 8,   /* the most rows of the list's box the draw holds */
    SHORTCUTS_COLUMN_GAP = 2, /* pixels between the label and the mark */
    SHORTCUTS_MARK_GAP = 4    /* pixels between the mark and the keys */
};

/* The `n` rows from `top` in `list`: label, mark and keys as columns, the cursor's row inverted and its label scrolling when it does not fit. */
static void draw_rows(const dk_canvas *list, const shortcuts_screen *s, uint32_t top, uint32_t n,
                      const dk_selection_row_style *style)
{
    dk_sub_canvas boxes[SHORTCUTS_ROWS_MAX];
    shortcuts_screen_row rows[SHORTCUTS_ROWS_MAX];
    const char *keys[SHORTCUTS_ROWS_MAX];
    dk_column_spec spec[3];
    dk_column_cell cell[3];
    dk_column_row_view view;
    for (uint32_t k = 0; k < n; k++) {
        s->row(s->arg, top + k, &rows[k]);
        keys[k] = rows[k].keys;
    }
    dk_layout_list_rows(list, style->pitch, n, boxes);
    spec[0].rule = DK_COLUMN_FLEX;
    spec[0].width = 0;
    spec[0].gap_after = SHORTCUTS_COLUMN_GAP;
    spec[1] = dk_column_mark_spec(list, SHORTCUTS_MARK_GAP);
    spec[2].rule = DK_COLUMN_FIXED;
    spec[2].width = dk_layout_widest_text(list, keys, n);
    spec[2].gap_after = 0;
    view.glyph = 0;
    view.count = 3;
    view.spec = spec;
    view.cell = cell;
    cell[0].align = DK_ALIGN_LEFT;
    cell[1].align = DK_ALIGN_LEFT;
    cell[2].align = DK_ALIGN_RIGHT;
    for (uint32_t k = 0; k < n; k++) {
        const int selected = top + k == s->cursor;
        cell[0].text = rows[k].name;
        cell[1].text = dk_column_mark_text((dk_column_mark)rows[k].mark);
        cell[2].text = rows[k].keys;
        if (selected)
            dk_column_row_advance(&boxes[k].canvas, &view, s->scroll, style);
        dk_column_row_draw(&boxes[k].canvas, &view, selected ? s->scroll : 0, selected, style);
    }
}

void shortcuts_screen_draw(const dk_canvas *c, const shortcuts_screen *s)
{
    const dk_selection_row_style style = dk_selection_row_style_stock_compact();
    dk_sub_canvas title, body, hint, list, bar;
    dk_layout_strips(c, &title, &body, &hint);
    dk_layout_list_area(&body.canvas, &list, &bar);
    const uint32_t fit = dk_layout_list_visible(&list.canvas, style.pitch);
    const uint32_t shown = fit > SHORTCUTS_ROWS_MAX ? SHORTCUTS_ROWS_MAX : fit;
    const uint32_t top = s->window(s->arg, shown);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_title_bar_draw(&title.canvas, s->title, 0);
    if (s->count == 0) {
        const dk_canvas *b = &body.canvas;
        const char *empty = "NO ACTIONS";
        b->text(b, ((int32_t)b->width - b->text_width(b, empty)) / 2, ((int32_t)b->height - 6) / 2,
                empty);
    } else {
        draw_rows(&list.canvas, s, top, s->count - top < shown ? s->count - top : shown, &style);
        dk_scrollbar_draw(&bar.canvas, top, fit, s->count, 0);
    }
    dk_hint_strip_draw(&hint.canvas, s->note, 0);
}
