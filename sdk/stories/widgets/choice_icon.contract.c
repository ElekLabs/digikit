/* The contract story of the choice icon (<dk/ui/widgets/choice_icon.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* a family of options as the glyphs `ids`: the glyph of the module's set for each id */
void dk_story_choice_family(const char *const ids[DK_STORY_CHOICE_OPTIONS],
                            const dk_glyph *out[DK_STORY_CHOICE_OPTIONS])
{
    for (unsigned i = 0; i < DK_STORY_CHOICE_OPTIONS; i++)
        out[i] = dk_story_glyph(ids[i]);
}

/* the envelope family: the options of an envelope type */
static void choice_icon_contract(const dk_canvas *c)
{
    static const char *const env[DK_STORY_CHOICE_OPTIONS] = {"env/ad", "env/adsr", "env/ar",
                                                             "env/curve"};
    const dk_glyph *shapes[DK_STORY_CHOICE_OPTIONS];
    dk_sub_canvas col[DK_STORY_CHOICE_OPTIONS];
    dk_story_choice_family(env, shapes);
    dk_layout_cols(c, DK_STORY_CHOICE_OPTIONS, 0, col);
    for (unsigned k = 0; k < DK_STORY_CHOICE_OPTIONS; k++)
        dk_choice_icon_draw(&col[k].canvas, DK_PLACE_CENTER, shapes, DK_STORY_CHOICE_OPTIONS, k);
}

static const dk_story choice_icon_contract_stories[] = {
    {"choice-icon-contract", choice_icon_contract, "choice_icon",
     "the four options of an envelope parameter", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_choice_icon_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof choice_icon_contract_stories / sizeof choice_icon_contract_stories[0]);
    return choice_icon_contract_stories;
}
