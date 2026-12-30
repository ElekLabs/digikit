/* The contract story of the empty page (<dk/ui/components/empty_page.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/components/empty_page.h>
#include <dk/ui/ui.h>
#include "../stories.h"

static void empty_page_contract(const dk_canvas *c)
{
    dk_empty_page_draw(c, 0, "EMPTY", "ADD");
}

static const dk_story empty_page_contract_stories[] = {
    {"empty-page-contract", empty_page_contract, "empty_page", "words and a hint", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_empty_page_contract(unsigned *count)
{
    *count = (unsigned)(sizeof empty_page_contract_stories / sizeof empty_page_contract_stories[0]);
    return empty_page_contract_stories;
}
