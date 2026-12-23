/* Stories of the stock knob grid (<dk/ui/layout/knob_grid.h>): the boxes `dk_layout_grid` writes over it, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* the cells of the stock knob page: six cells in two rows of three, at a pitch of 26 across and 27 down */
static void knob_grid_showcase(const dk_canvas *c)
{
    static const char *labels[6] = {"1", "2", "3", "4", "5", "6"};
    dk_sub_canvas cells[6];
    const dk_grid grid = dk_knob_grid(3);
    dk_layout_grid(c, &grid, 6, cells);
    for (unsigned k = 0; k < 6; k++)
        dk_story_outline(&cells[k], labels[k]);
}
/* one row of cells: the layout of the parameter row */
static void knob_grid_cells(const dk_canvas *c)
{
    dk_sub_canvas cells[3];
    const dk_grid grid = dk_knob_grid(0);
    dk_layout_grid(c, &grid, 3, cells);
    for (unsigned k = 0; k < 3; k++)
        dk_story_outline(&cells[k], 0);
}

static const dk_story knob_grid_stories[] = {
    {"knob-grid-showcase", knob_grid_showcase, 0,
     "six cells of the knob grid in two rows of three; cell 1 is at the top-left pixel",
     DK_STORY_PAGE},
    {"knob-grid-cells", knob_grid_cells, 0, "one row of cells, as the parameter row lays them out",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_knob_grid(unsigned *count)
{
    *count = (unsigned)(sizeof knob_grid_stories / sizeof knob_grid_stories[0]);
    return knob_grid_stories;
}
