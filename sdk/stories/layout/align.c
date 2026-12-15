/* Stories of the align layout (<dk/ui/layout/align.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* a small box at each of the nine places of a box, one per ninth of the screen */
static void align_showcase(const dk_canvas *c)
{
    static const dk_place places[9] = {DK_PLACE_TOP_LEFT,    DK_PLACE_TOP,    DK_PLACE_TOP_RIGHT,
                                       DK_PLACE_LEFT,        DK_PLACE_CENTER, DK_PLACE_RIGHT,
                                       DK_PLACE_BOTTOM_LEFT, DK_PLACE_BOTTOM, DK_PLACE_BOTTOM_RIGHT};
    static const char *labels[9] = {"TL", "T", "TR", "L", "C", "R", "BL", "B", "BR"};
    dk_sub_canvas row[3], cell[3];
    dk_layout_rows(c, 3, 0, row);
    for (unsigned r = 0; r < 3; r++) {
        dk_layout_cols(&row[r].canvas, 3, 0, cell);
        for (unsigned k = 0; k < 3; k++) {
            const unsigned at = r * 3 + k;
            dk_sub_canvas child = dk_layout_place_at(&cell[k].canvas, DK_PARAM_KNOB_W, DK_PARAM_KNOB_H, places[at]);
            dk_story_outline(&child, labels[at]);
        }
    }
}
/* a child larger than its box hangs out on both sides and is cut by the box */
static void align_oversized(const dk_canvas *c)
{
    dk_sub_canvas box = dk_layout_place(c, 40, 30, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_sub_canvas big = dk_layout_place(&box.canvas, 60, 40, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_story_outline(&box, "BOX");
    dk_story_outline(&big, "BIG");
}

static const dk_story align_stories[] = {
    {"align-showcase", align_showcase, 0, "a child of 13x9 at each of the nine places of a box: corners, edges and the centre", DK_STORY_PAGE},
    {"align-oversized", align_oversized, 0, "a child larger than its box hangs out on both sides and is cut by the box", DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_align(unsigned *count)
{
    *count = (unsigned)(sizeof align_stories / sizeof align_stories[0]);
    return align_stories;
}
