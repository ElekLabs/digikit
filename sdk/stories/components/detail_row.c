/* Stories of the detail row component (<dk/ui/components/detail_row.h>). */
#include <dk/ui/components/detail_row.h>
#include <dk/ui/ui.h>
#include "../stories.h"

static void detail_row_with(const dk_canvas *c, const dk_detail_row *row, const char *name)
{
    dk_sub_canvas box =
        dk_canvas_sub(c, DK_DETAIL_BLOCK_X, 0, (int32_t)c->width - 2 * DK_DETAIL_BLOCK_X,
                      row->state ? DK_DETAIL_BLOCK_STATE_H : DK_DETAIL_BLOCK_H);
    dk_detail_row_draw(&box.canvas, row, name, 0);
}
/* corner texts, the signal square and a state line, with rounded corners */
static void detail_row_showcase(const dk_canvas *c)
{
    const dk_detail_row row = {
        .left = "CC 74", .right = "CHAN 1", .state = "THIS PROJECT", .signal = 1};
    detail_row_with(c, &row, "CUTOFF");
}
/* keys in place of the left text */
static void detail_row_keys(const dk_canvas *c)
{
    const dk_detail_row row = {.keys = {DK_KEY_FUNC, DK_KEY_UP, 1}};
    detail_row_with(c, &row, "NEXT TRACK");
}

static const dk_story detail_row_stories[] = {
    {"detail-row-showcase", detail_row_showcase, 0,
     "the opened row: corner texts, the signal square and a state line", DK_STORY_PAGE},
    {"detail-row-keys", detail_row_keys, 0, "the opened row with key caps at the top left",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_detail_row(unsigned *count)
{
    *count = (unsigned)(sizeof detail_row_stories / sizeof detail_row_stories[0]);
    return detail_row_stories;
}
