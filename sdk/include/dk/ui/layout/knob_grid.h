/* <dk/ui/layout/knob_grid.h>: the stock knob page's cell grid as a `dk_grid` (finding 188): cells of DK_PARAM_CELL_W x DK_PARAM_ROW_H pixels (the stock cell and one row for the highlight's descender row; the positions follow DK_PARAM_LAYOUT_H) at a pitch of DK_PARAM_CELL_PITCH across
   and DK_PARAM_ROW_PITCH down (<dk/ui/metrics/knob_grid.h> holds the numbers: the one source the parameter row draws with). `dk_layout_grid` and `dk_layout_grid_cell` (<dk/ui/layout/grid.h>)
   lay it out. `dk_layout_knob_grid` and `dk_layout_knob_cells` stay as the stock instance of `dk_grid` for the machine pages that lay an overlay out on the stock knob cells (the user is a page module in modules/machine; its pages stay byte for byte as they were).
   Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_KNOB_GRID_H
#define DK_UI_LAYOUT_KNOB_GRID_H
#include <dk/ui/layout/grid.h>
#include <dk/ui/metrics/knob_grid.h>

/**
 * The stock knob grid of `cols` columns.
 * @param cols the cells in a row; 0 for a single row (the parameter row)
 * @return the grid, to lay out with `dk_layout_grid`
 */
static inline dk_grid dk_knob_grid(uint32_t cols)
{
    dk_grid g = {cols, DK_PARAM_CELL_W, DK_PARAM_ROW_H, DK_PARAM_CELL_PITCH, DK_PARAM_ROW_PITCH};
    return g;
}

/**
 * The boxes of `n` knob cells in a grid of `cols` columns, row by row (`dk_layout_grid` over `dk_knob_grid`). `cols` = 0 counts as `n` (one row).
 * @param box the box the grid starts in (at its top-left pixel)
 * @param cols the cells in a row of the grid; 0 for one row of `n`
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
 * The boxes of `n` knob cells across `box`, one row (the layout of `dk_param_row_draw`).
 * @param box the box the row starts in
 * @param n the number of cells; 0 writes nothing
 * @param out room for `n` boxes, left to right
 */
static inline void dk_layout_knob_cells(const dk_canvas *box, uint32_t n, dk_sub_canvas out[])
{
    dk_layout_knob_grid(box, 0, n, out);
}

#endif
