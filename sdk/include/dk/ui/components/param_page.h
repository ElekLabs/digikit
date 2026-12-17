/* <dk/ui/components/param_page.h>: a parameter page, the grid of knob cells of the stock knob pages drawn on a `dk_canvas`: 4 columns by 2 rows by default (finding 203 section 7), the
   cells in the boxes of `dk_layout_grid_cell` over `dk_knob_grid` (the one rule for cell boxes, <dk/ui/layout/grid.h>). The page has no state of its own: the caller passes the cells of the page
   on every draw. A cell of the grid past the caller's cells draws the empty placeholder (`DK_CELL_EMPTY` of <dk/ui/components/param_row.h>), as the stock page does for a page with
   fewer than 8 parameters. Other layouts go through the style (one row of 4, 3 columns by 2); the default is the stock 4 x 2. Hand-written; no allocation. */
#ifndef DK_UI_COMPONENTS_PARAM_PAGE_H
#define DK_UI_COMPONENTS_PARAM_PAGE_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_row.h>

/** The grid of a parameter page. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_param_page_style {
    uint32_t cols; /**< cells in a row of the grid; at least 1 */
    uint32_t rows; /**< rows of the grid */
    int32_t
        x; /**< the first cell's box from the left of the page's box (it may be negative: the stock grid starts left of the canvas) */
    int32_t y; /**< and from its top */
} dk_param_page_style;

/**
 * The stock style, from <dk/ui/metrics/knob_grid.h>: 4 columns, 2 rows, at the stock origin of the 99 x 53 page canvas.
 * @return the stock measurements
 */
static inline dk_param_page_style dk_param_page_style_stock(void)
{
    dk_param_page_style s = {DK_PARAM_PAGE_COLS, DK_PARAM_PAGE_ROWS, DK_PARAM_PAGE_X,
                             DK_PARAM_PAGE_Y};
    return s;
}

/**
 * Draws a parameter page in `c`, which is its box: `cols * rows` cells row by row, the first `n` from `cells` and the rest as the empty placeholder.
 * @param c the page's box
 * @param cells the cells of the page; cell k is `cells[k]`
 * @param n the number of cells; the cells past `cols * rows` are not drawn
 * @param knob the default knob of the cells with no glyph, or NULL for none
 * @param page the grid; NULL for the stock one
 * @param style the measurements of a cell; NULL for the stock style
 */
static inline void dk_param_page_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                                      const dk_glyph *knob, const dk_param_page_style *page,
                                      const dk_param_row_style *style)
{
    static const dk_param_cell empty = {.state = DK_CELL_EMPTY};
    dk_param_page_style stock;
    dk_sub_canvas area;
    dk_grid grid;
    if (!c)
        return;
    if (!page) {
        stock = dk_param_page_style_stock();
        page = &stock;
    }
    if (page->cols < 1)
        return;
    grid = dk_knob_grid(page->cols);
    area = dk_canvas_sub(c, page->x, page->y, (int32_t)c->width - page->x,
                         (int32_t)c->height - page->y);
    for (uint32_t k = 0; k < page->cols * page->rows; k++) {
        dk_sub_canvas cell = dk_layout_grid_cell(&area.canvas, &grid, k);
        dk_param_cell_draw(&cell.canvas, k < n ? &cells[k] : &empty, knob, style);
    }
}

#endif
