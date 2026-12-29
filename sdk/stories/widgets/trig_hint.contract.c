/* The contract story of the trig hint (<dk/ui/widgets/trig_hint.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

static void trig_hint_contract(const dk_canvas *c)
{
    dk_trig_hint_draw(c, 16, 0);
}

static const dk_story trig_hint_contract_stories[] = {
    {"trig-hint-contract", trig_hint_contract, "trig_hint", "the footer hint of the TRIG keys",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_widgets_trig_hint_contract(unsigned *count)
{
    *count = (unsigned)(sizeof trig_hint_contract_stories / sizeof trig_hint_contract_stories[0]);
    return trig_hint_contract_stories;
}
