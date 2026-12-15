/* Stories of the tune widget (<dk/ui/widgets/tune.h>). */
#include <dk/ui.h>
#include "../stories.h"

static void tune_zero(const dk_canvas *c)
{
    dk_tune_draw(c, dk_story_glyph("widget/tune"), 40, 18, 0);
}
static void tune_negative(const dk_canvas *c)
{
    dk_tune_draw(c, dk_story_glyph("widget/tune"), 40, 18, -56);
}
static void tune_null_glyph(const dk_canvas *c)
{
    c->frame_rect(c, 39, 17, 57, 35, 1);
    dk_tune_draw(c, 0, 40, 18, 20);
}
static void tune_limits(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/tune");
    dk_tune_draw(c, g, 20, 18, -1000);
    dk_tune_draw(c, g, 62, 18, 1000);
}
static void tune_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/tune");
    static const int eighths[] = {-192, -56, 0, 20, 192};
    for (unsigned i = 0; i < 5; i++)
        dk_tune_draw(c, g, 3 + (int)i * 19, 18, eighths[i]);
}

static const dk_story stories[] = {
    {"tune-zero", tune_zero, 0},
    {"tune-negative", tune_negative, 0},
    {"tune-null-glyph", tune_null_glyph, 0},
    {"tune-limits", tune_limits, 0},
    {"tune-contract", tune_contract, "tune"},
};

const dk_story *dk_stories_widgets_tune(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
