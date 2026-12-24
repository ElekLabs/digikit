/**
 * @file dk/ui/components/track_grid.h
 * The track grid is a screen with 16 cells in two rows, one for each track, that the TRIG keys switch.
 *
 * Use it for a screen where the user selects tracks. Give `dk_track_grid_draw` the title, the cells and, when you need them, labels over groups of cells and page dots. The screen takes no input: you keep the state of each cell, for example with `TrackToggle` of the dkcontrols crate.
 */
#ifndef DK_UI_COMPONENTS_TRACK_GRID_H
#define DK_UI_COMPONENTS_TRACK_GRID_H
/* For maintainers: the stock screens are CONTROL ALL CONFIG and COMPRESSOR ROUTING (finding 211). The numbers are in <dk/ui/metrics/track_grid.h>. */
#include <dk/platform/canvas.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/layout/grid.h>
#include <dk/ui/metrics/track_grid.h>
#include <dk/ui/widgets/track_cell.h>
#include <dk/ui/widgets/trig_hint.h>

/** A label over the cells `first` to `last` of the first row. */
typedef struct dk_track_span {
    uint32_t
        first; /**< the first cell of the label; a label that leaves the first row is not drawn */
    uint32_t last;     /**< the last cell of the label, not before `first` */
    const char *label; /**< the text, in the centre over the cells; NULL for none */
    int32_t
        bracket; /**< not 0: draws a bracket from the first to the last cell, with the label in its gap */
} dk_track_span;

/** What the screen shows. Fill it on each draw. */
typedef struct dk_track_grid {
    const char *title;          /**< the text of the title bar; NULL for a bar with no text */
    const char *subtitle;       /**< the line under the title, in the centre; NULL for none */
    const dk_track_cell *cells; /**< the cells, row by row */
    uint32_t n;                 /**< the number of cells; the other places are empty */
    const dk_track_span *spans; /**< the labels over groups of cells, or NULL */
    uint32_t span_count;        /**< the number of labels */
    const dk_paging *
        paging; /**< the current page and the number of pages, for the page dots, for example from `dk_focus_toggle_paging`; NULL for no dots */
    uint32_t trigs; /**< the last TRIG key that the footer names; 0 is 16 */
} dk_track_grid;

/** The measurements of the screen. Get them with `dk_track_grid_style_stock`, change the fields that you need, and give the struct to `dk_track_grid_draw`. */
typedef struct dk_track_grid_style {
    dk_grid grid;          /**< the columns, cell size and pitch of the grid */
    int32_t x;             /**< the left column of the first cell */
    int32_t y;             /**< the top row of the first cell */
    int32_t subtitle_y;    /**< the top row of the subtitle */
    int32_t span_y;        /**< the top row of the labels over groups */
    int32_t bracket_y;     /**< the top row of the bracket; the bracket is 3 rows high */
    int32_t bracket_left;  /**< the columns from the left edge of the first cell to the bracket */
    int32_t bracket_right; /**< the columns from the bracket to the right edge of the last cell */
    int32_t bracket_leg; /**< the length of the top line of the bracket on each side of the label */
    int32_t dots_x;      /**< the left column of the box of the page dots */
    int32_t dots_y;      /**< the top row of the box of the page dots */
    int32_t dots_w;      /**< the width of the box of the page dots */
    int32_t dots_h;      /**< the height of the box of the page dots */
} dk_track_grid_style;

/**
 * Returns the style of the stock track grid screen.
 * @return the style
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
 * Draws the bracket of a label: at each end, a top line of `leg` columns and a short leg down.
 * @param c the box to draw in; not NULL, with a `fill_rect` call
 * @param left the column of the left end
 * @param right the column of the right end
 * @param top the row of the top line
 * @param leg the length of each top line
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
 * Writes the number of cell `k` (`k + 1`) as text. The number is taken modulo 1000.
 * @param k the cell, from 0
 * @param out room for 4 characters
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
 * Draws the screen in the box `c`: it clears the box, then draws the title bar, the grid, the labels, the page dots and the footer. An on or off cell with no label shows its number.
 * @param c the box of the screen; the call draws nothing when `c` is NULL or has no `fill_rect`, `text` or `text_width` call
 * @param grid what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 * @since runtime 0.20.6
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
