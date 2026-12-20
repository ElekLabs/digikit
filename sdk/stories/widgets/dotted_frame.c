/* Stories of the dotted frame widget (<dk/ui/widgets/dotted_frame.h>). */
#include <string.h>
#include <dk/ui/ui.h>
#include "../stories.h"

/* the empty place of a knob cell (17 x 17) and of a track cell (13 x 13) side by side: the same dots, the corners clear */
static void dotted_frame_showcase(const dk_canvas *c)
{
    dk_sub_canvas row[2], knob, cell;
    dk_layout_cols(c, 2, 0, row);
    const dk_canvas *left = &row[0].canvas, *right = &row[1].canvas;
    knob =
        dk_layout_place(left, DK_PARAM_KNOB_W, DK_PARAM_KNOB_H, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    cell = dk_layout_place(right, DK_TRACK_GRID_CELL_W, DK_TRACK_GRID_CELL_H, DK_ALIGN_CENTER,
                           DK_ALIGN_MIDDLE);
    dk_dotted_frame_draw(&knob.canvas, 0, 0, DK_PARAM_KNOB_W, DK_PARAM_KNOB_H);
    dk_dotted_frame_draw(&cell.canvas, 0, 0, DK_TRACK_GRID_CELL_W, DK_TRACK_GRID_CELL_H);
}
/* an even width and a rectangle: the dots keep to the odd columns and rows, the far edge may stay bare; a size under 3 draws no dots on the long edges */
static void dotted_frame_sizes(const dk_canvas *c)
{
    dk_sub_canvas col[4];
    memset(
        col, 0,
        sizeof col); /* the layout writes nothing for a NULL box, which the compiler cannot rule out here */
    dk_layout_cols(c, 4, 0, col);
    dk_dotted_frame_draw(&col[0].canvas, 2, 2, 12, 12);
    dk_dotted_frame_draw(&col[1].canvas, 2, 2, 20, 8);
    dk_dotted_frame_draw(&col[2].canvas, 2, 2, 2, 20);
    dk_dotted_frame_draw(&col[3].canvas, 2, 2, 1, 1);
}

static const dk_story dotted_frame_stories[] = {
    {"dotted-frame-showcase", dotted_frame_showcase, 0,
     "the dotted outline of an empty place: a 17 x 17 knob cell and a 13 x 13 track cell",
     DK_STORY_PAGE},
    {"dotted-frame-sizes", dotted_frame_sizes, 0,
     "an even width, a wide rectangle, a width of 2 and a single pixel", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_dotted_frame(unsigned *count)
{
    *count = (unsigned)(sizeof dotted_frame_stories / sizeof dotted_frame_stories[0]);
    return dotted_frame_stories;
}
