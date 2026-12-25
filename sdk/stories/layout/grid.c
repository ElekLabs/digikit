/* Stories of the grid layout (<dk/ui/layout/grid.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* the cells of the track toggle grid: 16 cells of 13 x 13 in two rows of eight, at a pitch of 15 across and 16 down */
static void grid_showcase(const dk_canvas *c)
{
    const dk_grid grid = dk_track_grid_style_stock().grid;
    dk_sub_canvas cells[16];
    dk_layout_grid(c, &grid, 16, cells);
    for (unsigned k = 0; k < 16; k++)
        dk_story_outline(&cells[k], 0);
}
/* no columns: one row of cells, as far as the box goes; the last is cut */
static void grid_row(const dk_canvas *c)
{
    const dk_grid grid = {0, 13, 13, 15, 16};
    dk_sub_canvas cells[8];
    dk_layout_grid(c, &grid, 8, cells);
    for (unsigned k = 0; k < 8; k++)
        dk_story_outline(&cells[k], 0);
}
/* a pitch smaller than the cell: the cells overlap */
static void grid_overlap(const dk_canvas *c)
{
    const dk_grid grid = {4, 20, 20, 15, 12};
    dk_sub_canvas cells[8];
    dk_layout_grid(c, &grid, 8, cells);
    for (unsigned k = 0; k < 8; k++)
        dk_story_outline(&cells[k], 0);
}

static const dk_story grid_stories[] = {
    {"grid-showcase", grid_showcase, 0,
     "sixteen 13 x 13 cells in two rows of eight at a pitch of 15 across and 16 down; cell 1 is at the top-left pixel",
     DK_STORY_SCREEN},
    {"grid-row", grid_row, 0, "0 columns: all cells in one row, cut at the edge of the box",
     DK_STORY_PAGE},
    {"grid-overlap", grid_overlap, 0, "a pitch smaller than the cells: the outlines overlap",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_grid(unsigned *count)
{
    *count = (unsigned)(sizeof grid_stories / sizeof grid_stories[0]);
    return grid_stories;
}
