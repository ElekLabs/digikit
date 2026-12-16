/* <dk/ui/layout/knob_grid.h>: the stock knob page's cell grid as boxes (finding 188): cells of DK_PARAM_CELL_W x DK_PARAM_CELL_H pixels at a pitch of DK_PARAM_CELL_PITCH across and
   DK_PARAM_ROW_PITCH down (<dk/ui/metrics/knob_grid.h> holds the numbers: the one source the parameter row draws with). Cell k is at column k % cols, row k / cols. The first cell is
   at the top-left pixel of the box; a cell that does not lie in the box is cut by it. Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_KNOB_GRID_H
#define DK_UI_LAYOUT_KNOB_GRID_H
#include <stdint.h>
#include <dk/ui/metrics/knob_grid.h>
#include <dk/platform/sub_canvas.h>

/**
 * The box of cell `k` of a grid of `cols` columns (0: one row), the one rule of `dk_layout_knob_grid`.
 * @param box the box the grid starts in (at its top-left pixel)
 * @param cols the cells in a row of the grid; 0 for a single row
 * @param k the cell, counted row by row
 * @return the cell's box, borrowing `box`
 */
static inline dk_sub_canvas dk_layout_knob_cell(const dk_canvas *box, uint32_t cols, uint32_t k)
{
    const int64_t limit = DK_SUB_COORD_LIMIT;
    /* clamp before the pitch multiply so a huge k or cols cannot overflow int32 */
    int64_t x = cols ? (int64_t)(k % cols) * DK_PARAM_CELL_PITCH : (int64_t)k * DK_PARAM_CELL_PITCH;
    int64_t y = cols ? (int64_t)(k / cols) * DK_PARAM_ROW_PITCH : 0;
    x = x > limit ? limit : x;
    y = y > limit ? limit : y;
    return dk_canvas_sub(box, (int32_t)x, (int32_t)y, DK_PARAM_CELL_W, DK_PARAM_CELL_H);
}

/**
 * The boxes of `n` knob cells in a grid of `cols` columns, row by row. `cols` = 0 counts as `n` (one row). A component such as `dk_param_cell_draw` draws in a cell with
 * origin 0, 0.
 * @param box the box the grid starts in (at its top-left pixel)
 * @param cols the cells in a row of the grid; 0 for one row of `n`
 * @param n the number of cells; 0 writes nothing
 * @param out room for `n` boxes; cell k is `out[k]`
 */
static inline void dk_layout_knob_grid(const dk_canvas *box, uint32_t cols, uint32_t n,
                                       dk_sub_canvas out[])
{
    if (!box || !out)
        return;
    for (uint32_t k = 0; k < n; k++)
        out[k] = dk_layout_knob_cell(box, cols, k);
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
