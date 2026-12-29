/* The contract story of the detail row (<dk/ui/components/detail_row.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/components/detail_row.h>
#include <dk/ui/ui.h>
#include "../stories.h"

static void detail_row_contract(const dk_canvas *c)
{
    const dk_detail_row row = {
        .keys = {DK_KEY_FUNC, DK_KEY_UP, 1}, .right = "CHAN 1", .state = "CHANGED"};
    dk_sub_canvas box =
        dk_canvas_sub(c, DK_DETAIL_BLOCK_X, 0, (int32_t)c->width - 2 * DK_DETAIL_BLOCK_X,
                      DK_DETAIL_BLOCK_STATE_H);
    dk_detail_row_draw(&box.canvas, &row, "NEXT TRACK", 0);
}

static const dk_story detail_row_contract_stories[] = {
    {"detail-row-contract", detail_row_contract, "detail_row",
     "keys, a corner text, the name and a state line", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_detail_row_contract(unsigned *count)
{
    *count = (unsigned)(sizeof detail_row_contract_stories / sizeof detail_row_contract_stories[0]);
    return detail_row_contract_stories;
}
