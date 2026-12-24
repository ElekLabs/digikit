/* manager_screen: see manager_screen.h. */
#include "manager_screen.h"

#include <dk/ui/ui.h>

#include "track_text.h"

#define CELLS (DK_TRACK_GRID_COLS * DK_TRACK_GRID_ROWS)

void manager_screen_draw(const dk_canvas *canvas, const manager_screen *screen)
{
    const uint32_t count = screen->names->count;
    dk_track_cell cells[CELLS];
    char line[TRACK_TEXT_LINE_MAX];
    for (uint32_t t = 0; t < CELLS; t++) {
        cells[t].label = 0; /* the grid numbers the cell */
        cells[t].state = t >= count            ? DK_TRACK_CELL_EMPTY
                         : t == screen->cursor ? DK_TRACK_CELL_ON
                                               : DK_TRACK_CELL_OFF;
        cells[t].mark = track_names_name_of(screen->names, t)[0] != 0;
    }
    track_text_line(line, screen->cursor, track_names_name_of(screen->names, screen->cursor));
    const dk_track_grid grid = {"TRACK MANAGER", line, cells, CELLS, 0, 0, 0, count};
    dk_track_grid_draw(canvas, &grid, 0);
}
