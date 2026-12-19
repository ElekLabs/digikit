/* The contract story of the title bar (<dk/ui/components/title_bar.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* two bars, one at the top and one 20 rows down (boxes offset on purpose) */
static void title_bar_contract(const dk_canvas *c)
{
    dk_sub_canvas top = dk_canvas_sub(c, 0, 0, (int32_t)c->width, 8);
    dk_sub_canvas lower = dk_canvas_sub(c, 0, 20, (int32_t)c->width, 8);
    dk_title_bar_draw(&top.canvas, "PRESET MANAGER", 0);
    dk_title_bar_draw(&lower.canvas, "SHORT", 0);
}

static const dk_story title_bar_contract_stories[] = {
    {"title-bar-contract", title_bar_contract, "title_bar",
     "two bars, the second 20 rows down (boxes offset on purpose)", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_title_bar_contract(unsigned *count)
{
    *count = (unsigned)(sizeof title_bar_contract_stories / sizeof title_bar_contract_stories[0]);
    return title_bar_contract_stories;
}
