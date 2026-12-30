/**
 * @file dk/ui/layout/grid.h
 * The grid functions divide a box into cells of the same size, in rows and columns.
 *
 * Use them for a screen with a grid of items, such as knobs or tracks. Set the columns, the cell size and the pitch in a `dk_grid`, then get the box of each cell. The first cell is at the top left pixel of the box. The box cuts a cell that does not fit.
 */
#ifndef DK_UI_LAYOUT_GRID_H
#define DK_UI_LAYOUT_GRID_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** The shape of a grid. */
typedef struct dk_grid {
    uint32_t cols;   /**< the number of cells in a row; 0 for one row */
    int32_t cell_w;  /**< the width of a cell */
    int32_t cell_h;  /**< the height of a cell */
    int32_t pitch_x; /**< the columns from the left edge of one cell to the next */
    int32_t pitch_y; /**< the rows from the top edge of one row of cells to the next */
} dk_grid;

/**
 * Returns the left edge of column `col`, from the left of the grid.
 * @param grid the grid; not NULL
 * @param col the column, from 0
 * @return the left edge in pixels; a very large value is held in the range of a box
 */
static inline int32_t dk_layout_grid_x(const dk_grid *grid, uint32_t col)
{
    const int64_t limit = DK_SUB_COORD_LIMIT, px = (int64_t)col * grid->pitch_x;
    return (int32_t)(px > limit ? limit : px < -limit ? -limit : px);
}

/**
 * Returns the box of cell `k`, counted row by row.
 * @param box the box where the grid starts
 * @param grid the grid; not NULL
 * @param k the cell, from 0
 * @return the box; it is valid only while `box` is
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
 * Writes the boxes of `n` cells, row by row.
 * @param box the box where the grid starts; NULL writes nothing
 * @param grid the grid; NULL writes nothing
 * @param n the number of cells; 0 writes nothing
 * @param out room for `n` boxes; cell k is `out[k]`; NULL writes nothing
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
