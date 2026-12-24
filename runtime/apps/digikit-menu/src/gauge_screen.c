/* The gauge page's screen (gauge_screen.h). */
#include "gauge_screen.h"

enum {
    GAUGE_LABEL_W = 46, /* the label column */
    GAUGE_VALUE_W = 34, /* the value column */
    GAUGE_BAR_H = 5,
    GAUGE_GAP = 3 /* clear columns between the bar and the value */
};

static void gauge_row(const dk_canvas *row, const dkm_gauge *g)
{
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    const int32_t sizes[3] = {GAUGE_LABEL_W, 0, GAUGE_VALUE_W};
    dk_sub_canvas col[3];
    if (!g->value[0]) { /* a note: the whole row is its text */
        dk_selection_row_draw(row, 0, g->label, 0, &compact);
        return;
    }
    dk_layout_cols_sized(row, 3, 0, sizes, col);
    dk_selection_row_draw(&col[0].canvas, 0, g->label, 0, &compact);
    if (g->max) {
        dk_sub_canvas room = dk_layout_inset(&col[1].canvas, 0, 0, GAUGE_GAP, 0);
        dk_sub_canvas bar = dk_layout_place(&room.canvas, (int32_t)room.canvas.width, GAUGE_BAR_H,
                                            DK_ALIGN_LEFT, DK_ALIGN_MIDDLE);
        dk_value_bar_draw(&bar.canvas, g->level, g->max, 0);
    }
    dk_selection_row_draw(&col[2].canvas, 0, g->value, 0, &compact);
}

uint32_t gauge_screen_draw(const dk_canvas *c, const gauge_screen *s)
{
    const dk_scrollbar_style bar_style = dk_scrollbar_style_stock();
    const int32_t sizes[2] = {DK_STRIP_TITLE_H, 0};
    dk_sub_canvas part[2], list = {0}, bar = {0};
    uint32_t fit;
    int scrolls;
    dk_layout_rows_sized(c, 2, 0, sizes, part);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_title_bar_draw(&part[0].canvas, s->title, 0);
    fit = dk_layout_list_visible(&part[1].canvas, DK_LIST_COMPACT_PITCH);
    scrolls = s->count > fit;
    if (scrolls)
        dk_layout_list_area(&part[1].canvas, &list, &bar);
    else
        list = dk_canvas_sub(&part[1].canvas, 0, 0, (int32_t)part[1].canvas.width,
                             (int32_t)part[1].canvas.height);
    for (uint32_t i = 0; i < fit && s->first + i < s->count; i++) {
        const dk_sub_canvas row = dk_canvas_sub(&list.canvas, 0, (int32_t)i * DK_LIST_COMPACT_PITCH,
                                                (int32_t)list.canvas.width, DK_LIST_COMPACT_PITCH);
        gauge_row(&row.canvas, &s->rows[s->first + i]);
    }
    if (scrolls)
        dk_scrollbar_draw(&bar.canvas, s->first, fit, s->count, &bar_style);
    return fit;
}
