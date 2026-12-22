/* The SHORTCUTS page's draw (shortcuts_draw.h). */
#include <stddef.h>
#include <dk/ui/ui.h>
#include "shortcuts_draw.h"

enum {
    SHORTCUTS_WINDOW_MAX =
        8, /* the rows of the window the draw holds (the body shows DKSP_LIST_ROWS) */
    SHORTCUTS_COLUMN_GAP = 2, /* pixels between the label and the mark */
    SHORTCUTS_MARK_GAP = 4,   /* pixels between the mark and the keys */
    SHORTCUTS_MARK_TEXT = 2   /* one character and its end */
};

/* the characters a row can show before its keys, measured once so the column is as wide in every row */
static const char *const shortcuts_mark_samples[] = {"!", "*", "P", "+"};

void shortcuts_screen_init(shortcuts_screen *s)
{
    s->scroll = dk_scroll_text_make();
}

/* The rows of the window in `list`: label, mark and keys as columns, the cursor's row inverted and its label scrolling when it does not fit. */
static void shortcuts_draw_rows(const dk_canvas *list, shortcuts_screen *s, const dksp_page *page,
                                const dk_selection_row_style *style)
{
    dk_sub_canvas boxes[SHORTCUTS_WINDOW_MAX];
    dksp_row rows[SHORTCUTS_WINDOW_MAX];
    char marks[SHORTCUTS_WINDOW_MAX][SHORTCUTS_MARK_TEXT];
    const char *keys[SHORTCUTS_WINDOW_MAX];
    dk_column_spec spec[3];
    dk_column_cell cell[3];
    dk_column_row_view view;
    uint32_t count = dksp_page_count(page), top = dksp_page_top(page),
             cursor = dksp_page_cursor(page);
    uint32_t visible = dk_layout_list_visible(list, style->pitch), n = 0;
    if (visible > SHORTCUTS_WINDOW_MAX)
        visible = SHORTCUTS_WINDOW_MAX;
    while (n < visible && top + n < count) {
        dksp_page_row(page, top + n, &rows[n]);
        marks[n][0] = rows[n].mark;
        marks[n][1] = 0;
        keys[n] = rows[n].keys;
        n++;
    }
    dk_layout_list_rows(list, style->pitch, n, boxes);
    spec[0].rule = DK_COLUMN_FLEX;
    spec[0].width = 0;
    spec[0].gap_after = SHORTCUTS_COLUMN_GAP;
    spec[1].rule = DK_COLUMN_FIXED;
    spec[1].width =
        dk_layout_widest_text(list, shortcuts_mark_samples,
                              sizeof shortcuts_mark_samples / sizeof shortcuts_mark_samples[0]);
    spec[1].gap_after = SHORTCUTS_MARK_GAP;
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
        int selected = top + k == cursor;
        cell[0].text = rows[k].name;
        cell[1].text = marks[k][0] ? marks[k] : 0;
        cell[2].text = rows[k].keys;
        if (selected)
            dk_column_row_advance(&boxes[k].canvas, &view, &s->scroll, style);
        dk_column_row_draw(&boxes[k].canvas, &view, selected ? &s->scroll : 0, selected, style);
    }
}

void shortcuts_draw(const dk_canvas *c, shortcuts_screen *s, const dksp_page *page)
{
    const dk_selection_row_style style = dk_selection_row_style_stock_compact();
    dk_sub_canvas title, body, hint, list, bar;
    dksp_line line;
    uint32_t count = dksp_page_count(page);
    dk_layout_strips(c, &title, &body, &hint);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dksp_page_title(page, &line);
    dk_title_bar_draw(&title.canvas, line.text, 0);
    dk_layout_list_area(&body.canvas, &list, &bar);
    if (count == 0) {
        const dk_canvas *b = &body.canvas;
        const char *empty = "NO ACTIONS";
        b->text(b, ((int32_t)b->width - b->text_width(b, empty)) / 2, ((int32_t)b->height - 6) / 2,
                empty);
    } else {
        shortcuts_draw_rows(&list.canvas, s, page, &style);
        dk_scrollbar_draw(&bar.canvas, dksp_page_top(page),
                          dk_layout_list_visible(&list.canvas, style.pitch), count, 0);
    }
    dksp_page_note(page, &line);
    dk_hint_strip_draw(&hint.canvas, line.text, 0);
}
