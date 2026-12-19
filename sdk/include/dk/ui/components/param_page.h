/* <dk/ui/components/param_page.h>: a parameter page, the grid of knob cells of the stock knob pages drawn on a `dk_canvas`: 4 columns by 2 rows by default (finding 203 section 7), the
   cells in the boxes of `dk_layout_grid_cell` over `dk_knob_grid` (the one rule for cell boxes, <dk/ui/layout/grid.h>). The page has no state of its own: the caller passes the cells of the page
   on every draw. A cell of the grid past the caller's cells draws the empty placeholder (`DK_CELL_EMPTY` of <dk/ui/components/param_row.h>), as the stock page does for a page with
   fewer than 8 parameters. Other layouts go through the style (one row of 4, 3 columns by 2); the default is the stock 4 x 2. Hand-written; no allocation.

   The drawing lives once in the system package (runtime/apps/ui-components/src/param_page.c), a module reaches it through the import declared below, and the host stories compile the same file (see
   <dk/ui/components/param_row.h>). This header keeps the style, the metrics and the declaration. Flashed code never includes it. */
#ifndef DK_UI_COMPONENTS_PARAM_PAGE_H
#define DK_UI_COMPONENTS_PARAM_PAGE_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_row.h>

enum {
    DK_PARAM_PAGE_STYLE_VERSION = 1 /* the version of `dk_param_page_style` this header describes */
};

/** The grid of a parameter page. Plain data: start from `dk_param_page_style_stock()`, change a field, pass it. It crosses into the system package, so `size` and `version` come first
 *  and every draw checks both (see `dk_param_row_style`). */
typedef struct dk_param_page_style {
    uint16_t size;    /**< bytes of this struct, written by `dk_param_page_style_stock` */
    uint16_t version; /**< `DK_PARAM_PAGE_STYLE_VERSION`, written by `dk_param_page_style_stock` */
    uint32_t cols;    /**< cells in a row of the grid; at least 1 */
    uint32_t rows;    /**< rows of the grid */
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
    dk_param_page_style s = {(uint16_t)sizeof(dk_param_page_style),
                             DK_PARAM_PAGE_STYLE_VERSION,
                             DK_PARAM_PAGE_COLS,
                             DK_PARAM_PAGE_ROWS,
                             DK_PARAM_PAGE_X,
                             DK_PARAM_PAGE_Y};
    return s;
}

/**
 * Draws a parameter page in `c`, which is its box: `cols * rows` cells row by row, the first `n` from `cells` and the rest as the empty placeholder.
 * @param c the page's box
 * @param cells the cells of the page; cell k is `cells[k]`
 * @param n the number of cells; the cells past `cols * rows` are not drawn
 * @param knob the default knob of the cells with no glyph, or NULL for none
 * @param page the grid, made by `dk_param_page_style_stock`; NULL for the stock one
 * @param style the measurements of a cell, made by `dk_param_row_style_stock`; NULL for the stock style
 */
void dk_param_page_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                        const dk_glyph *knob, const dk_param_page_style *page,
                        const dk_param_row_style *style);

#endif
