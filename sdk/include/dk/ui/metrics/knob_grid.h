/**
 * @file dk/ui/metrics/knob_grid.h
 * These are the measurements of the knob cells of a parameter row and page.
 */
#ifndef DK_UI_METRICS_KNOB_GRID_H
#define DK_UI_METRICS_KNOB_GRID_H

#include <dk/ui/gen/knob_box.h>

enum {
    DK_PARAM_CELL_PITCH = 26, /**< the columns from the left edge of one cell to the next */
    DK_PARAM_ROW_PITCH = 27,  /**< the rows from the top edge of one row of cells to the next */
    DK_PARAM_CELL_W = 25,     /**< the width of a cell */
    DK_PARAM_LAYOUT_H =
        25, /**< the height of the stock cell, for layout only; for a box, use `DK_PARAM_ROW_H` */
    DK_PARAM_ROW_H = 26,    /**< the height of the box of a cell or a row of cells */
    DK_PARAM_TEXT_Y = 19,   /**< the top row of the text in a cell */
    DK_PARAM_PAGE_COLS = 4, /**< the columns of a parameter page */
    DK_PARAM_PAGE_ROWS = 2, /**< the rows of a parameter page */
    DK_PARAM_PAGE_X = -1,   /**< the left column of the first cell on the 99x53 page canvas */
    DK_PARAM_PAGE_Y = 0     /**< the top row of the first cell on the page canvas */
};

#endif
