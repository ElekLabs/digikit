/* Stories of the list rows layout (<dk/ui/layout/list_rows.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* the rows of a list at the two stock pitches: the settings list (13, the default) and the compact popup list (8) */
static void list_rows_showcase(const dk_canvas *c)
{
    static const int32_t pitch[2] = {DK_LIST_SETTINGS_PITCH, DK_LIST_COMPACT_PITCH};
    dk_sub_canvas col[2], row[8];
    dk_layout_cols(c, 2, 1, col);
    for (unsigned k = 0; k < 2; k++) {
        uint32_t visible = dk_layout_list_visible(&col[k].canvas, pitch[k]);
        dk_layout_list_rows(&col[k].canvas, pitch[k], visible, row);
        for (uint32_t i = 0; i < visible; i++)
            dk_story_outline(&row[i], 0);
    }
}

static const dk_story list_rows_stories[] = {
    {"list-rows-showcase", list_rows_showcase, 0,
     "the rows of a list at the two stock pitches: the settings list 13 and the compact popup list 8",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_list_rows(unsigned *count)
{
    *count = (unsigned)(sizeof list_rows_stories / sizeof list_rows_stories[0]);
    return list_rows_stories;
}
