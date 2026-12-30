/* The contract story of the page dots (<dk/ui/components/page_dots.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* three columns at the boxes of three offset places, as the first contract (boxes offset on purpose) */
static void page_dots_contract(const dk_canvas *c)
{
    dk_sub_canvas a = dk_canvas_sub(c, 29, 0, 3, 53);
    dk_sub_canvas b = dk_canvas_sub(c, 59, 0, 3, 53);
    dk_sub_canvas d = dk_canvas_sub(c, 89, 0, 3, 53);
    dk_page_dots_draw(&a.canvas, 0, 4, 0);
    dk_page_dots_draw(&b.canvas, 2, 5, 0);
    dk_page_dots_draw(&d.canvas, 9, 3, 0);
}

static const dk_story page_dots_contract_stories[] = {
    {"page-dots-contract", page_dots_contract, "page_dots",
     "three columns: first, third and none current (boxes offset on purpose)", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_page_dots_contract(unsigned *count)
{
    *count = (unsigned)(sizeof page_dots_contract_stories / sizeof page_dots_contract_stories[0]);
    return page_dots_contract_stories;
}
