/* The contract story of the text page (<dk/ui/components/scroll_page.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* a page of five lines from its first row, no scroll bar (the lines fit) */
static void scroll_page_contract(const dk_canvas *c)
{
    dk_scroll_page_draw(c, "SAMPLE 2\nKICK808\nSTEREO 48000 HZ\nLENGTH 1.2s\nSTATE READY\n", 0);
}

static const dk_story scroll_page_contract_stories[] = {
    {"scroll-page-contract", scroll_page_contract, "scroll_page",
     "five short lines of an INFO page from the first row, as compact rows with no scroll bar",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_scroll_page_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof scroll_page_contract_stories / sizeof scroll_page_contract_stories[0]);
    return scroll_page_contract_stories;
}
