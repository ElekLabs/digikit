/* manager_screen: see manager_screen.h. */
#include "manager_screen.h"

#include <dk/ui/ui.h>

#define CELLS (DK_TRACK_GRID_COLS * DK_TRACK_GRID_ROWS)

void manager_screen_draw(const dk_canvas *canvas, const manager_screen *screen)
{
    const uint32_t count = screen->count;
    dk_track_cell cells[CELLS];
    for (uint32_t t = 0; t < CELLS; t++) {
        cells[t].label = 0; /* the grid numbers the cell */
        cells[t].state = t >= count            ? DK_TRACK_CELL_EMPTY
                         : t == screen->cursor ? DK_TRACK_CELL_ON
                                               : DK_TRACK_CELL_OFF;
        cells[t].mark = (screen->named >> t) & 1u;
    }
    const dk_track_grid grid = {"TRACK MANAGER", screen->line, cells, CELLS, 0, 0, 0, count};
    dk_track_grid_draw(canvas, &grid, 0);
}
