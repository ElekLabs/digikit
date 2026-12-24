/* The ABOUT page's screen (about_screen.h). */
#include "about_screen.h"
#include <dk/ui/components/column_row.h>
#include "../../ui-components/src/scroll_page.h" /* the one wrapping of a text by width */

enum { ABOUT_ROW_MAX = 63 };

/* The lines of the page in a column of `width` columns: each problem wrapped, then the rows. Draws those in the window into `list` when it is not NULL. */
static uint32_t about_lines(const dk_canvas *c, const about_screen *s, int32_t width,
                            const dk_canvas *list, uint32_t fit)
{
    const dk_column_spec text_spec = {DK_COLUMN_FLEX, 0, 0};
    uint32_t k = 0;
    for (uint32_t i = 0; i < s->problem_count; i++) {
        uint32_t pos = 0;
        do {
            const uint32_t from = pos;
            const uint32_t len = dk_page_row(c, s->problems[i], &pos, width);
            if (list && k >= s->first && k - s->first < fit) {
                char text[ABOUT_ROW_MAX + 1];
                dk_column_cell cell = {text, DK_ALIGN_LEFT};
                const dk_column_row_view view = {0, 1, &text_spec, &cell};
                const dk_sub_canvas row =
                    dk_canvas_sub(list, 0, (int32_t)(k - s->first) * DK_LIST_COMPACT_PITCH,
                                  (int32_t)list->width, DK_LIST_COMPACT_PITCH);
                for (uint32_t j = 0; j < len; j++)
                    text[j] = s->problems[i][from + j];
                text[len] = 0;
                dk_column_row_draw(&row.canvas, &view, 0, 0, 0);
            }
            k++;
        } while (s->problems[i][pos]);
    }
    for (uint32_t i = 0; i < s->count; i++, k++) {
        if (list && k >= s->first && k - s->first < fit) {
            const dk_column_spec spec[2] = {{DK_COLUMN_FIXED,
                                             dk_layout_widest_text(list, s->labels, s->count),
                                             DK_BROWSER_TAG_GAP},
                                            {DK_COLUMN_FLEX, 0, 0}};
            const dk_column_cell cell[2] = {{s->labels[i], DK_ALIGN_LEFT},
                                            {s->values[i], DK_ALIGN_LEFT}};
            const dk_column_row_view view = {0, 2, spec, cell};
            const dk_sub_canvas row =
                dk_canvas_sub(list, 0, (int32_t)(k - s->first) * DK_LIST_COMPACT_PITCH,
                              (int32_t)list->width, DK_LIST_COMPACT_PITCH);
            dk_column_row_draw(&row.canvas, &view, 0, 0, 0);
        }
    }
    return k;
}

about_screen_lines about_screen_draw(const dk_canvas *c, const about_screen *s)
{
    const dk_scrollbar_style bar_style = dk_scrollbar_style_stock();
    const int32_t rows[2] = {DK_STRIP_TITLE_H, 0};
    const int32_t cols[2] = {DK_PANEL_LEFT_W, 0};
    dk_sub_canvas part[2], col[2], list = {0}, bar = {0};
    about_screen_lines out;
    int scrolls;
    dk_layout_rows_sized(c, 2, 0, rows, part);
    dk_layout_cols_sized(&part[1].canvas, 2, 0, cols, col);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_title_bar_draw(&part[0].canvas, "ABOUT", 0);
    if (s->logo && c->glyph) {
        dk_sub_canvas mark = dk_layout_place(&col[0].canvas, s->logo->w, s->logo->h,
                                             DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
        mark.canvas.glyph(&mark.canvas, s->logo, 0, 0, 0);
    }
    out.fit = dk_layout_list_visible(&col[1].canvas, DK_LIST_COMPACT_PITCH);
    scrolls = about_lines(c, s, (int32_t)col[1].canvas.width, 0, 0) > out.fit;
    if (scrolls)
        dk_layout_list_area(&col[1].canvas, &list, &bar);
    else
        list = dk_canvas_sub(&col[1].canvas, 0, 0, (int32_t)col[1].canvas.width,
                             (int32_t)col[1].canvas.height);
    out.lines = about_lines(c, s, (int32_t)list.canvas.width, &list.canvas, out.fit);
    if (scrolls)
        dk_scrollbar_draw(&bar.canvas, s->first, out.fit, out.lines, &bar_style);
    return out;
}
