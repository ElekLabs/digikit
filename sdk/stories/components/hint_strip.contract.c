/* The contract story of the hint strip (<dk/ui/components/hint_strip.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

static void hint_strip_contract(const dk_canvas *c)
{
    dk_sub_canvas hint;
    dk_layout_strips(c, 0, 0, &hint);
    dk_hint_strip_draw(&hint.canvas, "PLAY: AUDITION  NO: BACK", 0);
}

static const dk_story hint_strip_contract_stories[] = {
    {"hint-strip-contract", hint_strip_contract, "hint_strip", "a hint line of two keys",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_hint_strip_contract(unsigned *count)
{
    *count = (unsigned)(sizeof hint_strip_contract_stories / sizeof hint_strip_contract_stories[0]);
    return hint_strip_contract_stories;
}
