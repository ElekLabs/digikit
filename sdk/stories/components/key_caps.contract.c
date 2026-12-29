/* The contract story of the key caps (<dk/ui/components/key_caps.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/components/key_caps.h>
#include <dk/ui/ui.h>
#include "../stories.h"

/* small caps and large caps; these names are the same on each device */
static void key_caps_contract(const dk_canvas *c)
{
    const dk_key_chord small = dk_key_chord_make(DK_KEY_TRK, DK_KEY_TRIG1, 16);
    const dk_key_chord large = dk_key_chord_make(DK_KEY_FUNC, DK_KEY_YES, 1);
    dk_sub_canvas top = dk_canvas_sub(c, 0, 0, (int32_t)c->width, DK_KEY_CAPS_SMALL_H);
    dk_sub_canvas lower = dk_canvas_sub(c, 0, 20, (int32_t)c->width, DK_KEY_CAPS_LARGE_H);
    dk_key_caps_draw(&top.canvas, &small, 0, DK_KEY_CAPS_SMALL);
    dk_key_caps_draw(&lower.canvas, &large, 0, DK_KEY_CAPS_LARGE);
}

static const dk_story key_caps_contract_stories[] = {
    {"key-caps-contract", key_caps_contract, "key_caps", "a small range and large caps",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_key_caps_contract(unsigned *count)
{
    *count = (unsigned)(sizeof key_caps_contract_stories / sizeof key_caps_contract_stories[0]);
    return key_caps_contract_stories;
}
