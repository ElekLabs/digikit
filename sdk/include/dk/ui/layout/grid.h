/* <dk/ui/layout/grid.h>: a grid of equal cells as boxes, the one rule for every cell grid (the knob page, the track toggle grid). A `dk_grid` is plain data: the columns, the size of a cell
   and the pitch from one cell to the next across and down. Cell k is at column k % cols, row k / cols, and the first cell is at the top-left pixel of the box, so the box is the grid's origin:
   place it with `dk_layout_inset` or `dk_canvas_sub`. A cell that does not lie in the box is cut by it. The stock grids are values of a style header (<dk/ui/layout/knob_grid.h> for the
   knob page; <dk/ui/metrics/track_grid.h> holds the numbers of the track toggle grid). Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_GRID_H
#define DK_UI_LAYOUT_GRID_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** The shape of a grid. Plain data: copy a stock grid, change a field, pass it. */
typedef struct dk_grid {
    uint32_t cols;   /**< the cells in a row; 0 for a single row */
    int32_t cell_w;  /**< the width of a cell */
    int32_t cell_h;  /**< the height of a cell */
    int32_t pitch_x; /**< from the left edge of one cell to the next across */
    int32_t pitch_y; /**< from the top edge of one row to the next down */
} dk_grid;

/**
 * The left edge of column `col` of `grid` in the grid's box, the one rule of the column positions.
 * @param grid the shape of the grid
 * @param col the column, from 0 at the left
 * @return the left edge in pixels, held within the range a box takes
 */
static inline int32_t dk_layout_grid_x(const dk_grid *grid, uint32_t col)
{
    const int64_t limit = DK_SUB_COORD_LIMIT, px = (int64_t)col * grid->pitch_x;
    return (int32_t)(px > limit ? limit : px < -limit ? -limit : px);
}

/**
 * The box of cell `k` of `grid`, the one rule of `dk_layout_grid`.
 * @param box the box the grid starts in (at its top-left pixel)
 * @param grid the shape of the grid
 * @param k the cell, counted row by row
 * @return the cell's box, valid only while `box` lives
 */
static inline dk_sub_canvas dk_layout_grid_cell(const dk_canvas *box, const dk_grid *grid,
                                                uint32_t k)
{
    const int64_t limit = DK_SUB_COORD_LIMIT;
    /* clamp before the pitch multiply so a huge k or cols cannot overflow int32 */
    int64_t y = grid->cols ? (int64_t)(k / grid->cols) * grid->pitch_y : 0;
    y = y > limit ? limit : y < -limit ? -limit : y;
    return dk_canvas_sub(box, dk_layout_grid_x(grid, grid->cols ? k % grid->cols : k), (int32_t)y,
                         grid->cell_w, grid->cell_h);
}

/**
 * The boxes of `n` cells of `grid`, row by row. `grid->cols` = 0 lays them in one row.
 * @param box the box the grid starts in (at its top-left pixel)
 * @param grid the shape of the grid
 * @param n the number of cells; 0 writes nothing
 * @param out room for `n` boxes; cell k is `out[k]`
 */
static inline void dk_layout_grid(const dk_canvas *box, const dk_grid *grid, uint32_t n,
                                  dk_sub_canvas out[])
{
    if (!box || !grid || !out)
        return;
    for (uint32_t k = 0; k < n; k++)
        out[k] = dk_layout_grid_cell(box, grid, k);
}

#endif
