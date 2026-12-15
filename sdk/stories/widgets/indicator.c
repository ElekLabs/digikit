/* Stories of the indicator widget (<dk/ui/widgets/indicator.h>). */
#include <dk/ui.h>
#include "../stories.h"

/* the status glyphs in three rows: the busy spinner at four steps, the progress at four values, and the states glyphs (load, health, LED) */
static void indicator_showcase(const dk_canvas *c)
{
    dk_sub_canvas row[3], col[4], state[7];
    dk_layout_rows(c, 3, 0, row);
    dk_layout_cols(&row[0].canvas, 4, 0, col);
    for (unsigned k = 0; k < 4; k++)
        dk_indicator_draw(&col[k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/busy"), k * 2, 7);
    dk_layout_cols(&row[1].canvas, 4, 0, col);
    for (unsigned k = 0; k < 4; k++)
        dk_indicator_draw(&col[k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/progress"), k * 4, 12);
    dk_layout_cols(&row[2].canvas, 7, 0, state);
    for (unsigned k = 0; k < 2; k++)
        dk_indicator_draw(&state[k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/load"), k, 0);
    for (unsigned k = 0; k < 3; k++)
        dk_indicator_draw(&state[2 + k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/health"), k, 0);
    for (unsigned k = 0; k < 2; k++)
        dk_indicator_draw(&state[5 + k].canvas, DK_PLACE_CENTER, dk_story_glyph("widget/led"), k, 0);
}
/* a progress past its maximum and a state past the last clamp to the last frame */
static void indicator_clamp(const dk_canvas *c)
{
    dk_sub_canvas col[2];
    dk_layout_cols(c, 2, 0, col);
    dk_indicator_draw(&col[0].canvas, DK_PLACE_CENTER, dk_story_glyph("status/progress"), 99, 12);
    dk_indicator_draw(&col[1].canvas, DK_PLACE_CENTER, dk_story_glyph("status/health"), 99, 0);
}
/* the spinner over a full turn and the progress over its range */
static void indicator_contract(const dk_canvas *c)
{
    dk_sub_canvas row[2], col[8];
    dk_layout_rows(c, 2, 0, row);
    dk_layout_cols(&row[0].canvas, 8, 0, col);
    for (unsigned k = 0; k < 8; k++)
        dk_indicator_draw(&col[k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/busy"), k, 7);
    dk_layout_cols(&row[1].canvas, 8, 0, col);
    for (unsigned k = 0; k < 8; k++)
        dk_indicator_draw(&col[k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/progress"), k * 12 / 7, 12);
}

static const dk_story indicator_stories[] = {
    {"indicator-showcase", indicator_showcase, 0,
     "status glyphs: the busy spinner and the progress at four values, then load, health and LED states"},
    {"indicator-clamp", indicator_clamp, 0, "a value past the maximum, and a state past the last, show the last frame"},
    {"indicator-contract", indicator_contract, "indicator", "the spinner over a full turn and the progress over its range"},
};

const dk_story *dk_stories_widgets_indicator(unsigned *count)
{
    *count = (unsigned)(sizeof indicator_stories / sizeof indicator_stories[0]);
    return indicator_stories;
}
