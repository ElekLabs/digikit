/* Stories of the track cell widget (<dk/ui/widgets/track_cell.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

/* a row of cells laid out as the stock grid lays them: 15 pixels apart, 13 x 13 each */
static void cell_row(const dk_canvas *c, const dk_track_cell *cells, unsigned n)
{
    dk_grid grid = dk_track_grid_style_stock().grid;
    dk_sub_canvas row, box[8];
    grid.cols = 0;
    row = dk_layout_place(c, (int32_t)n * grid.pitch_x - (grid.pitch_x - grid.cell_w), grid.cell_h,
                          DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_layout_grid(&row.canvas, &grid, n, box);
    for (unsigned k = 0; k < n; k++)
        dk_track_cell_draw(&box[k].canvas, &cells[k], 0);
}

/* the four states: on, off, unavailable (the MIDI connector) and empty */
static void track_cell_showcase(const dk_canvas *c)
{
    static const dk_track_cell cells[4] = {{"1", DK_TRACK_CELL_ON, 0},
                                           {"2", DK_TRACK_CELL_OFF, 0},
                                           {0, DK_TRACK_CELL_UNAVAILABLE, 0},
                                           {0, DK_TRACK_CELL_EMPTY, 0}};
    cell_row(c, cells, 4);
}
/* labels: two digits, and the letters of the routing page; a label wider than the cell is cut by it; no label shows an empty cell, lit or outlined */
static void track_cell_labels(const dk_canvas *c)
{
    static const dk_track_cell cells[6] = {
        {"16", DK_TRACK_CELL_ON, 0}, {"16", DK_TRACK_CELL_OFF, 0},    {"FX", DK_TRACK_CELL_ON, 0},
        {"L", DK_TRACK_CELL_OFF, 0}, {"LONGER", DK_TRACK_CELL_ON, 0}, {0, DK_TRACK_CELL_ON, 0}};
    cell_row(c, cells, 6);
}
/* the mark: a bar under the label of a lit and an outlined cell; an unavailable and an empty cell draw none */
static void track_cell_marked(const dk_canvas *c)
{
    static const dk_track_cell cells[6] = {
        {"1", DK_TRACK_CELL_ON, 1},        {"2", DK_TRACK_CELL_OFF, 1},
        {"16", DK_TRACK_CELL_ON, 1},       {"16", DK_TRACK_CELL_OFF, 1},
        {0, DK_TRACK_CELL_UNAVAILABLE, 1}, {0, DK_TRACK_CELL_EMPTY, 1}};
    cell_row(c, cells, 6);
}
/* a cell of another size: the box decides, and the label stays centred */
static void track_cell_sizes(const dk_canvas *c)
{
    dk_sub_canvas col[2], small, big;
    static const dk_track_cell on = {"7", DK_TRACK_CELL_ON, 0}, off = {"7", DK_TRACK_CELL_OFF, 0};
    dk_layout_cols(c, 2, 0, col);
    small = dk_layout_place(&col[0].canvas, 9, 13, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    big = dk_layout_place(&col[1].canvas, 21, 17, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_track_cell_draw(&small.canvas, &on, 0);
    dk_track_cell_draw(&big.canvas, &off, 0);
}

static const dk_story track_cell_stories[] = {
    {"track-cell-showcase", track_cell_showcase, 0,
     "the four states of a track cell: on, off, unavailable (the MIDI connector) and empty",
     DK_STORY_PAGE},
    {"track-cell-labels", track_cell_labels, 0,
     "labels: two digits, FX and L, a label wider than the cell, and no label",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"track-cell-marked", track_cell_marked, 0,
     "the mark under the label, dark on a lit cell and lit on an outlined one", DK_STORY_PAGE},
    {"track-cell-sizes", track_cell_sizes, 0,
     "a 9 x 13 cell and a 21 x 17 cell: the box sets the size; the label is centred from left to right and stays on the stock row",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_track_cell(unsigned *count)
{
    *count = (unsigned)(sizeof track_cell_stories / sizeof track_cell_stories[0]);
    return track_cell_stories;
}
