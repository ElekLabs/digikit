/* <dk/ui/components/track_grid.h>: the track toggle grid screen (finding 211 [D]): the stock CONTROL ALL CONFIG ("SELECT AFFECTED TRACKS:") and COMPRESSOR ROUTING ("SELECT TRACKS:", and a second page
   of L, R and FX cells under the label "IN" and "SEND") draw it, and a screen that lets the TRIG keys switch something per track uses it. It fills the box it is given, the screen: the title
   bar, a subtitle line, the grid of 2 rows of 8 cells (<dk/ui/widgets/track_cell.h>, in the boxes of `dk_layout_grid`), an optional label over a span of cells of the first row (with a bracket
   when asked), the page dots at the right edge when its `paging` has 2 pages or more, and the footer hint "TRG 1-16" (to `trigs`) (<dk/ui/widgets/trig_hint.h>). It has no state and takes no input: the caller owns
   which cells are on and passes the cells on every draw (the behaviour of the TRIG keys is `TrackToggle` of the dkcontrols crate). A cell past the caller's cells is empty; a cell with no
   label shows its number in the grid (1 for the first). Numbers, positions and sizes come from <dk/ui/metrics/track_grid.h>. */
#ifndef DK_UI_COMPONENTS_TRACK_GRID_H
#define DK_UI_COMPONENTS_TRACK_GRID_H
#include <dk/platform/canvas.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/layout/grid.h>
#include <dk/ui/metrics/track_grid.h>
#include <dk/ui/widgets/track_cell.h>
#include <dk/ui/widgets/trig_hint.h>

/** A label over the cells `first` to `last` of the grid's first row. Plain data. */
typedef struct dk_track_span {
    uint32_t first;    /**< the first cell of the span; a span outside the first row is not drawn */
    uint32_t last;     /**< the last cell of the span, `first` or more */
    const char *label; /**< the text, centred over the span; NULL for none */
    int32_t
        bracket; /**< nonzero: a bracket drawn from the span's first to its last cell, the label in its gap */
} dk_track_span;

/** What the screen shows. Plain data: the caller fills it on every draw. */
typedef struct dk_track_grid {
    const char *title;          /**< the title bar's text; NULL for a bar without text */
    const char *subtitle;       /**< the line under it, centred; NULL for none */
    const dk_track_cell *cells; /**< the cells in reading order, row by row */
    uint32_t n;                 /**< the cells given; the rest of the grid is empty */
    const dk_track_span *spans; /**< the labels over spans of cells, or NULL */
    uint32_t span_count;        /**< the spans given */
    const dk_paging *
        paging; /**< the page shown and the pages, for the page dots: the toggle's own (`dk_focus_toggle_paging`); NULL is one page, no dots */
    uint32_t
        trigs; /**< the last TRIG key the footer names (<dk/ui/widgets/trig_hint.h>); 0 is 16 */
} dk_track_grid;

/** The measurements of the screen. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_track_grid_style {
    dk_grid grid;          /**< the shape of the cell grid */
    int32_t x;             /**< the first cell's left column */
    int32_t y;             /**< and its top row */
    int32_t subtitle_y;    /**< the subtitle's top row */
    int32_t span_y;        /**< the span label's top row */
    int32_t bracket_y;     /**< the bracket's top row; it covers 3 rows */
    int32_t bracket_left;  /**< the bracket's left edge, columns right of the span's left edge */
    int32_t bracket_right; /**< the bracket's right edge, columns left of the span's right edge */
    int32_t bracket_leg;   /**< the bracket's top line on each side of the label, in columns */
    int32_t dots_x;        /**< the page dots' box: left column */
    int32_t dots_y;        /**< top row */
    int32_t dots_w;        /**< width */
    int32_t dots_h;        /**< height */
} dk_track_grid_style;

/**
 * The stock style, from <dk/ui/metrics/track_grid.h>.
 * @return the stock measurements
 */
static inline dk_track_grid_style dk_track_grid_style_stock(void)
{
    dk_track_grid_style s = {{DK_TRACK_GRID_COLS, DK_TRACK_GRID_CELL_W, DK_TRACK_GRID_CELL_H,
                              DK_TRACK_GRID_PITCH_X, DK_TRACK_GRID_PITCH_Y},
                             DK_TRACK_GRID_X,
                             DK_TRACK_GRID_Y,
                             DK_TRACK_GRID_SUBTITLE_Y,
                             DK_TRACK_GRID_SPAN_Y,
                             DK_TRACK_GRID_BRACKET_Y,
                             DK_TRACK_GRID_BRACKET_LEFT,
                             DK_TRACK_GRID_BRACKET_RIGHT,
                             DK_TRACK_GRID_BRACKET_LEG,
                             DK_TRACK_GRID_DOTS_X,
                             DK_TRACK_GRID_DOTS_Y,
                             DK_TRACK_GRID_DOTS_W,
                             DK_TRACK_GRID_DOTS_H};
    return s;
}

/**
 * The bracket of a span: the top line of `leg` columns at each end, one column inside the end, and the end's column down 2 more rows.
 * @param c the box to draw in
 * @param left the column of the bracket's left end
 * @param right the column of its right end
 * @param top the row of its top line
 * @param leg the columns of the top line on each side
 */
static inline void dk_track_span_bracket(const dk_canvas *c, int32_t left, int32_t right,
                                         int32_t top, int32_t leg)
{
    c->fill_rect(c, left + 1, top, left + leg, top, 1);
    c->fill_rect(c, left, top + 1, left, top + 2, 1);
    c->fill_rect(c, right - leg, top, right - 1, top, 1);
    c->fill_rect(c, right, top + 1, right, top + 2, 1);
}

/**
 * The number k + 1 as text.
 * @param k the cell, counted from 0
 * @param out room for 4 characters (a grid has few cells; the number is taken modulo 1000)
 * @return `out`
 */
static inline const char *dk_track_cell_number(uint32_t k, char out[4])
{
    uint32_t v = (k + 1) % 1000, digits = v >= 100 ? 3 : v >= 10 ? 2 : 1;
    out[digits] = 0;
    for (uint32_t i = digits; i > 0; i--, v /= 10)
        out[i - 1] = (char)('0' + v % 10);
    return out;
}

/**
 * Draws the screen in `c`, which is its box.
 * @param c the box, the screen; NULL or a canvas without the calls draws nothing
 * @param grid what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_track_grid_draw(const dk_canvas *c, const dk_track_grid *grid,
                                      const dk_track_grid_style *style)
{
    static const dk_track_cell empty = {0, DK_TRACK_CELL_EMPTY, 0};
    dk_track_grid_style stock;
    dk_sub_canvas area, strip, dots;
    uint32_t cols;
    if (!c || !grid || !c->fill_rect || !c->text || !c->text_width)
        return;
    if (!style) {
        stock = dk_track_grid_style_stock();
        style = &stock;
    }
    cols = style->grid.cols;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    strip = dk_canvas_sub(c, 0, 0, (int32_t)c->width, DK_STRIP_TITLE_H);
    dk_title_bar_draw(&strip.canvas, grid->title, NULL);
    if (grid->subtitle)
        c->text(c, ((int32_t)c->width - c->text_width(c, grid->subtitle)) / 2, style->subtitle_y,
                grid->subtitle);
    area = dk_canvas_sub(c, style->x, style->y, (int32_t)c->width - style->x,
                         (int32_t)c->height - style->y);
    for (uint32_t k = 0; k < cols * DK_TRACK_GRID_ROWS; k++) {
        dk_sub_canvas box = dk_layout_grid_cell(&area.canvas, &style->grid, k);
        dk_track_cell cell = k < grid->n && grid->cells ? grid->cells[k] : empty;
        char number[4];
        if (!cell.label && (cell.state == DK_TRACK_CELL_ON || cell.state == DK_TRACK_CELL_OFF))
            cell.label = dk_track_cell_number(k, number);
        dk_track_cell_draw(&box.canvas, &cell, NULL);
    }
    for (uint32_t i = 0; grid->spans && i < grid->span_count; i++) {
        const dk_track_span *s = &grid->spans[i];
        int32_t left, right;
        if (s->first > s->last || s->last >= cols)
            continue;
        left = area.x + dk_layout_grid_x(&style->grid, s->first);
        right = area.x + dk_layout_grid_x(&style->grid, s->last) + style->grid.cell_w - 1;
        if (s->bracket)
            dk_track_span_bracket(c, left + style->bracket_left, right - style->bracket_right,
                                  style->bracket_y, style->bracket_leg);
        if (s->label)
            c->text(c, left + (right - left + 1 - c->text_width(c, s->label)) / 2, style->span_y,
                    s->label);
    }
    dots = dk_canvas_sub(c, style->dots_x, style->dots_y, style->dots_w, style->dots_h);
    dk_page_dots_draw(&dots.canvas, grid->paging ? grid->paging->page : 0,
                      grid->paging ? grid->paging->pages : 1, NULL);
    dk_trig_hint_draw(c, grid->trigs, NULL);
}

#endif
