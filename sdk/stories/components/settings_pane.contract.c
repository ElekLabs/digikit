/* The contract story of the settings pane (<dk/ui/components/settings_pane.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the pane in a box 10 rows down and 4 columns in (the box offset on purpose) */
static void settings_pane_contract(const dk_canvas *c)
{
    dk_sub_canvas pane = dk_canvas_sub(c, 4, 10, DK_SETTINGS_PANE_W, (int32_t)c->height - 10);
    dk_settings_pane_draw(&pane.canvas, "DIGIKIT", 0);
}

static const dk_story settings_pane_contract_stories[] = {
    {"settings-pane-contract", settings_pane_contract, "settings_pane",
     "the pane in a box offset by 4 columns and 10 rows (boxes offset on purpose)", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_settings_pane_contract(unsigned *count)
{
    *count = (unsigned)(sizeof settings_pane_contract_stories /
                        sizeof settings_pane_contract_stories[0]);
    return settings_pane_contract_stories;
}
