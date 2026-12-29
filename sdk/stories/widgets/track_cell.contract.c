/* The contract story of the track cell (<dk/ui/widgets/track_cell.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

static void track_cell_contract(const dk_canvas *c)
{
    static const dk_track_cell cells[4] = {{"1", DK_TRACK_CELL_ON, 0},
                                           {"2", DK_TRACK_CELL_OFF, 0},
                                           {0, DK_TRACK_CELL_UNAVAILABLE, 0},
                                           {0, DK_TRACK_CELL_EMPTY, 0}};
    dk_grid grid = dk_track_grid_style_stock().grid;
    dk_sub_canvas row, box[4];
    grid.cols = 0;
    row = dk_layout_place(c, 4 * grid.pitch_x - (grid.pitch_x - grid.cell_w), grid.cell_h,
                          DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_layout_grid(&row.canvas, &grid, 4, box);
    for (unsigned k = 0; k < 4; k++)
        dk_track_cell_draw(&box[k].canvas, &cells[k], 0);
}

static const dk_story track_cell_contract_stories[] = {
    {"track-cell-contract", track_cell_contract, "track_cell",
     "a cell on, off, unavailable and empty", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_track_cell_contract(unsigned *count)
{
    *count = (unsigned)(sizeof track_cell_contract_stories / sizeof track_cell_contract_stories[0]);
    return track_cell_contract_stories;
}
