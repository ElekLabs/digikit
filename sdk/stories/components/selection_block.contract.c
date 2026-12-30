/* The contract story of the selection block (<dk/ui/components/selection_block.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the block with a top line and a name that fits */
static void selection_block_contract(const dk_canvas *c)
{
    dk_sub_canvas box =
        dk_layout_place(c, 90, DK_BROWSER_BLOCK_H, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_selection_block_draw(&box.canvas, "A:002", "SNRE", "SOFT TAP", 0, 0);
}

static const dk_story selection_block_contract_stories[] = {
    {"selection-block-contract", selection_block_contract, "selection_block",
     "the block with bank and slot, category and a name that fits", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_selection_block_contract(unsigned *count)
{
    *count = (unsigned)(sizeof selection_block_contract_stories /
                        sizeof selection_block_contract_stories[0]);
    return selection_block_contract_stories;
}
