/* <dk/ui/layout/knob_grid.h>: the stock knob page's cell grid as a `dk_grid` (finding 188): cells of DK_PARAM_CELL_W x DK_PARAM_CELL_H pixels at a pitch of DK_PARAM_CELL_PITCH across
   and DK_PARAM_ROW_PITCH down (<dk/ui/metrics/knob_grid.h> holds the numbers: the one source the parameter row draws with). `dk_layout_grid` and `dk_layout_grid_cell` (<dk/ui/layout/grid.h>)
   lay it out. Stateless plain C; no allocation, no static state, no macro. */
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
    dk_grid g = {cols, DK_PARAM_CELL_W, DK_PARAM_CELL_H, DK_PARAM_CELL_PITCH, DK_PARAM_ROW_PITCH};
    return g;
}

#endif
