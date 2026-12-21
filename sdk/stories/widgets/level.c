/* Stories of the level widget (<dk/ui/widgets/level.h>). */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* the fader at four values of its range, centred in four equal boxes */
static void level_showcase(const dk_canvas *c)
{
    static const uint32_t values[4] = {0, 42, 84, 127};
    dk_sub_canvas col[4];
    dk_layout_cols(c, 4, 0, col);
    for (unsigned i = 0; i < 4; i++)
        dk_level_draw(&col[i].canvas, DK_PLACE_CENTER, dk_story_glyph("widget/fader"), values[i]);
}
/* a NULL glyph draws nothing: the box is only marked */
static void level_null_glyph(const dk_canvas *c)
{
    dk_sub_canvas box = dk_layout_place(c, 19, 19, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_story_outline(&box, 0);
    dk_level_draw(&box.canvas, DK_PLACE_CENTER, 0, 64);
}

/* a value above 127 clamps to the last frame: 127, 128 and the largest value */
static void level_clamp(const dk_canvas *c)
{
    static const uint32_t values[3] = {127, 128, 0xffffffffu};
    dk_sub_canvas col[3];
    dk_layout_cols(c, 3, 0, col);
    for (unsigned i = 0; i < 3; i++)
        dk_level_draw(&col[i].canvas, DK_PLACE_CENTER, dk_story_glyph("widget/fader"), values[i]);
}

static const dk_story level_stories[] = {
    {"level-showcase", level_showcase, 0, "the fader at four values of its range 0..127",
     DK_STORY_PAGE},
    {"level-null-glyph", level_null_glyph, 0, "a NULL glyph draws nothing: only the box is marked",
     DK_STORY_PAGE},
    {"level-clamp", level_clamp, 0, "values above 127 clamp to the last frame, the same as 127",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_level(unsigned *count)
{
    *count = (unsigned)(sizeof level_stories / sizeof level_stories[0]);
    return level_stories;
}
