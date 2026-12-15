/* Stories of the level widget (<dk/ui/widgets/level.h>). */
#include <dk/ui.h>
#include "../stories.h"

static void level_min(const dk_canvas *c)
{
    dk_level_draw(c, dk_story_glyph("widget/fader"), 40, 18, 0);
}
static void level_mid(const dk_canvas *c)
{
    dk_level_draw(c, dk_story_glyph("widget/fader"), 40, 18, 64);
}
static void level_max(const dk_canvas *c)
{
    dk_level_draw(c, dk_story_glyph("widget/fader"), 40, 18, 127);
}
static void level_null_glyph(const dk_canvas *c)
{
    c->frame_rect(c, 39, 17, 57, 35, 1);
    dk_level_draw(c, 0, 40, 18, 64);
}
static void level_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/fader");
    for (unsigned i = 0; i < 4; i++)
        dk_level_draw(c, g, 3 + (int)i * 24, 18, i * 42);
}

static const dk_story stories[] = {
    {"level-min", level_min, 0},
    {"level-mid", level_mid, 0},
    {"level-max", level_max, 0},
    {"level-contract", level_contract, "level"},
    {"level-null-glyph", level_null_glyph, 0},
};

const dk_story *dk_stories_widgets_level(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
