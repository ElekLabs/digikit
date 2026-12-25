/* The screen of the menu's read-only pages (rows_screen.h). */
#include "rows_screen.h"
#include <dk/ui/components/column_row.h>
#include "dkm_wrap.h"

enum {
    GAUGE_LABEL_W = 46, /* the label column of a gauge row */
    GAUGE_VALUE_W = 34, /* its value column */
    GAUGE_BAR_H = 5,
    GAUGE_GAP = 3, /* clear columns between the bar and the value */
    PIECE_MAX = 63
};

static void gauge_row(const dk_canvas *row, const dkm_row *r)
{
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    const int32_t sizes[3] = {GAUGE_LABEL_W, 0, GAUGE_VALUE_W};
    dk_sub_canvas col[3];
    if (!r->value[0]) { /* a note: the whole row is its text */
        dk_selection_row_draw(row, 0, r->label, 0, &compact);
        return;
    }
    dk_layout_cols_sized(row, 3, 0, sizes, col);
    dk_selection_row_draw(&col[0].canvas, 0, r->label, 0, &compact);
    if (r->max) {
        dk_sub_canvas room = dk_layout_inset(&col[1].canvas, 0, 0, GAUGE_GAP, 0);
        dk_sub_canvas bar = dk_layout_place(&room.canvas, (int32_t)room.canvas.width, GAUGE_BAR_H,
                                            DK_ALIGN_LEFT, DK_ALIGN_MIDDLE);
        dk_value_bar_draw(&bar.canvas, r->level, r->max, 0);
    }
    dk_selection_row_draw(&col[2].canvas, 0, r->value, 0, &compact);
}

/* The columns of a row of label and value: the label `labels` wide, or the whole row for a note's piece (`value` 0). */
static void columns(dk_column_spec spec[2], int value, int32_t labels)
{
    spec[0] = (dk_column_spec){value ? DK_COLUMN_FIXED : DK_COLUMN_FLEX, value ? labels : 0,
                               value ? DK_BROWSER_TAG_GAP : 0};
    spec[1] = (dk_column_spec){DK_COLUMN_FLEX, 0, 0};
}

/* A row of one or two columns: `value` NULL for a note's piece. */
static void column_row(const dk_canvas *row, const char *label, const char *value, int32_t labels)
{
    dk_column_spec spec[2];
    const dk_column_cell cell[2] = {{label, DK_ALIGN_LEFT}, {value, DK_ALIGN_LEFT}};
    const dk_column_row_view view = {0, value ? 2u : 1u, spec, cell};
    columns(spec, value != 0, labels);
    dk_column_row_draw(row, &view, 0, 0, 0);
}

/* The columns a value's text has on a row of `width`: what `column_row` will give its box. */
static int32_t value_room(const dk_canvas *c, int32_t width, int32_t labels)
{
    dk_column_spec spec[2];
    const dk_column_row_view view = {0, 2u, spec, 0};
    dk_sub_canvas row = dk_canvas_sub(c, 0, 0, width, DK_LIST_COMPACT_PITCH), room, box[2];
    columns(spec, 1, labels);
    room = dk_column_row_room(&row.canvas, &view, 0);
    dk_layout_row_columns(&room.canvas, 2, spec, box);
    return (int32_t)box[1].canvas.width;
}

/* The widest label of the rows that have a value. */
static int32_t widest_label(const dk_canvas *c, const rows_screen *s, uint32_t count)
{
    int32_t widest = 0;
    dkm_row r;
    for (uint32_t i = 0; i < count; i++) {
        s->row(s->arg, i, &r);
        if (r.value[0]) {
            const int32_t w = c->text_width(c, r.label);
            widest = w > widest ? w : widest;
        }
    }
    return widest;
}

/* The lines of the page in a column of `width` columns; draws those in the window into `list` when it is not NULL. A note wraps by the width of the column, a value by the room its label leaves;
   a gauge row is one line. */
static uint32_t lines(const dk_canvas *c, const rows_screen *s, int32_t width,
                      const dk_canvas *list, uint32_t fit)
{
    dkm_row r;
    const uint32_t count = s->row(s->arg, 0, &r);
    const int32_t labels = s->gauges ? 0 : widest_label(c, s, count);
    uint32_t k = 0;
    for (uint32_t i = 0; i < count; i++) {
        uint32_t pos = 0;
        s->row(s->arg, i, &r);
        const int note = !r.value[0];
        const char *text = note ? r.label : r.value;
        const int32_t room = note ? width : value_room(c, width, labels);
        do {
            const uint32_t from = pos;
            const uint32_t len = s->gauges ? 0 : dk_page_row(c, text, &pos, room);
            if (list && k >= s->first && k - s->first < fit) {
                const dk_sub_canvas row =
                    dk_canvas_sub(list, 0, (int32_t)(k - s->first) * DK_LIST_COMPACT_PITCH,
                                  (int32_t)list->width, DK_LIST_COMPACT_PITCH);
                if (s->gauges) {
                    gauge_row(&row.canvas, &r);
                } else {
                    char piece[PIECE_MAX + 1];
                    for (uint32_t j = 0; j < len; j++)
                        piece[j] = text[from + j];
                    piece[len] = 0;
                    if (note)
                        column_row(&row.canvas, piece, 0, 0);
                    else
                        column_row(&row.canvas, from ? "" : r.label, piece, labels);
                }
            }
            k++;
        } while (pos && text[pos]);
    }
    return k;
}

/* The box of the rows: under the title bar. */
static dk_sub_canvas body(const dk_canvas *c, dk_sub_canvas *title)
{
    const int32_t sizes[2] = {DK_STRIP_TITLE_H, 0};
    dk_sub_canvas part[2];
    dk_layout_rows_sized(c, 2, 0, sizes, part);
    *title = part[0];
    return part[1];
}

rows_screen_lines rows_screen_draw(const dk_canvas *c, const rows_screen *s)
{
    const dk_scrollbar_style bar_style = dk_scrollbar_style_stock();
    const int32_t cols[2] = {DK_PANEL_LEFT_W, 0};
    dk_sub_canvas title, under = body(c, &title), col[2], list = {0}, bar = {0};
    const dk_canvas *room = &under.canvas;
    rows_screen_lines out;
    int scrolls;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_title_bar_draw(&title.canvas, s->title, 0);
    if (s->picture) {
        dk_layout_cols_sized(&under.canvas, 2, 0, cols, col);
        room = &col[1].canvas;
        if (c->glyph) {
            const dk_sub_canvas level =
                dk_canvas_sub(&col[0].canvas, 0, 0, (int32_t)col[0].canvas.width,
                              ROWS_SCREEN_PICTURE_ROWS * DK_LIST_COMPACT_PITCH);
            dk_sub_canvas mark = dk_layout_place(&level.canvas, s->picture->w, s->picture->h,
                                                 DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
            mark.canvas.glyph(&mark.canvas, s->picture, 0, 0, 0);
        }
    }
    out.fit = dk_layout_list_visible(room, DK_LIST_COMPACT_PITCH);
    scrolls = lines(c, s, (int32_t)room->width, 0, 0) > out.fit;
    if (scrolls)
        dk_layout_list_area(room, &list, &bar);
    else
        list = dk_canvas_sub(room, 0, 0, (int32_t)room->width, (int32_t)room->height);
    out.lines = lines(c, s, (int32_t)list.canvas.width, &list.canvas, out.fit);
    if (scrolls)
        dk_scrollbar_draw(&bar.canvas, s->first, out.fit, out.lines, &bar_style);
    return out;
}
