/* Stories of the split layout (<dk/ui/layout/split.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* two rows one pixel apart; the lower one is cut into a fixed 20 pixel column and the rest, then three equal columns */
static void split_showcase(const dk_canvas *c)
{
    static const int32_t sizes[2] = {20, 0};
    dk_sub_canvas rows[3], sized[2], equal[3];
    dk_layout_rows(c, 3, 1, rows);
    dk_story_outline(&rows[0], "ROWS");
    dk_layout_cols_sized(&rows[1].canvas, 2, 1, sizes, sized);
    dk_story_outline(&sized[0], "FIX");
    dk_story_outline(&sized[1], "REST");
    dk_layout_cols(&rows[2].canvas, 3, 1, equal);
    for (unsigned i = 0; i < 3; i++)
        dk_story_outline(&equal[i], "EQ");
}
/* seven parts of 99 pixels: the remainder goes to the first parts, so no two differ by more than one */
static void split_remainder(const dk_canvas *c)
{
    dk_sub_canvas col[7];
    dk_layout_cols(c, 7, 0, col);
    for (unsigned i = 0; i < 7; i++)
        dk_story_outline(&col[i], 0);
}

static const dk_story split_stories[] = {
    {"split-showcase", split_showcase, 0,
     "rows and columns, equal and with a fixed size: the boxes of dk_layout_rows, cols and cols_sized",
     DK_STORY_PAGE},
    {"split-remainder", split_remainder, 0,
     "seven columns of 99 pixels: the remainder pixels go to the first parts", DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_split(unsigned *count)
{
    *count = (unsigned)(sizeof split_stories / sizeof split_stories[0]);
    return split_stories;
}
