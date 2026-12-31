/* page_screen: see page_screen.h. */
#include "page_screen.h"

void page_screen_draw(const dk_canvas *c, const snapshot_page *page)
{
    char numbers[SNAPSHOTS][4], line[SNAPSHOT_LINE_BYTES];
    dk_track_cell cells[SNAPSHOTS];
    for (uint32_t k = 0; k < SNAPSHOTS; k++) {
        cells[k].label = dk_track_cell_number(k, numbers[k]);
        cells[k].mark = 0;
        cells[k].state = k + 1 == page->on         ? DK_TRACK_CELL_ON
                         : (page->saved >> k) & 1u ? DK_TRACK_CELL_OFF
                                                   : DK_TRACK_CELL_EMPTY;
    }
    snapshot_page_line(page, line);
    const dk_track_grid grid = {"SNAPSHOTS", line, cells, SNAPSHOTS, 0, 0, 0, 0};
    dk_track_grid_draw(c, &grid, 0);
    for (uint32_t k = 0; k < SNAPSHOTS; k++) {
        const int32_t x = DK_TRACK_GRID_X + (int32_t)(k % 8) * DK_TRACK_GRID_PITCH_X;
        const int32_t y = DK_TRACK_GRID_Y + (int32_t)(k / 8) * DK_TRACK_GRID_PITCH_Y;
        /* the number also in an empty place: the grid draws no label there */
        if (cells[k].state == DK_TRACK_CELL_EMPTY)
            c->text(c, x + (DK_TRACK_GRID_CELL_W - c->text_width(c, cells[k].label)) / 2,
                    y + DK_TRACK_CELL_TEXT_Y, cells[k].label);
        if (k + 1 == page->cursor)
            c->frame_rect(c, x - 2, y - 2, x + DK_TRACK_GRID_CELL_W + 1,
                          y + DK_TRACK_GRID_CELL_H + 1, 1);
    }
}
