/* The contract story of the track grid (<dk/ui/components/track_grid.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

static void track_grid_contract(const dk_canvas *c)
{
    static const dk_track_cell cells[16] = {
        {0, DK_TRACK_CELL_UNAVAILABLE, 0}, {0, DK_TRACK_CELL_ON, 0},  {0, DK_TRACK_CELL_OFF, 0},
        {0, DK_TRACK_CELL_ON, 0},          {0, DK_TRACK_CELL_OFF, 0}, {0, DK_TRACK_CELL_ON, 0},
        {0, DK_TRACK_CELL_ON, 0},          {0, DK_TRACK_CELL_ON, 0},  {0, DK_TRACK_CELL_ON, 0},
        {0, DK_TRACK_CELL_ON, 0},          {0, DK_TRACK_CELL_ON, 0},  {0, DK_TRACK_CELL_OFF, 0},
        {0, DK_TRACK_CELL_ON, 0},          {0, DK_TRACK_CELL_ON, 0},  {0, DK_TRACK_CELL_ON, 0},
        {0, DK_TRACK_CELL_ON, 0}};
    static const dk_track_span spans[1] = {{0, 1, "IN", 1}};
    static const dk_paging paging = {0, 2};
    dk_track_grid screen = {"TRACK GRID", "SELECT TRACKS:", cells, 16, spans, 1, &paging, 0};
    dk_track_grid_draw(c, &screen, 0);
}

static const dk_story track_grid_contract_stories[] = {
    {"track-grid-contract", track_grid_contract, "track_grid",
     "a grid of 16 cells with an unavailable one, off ones and a span label, on 2 pages",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_track_grid_contract(unsigned *count)
{
    *count = (unsigned)(sizeof track_grid_contract_stories / sizeof track_grid_contract_stories[0]);
    return track_grid_contract_stories;
}
