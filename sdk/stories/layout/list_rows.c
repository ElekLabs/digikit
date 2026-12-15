/* Stories of the list rows layout (<dk/ui/layout/list_rows.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* the rows of a list at the three pitches: digikit's own (11), the stock compact popup list (8) and the stock settings list (13) */
static void list_rows_showcase(const dk_canvas *c)
{
    static const int32_t pitch[3] = {DK_SELECTION_ROW_HEIGHT, DK_LIST_COMPACT_PITCH, DK_LIST_SETTINGS_PITCH};
    dk_sub_canvas col[3], row[6];
    dk_layout_cols(c, 3, 1, col);
    for (unsigned k = 0; k < 3; k++) {
        uint32_t visible = dk_layout_list_visible(&col[k].canvas, pitch[k]);
        dk_layout_list_rows(&col[k].canvas, pitch[k], visible, row);
        for (uint32_t i = 0; i < visible; i++)
            dk_story_outline(&row[i], 0);
    }
}

static const dk_story list_rows_stories[] = {
    {"list-rows-showcase", list_rows_showcase, 0, "the rows of a list at three pitches: digikit's own 11, the stock compact 8 and the stock settings 13"},
};

const dk_story *dk_stories_layout_list_rows(unsigned *count)
{
    *count = (unsigned)(sizeof list_rows_stories / sizeof list_rows_stories[0]);
    return list_rows_stories;
}
