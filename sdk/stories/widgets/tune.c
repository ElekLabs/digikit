/* Stories of the tune widget (<dk/ui/widgets/tune.h>). */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* values past +/-24 semitones clamp to the end frames */
static void tune_limits(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/tune");
    dk_sub_canvas col[2];
    dk_layout_cols(c, 2, 0, col);
    dk_tune_draw(&col[0].canvas, DK_PLACE_CENTER, g, -1000);
    dk_tune_draw(&col[1].canvas, DK_PLACE_CENTER, g, 1000);
}
/* a NULL glyph draws nothing: the box is only marked */
static void tune_null_glyph(const dk_canvas *c)
{
    dk_sub_canvas box = dk_layout_place(c, 19, 19, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_story_outline(&box, 0);
    dk_tune_draw(&box.canvas, DK_PLACE_CENTER, 0, 20);
}
static const dk_story tune_stories[] = {
    {"tune-limits", tune_limits, 0, "values past +/-24 semitones clamp to the end frames",
     DK_STORY_PAGE},
    {"tune-null-glyph", tune_null_glyph, 0, "a NULL glyph draws nothing: only the box is marked",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_tune(unsigned *count)
{
    *count = (unsigned)(sizeof tune_stories / sizeof tune_stories[0]);
    return tune_stories;
}
