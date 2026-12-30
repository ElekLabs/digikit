/**
 * @file dk/ui/layout/knob_grid.h
 * The knob grid is the grid of knob cells of a stock parameter page: cells of 25x26 pixels, 26 pixels apart across and 27 down.
 *
 * Use it to put your own drawing on the same places as the knob cells. Get the grid with `dk_knob_grid`, or the boxes with `dk_layout_knob_grid`.
 */
#ifndef DK_UI_LAYOUT_KNOB_GRID_H
#define DK_UI_LAYOUT_KNOB_GRID_H
/* For maintainers: the stock grid is finding 188; the numbers are in <dk/ui/metrics/knob_grid.h>. A machine page module in modules/machine uses `dk_layout_knob_grid` and `dk_layout_knob_cells`. */
#include <dk/ui/layout/grid.h>
#include <dk/ui/metrics/knob_grid.h>

/**
 * Returns the knob grid with `cols` columns.
 * @param cols the number of cells in a row; 0 for one row
 * @return the grid, for `dk_layout_grid`
 */
static inline dk_grid dk_knob_grid(uint32_t cols)
{
    dk_grid g = {cols, DK_PARAM_CELL_W, DK_PARAM_ROW_H, DK_PARAM_CELL_PITCH, DK_PARAM_ROW_PITCH};
    return g;
}

/**
 * Writes the boxes of `n` knob cells, row by row.
 * @param box the box where the grid starts, at its top left pixel
 * @param cols the number of cells in a row; 0 for one row
 * @param n the number of cells; 0 writes nothing
 * @param out room for `n` boxes; cell k is `out[k]`
 */
static inline void dk_layout_knob_grid(const dk_canvas *box, uint32_t cols, uint32_t n,
                                       dk_sub_canvas out[])
{
    const dk_grid g = dk_knob_grid(cols);
    dk_layout_grid(box, &g, n, out);
}

/**
 * Writes the boxes of `n` knob cells in one row, as `dk_param_row_draw` places them.
 * @param box the box where the row starts
 * @param n the number of cells; 0 writes nothing
 * @param out room for `n` boxes, from left to right
 */
static inline void dk_layout_knob_cells(const dk_canvas *box, uint32_t n, dk_sub_canvas out[])
{
    dk_layout_knob_grid(box, 0, n, out);
}

#endif
