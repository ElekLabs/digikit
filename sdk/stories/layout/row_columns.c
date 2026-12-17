/* Stories of the row columns (<dk/ui/layout/row_columns.h>): the boxes of a row's columns, drawn under their outlines. */
#include "../outline.h"
#include "../stories.h"

/* the same three columns (fixed, flex, fixed) in rows of three widths: the flex box takes the rest, and only it shrinks */
static void row_columns_showcase(const dk_canvas *c)
{
    static const int32_t room[3] = {96, 80, 60};
    static const char *const names[3] = {"A", "B", "C"};
    const dk_column_spec spec[3] = {
        {DK_COLUMN_FIXED, 20, 4}, {DK_COLUMN_FLEX, 0, 4}, {DK_COLUMN_FIXED, 20, 0}};
    dk_sub_canvas rows[3];
    dk_layout_rows(c, 3, 2, rows);
    for (unsigned i = 0; i < 3; i++) {
        dk_sub_canvas row =
            dk_layout_inset(&rows[i].canvas, 0, 0, (int32_t)rows[i].canvas.width - room[i], 0);
        dk_sub_canvas col[3];
        dk_layout_row_columns(&row.canvas, 3, spec, col);
        for (unsigned k = 0; k < 3; k++)
            dk_story_outline(&col[k], names[k]);
    }
}

static const dk_story row_columns_stories[] = {
    {"row-columns-showcase", row_columns_showcase, 0,
     "fixed, flex and fixed columns in rows of 96, 80 and 60 pixels: the flex column takes the rest and the fixed ones keep their width",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_row_columns(unsigned *count)
{
    *count = (unsigned)(sizeof row_columns_stories / sizeof row_columns_stories[0]);
    return row_columns_stories;
}
