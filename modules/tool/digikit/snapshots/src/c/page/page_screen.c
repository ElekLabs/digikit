/* page_screen: see page_screen.h. */
#include "page_screen.h"

#define SNAPSHOT_CELLS 16

/* The panel that RIGHT opens. */
static void menu_draw(const dk_canvas *c, const page_screen *screen)
{
    const dk_side_panel_view panel = {.side = DK_PANEL_SIDE_RIGHT,
                                      .open = 1,
                                      .items = screen->rows,
                                      .count = screen->row_count,
                                      .selected = screen->row};
    dk_side_panel_draw(c, &panel, 0);
}

void page_screen_draw(const dk_canvas *c, const page_screen *screen)
{
    char numbers[SNAPSHOT_CELLS][4];
    dk_track_cell cells[SNAPSHOT_CELLS];
    for (uint32_t k = 0; k < SNAPSHOT_CELLS; k++) {
        cells[k].label = k + 1 == screen->a   ? "A"
                         : k + 1 == screen->b ? "B"
                                              : dk_track_cell_number(k, numbers[k]);
        cells[k].mark = 0;
        cells[k].state = k + 1 == screen->on         ? DK_TRACK_CELL_ON
                         : (screen->saved >> k) & 1u ? DK_TRACK_CELL_OFF
                                                     : DK_TRACK_CELL_EMPTY;
    }
    const dk_track_grid grid = {"SNAPSHOTS", screen->line, cells, SNAPSHOT_CELLS, 0, 0, 0, 0};
    dk_track_grid_draw(c, &grid, 0);
    for (uint32_t k = 0; k < SNAPSHOT_CELLS; k++) {
        const int32_t x = DK_TRACK_GRID_X + (int32_t)(k % 8) * DK_TRACK_GRID_PITCH_X;
        const int32_t y = DK_TRACK_GRID_Y + (int32_t)(k / 8) * DK_TRACK_GRID_PITCH_Y;
        /* the number also in an empty place: the grid draws no label there */
        if (cells[k].state == DK_TRACK_CELL_EMPTY)
            c->text(c, x + (DK_TRACK_GRID_CELL_W - c->text_width(c, cells[k].label)) / 2,
                    y + DK_TRACK_CELL_TEXT_Y, cells[k].label);
        if (k + 1 == screen->cursor)
            c->frame_rect(c, x - 2, y - 2, x + DK_TRACK_GRID_CELL_W + 1,
                          y + DK_TRACK_GRID_CELL_H + 1, 1);
    }
    if (screen->menu)
        menu_draw(c, screen);
}
