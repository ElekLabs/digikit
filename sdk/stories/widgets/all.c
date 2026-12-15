/* Stories of the widgets of <dk/ui/widgets/> drawn together. */
#include <dk/ui.h>
#include "../stories.h"

/* the widgets of <dk/ui/widgets/> side by side, as a shot page lays them out */
static void widgets_all(const dk_canvas *c)
{
    dk_tune_draw(c, dk_story_glyph("widget/tune"), 2, 0, 24);
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 29, 1, 90);
    dk_level_draw(c, dk_story_glyph("widget/fader"), 52, 1, 50);
    dk_slot_draw(c, dk_story_glyph("play/slot"), 76, 0, 12, DK_SLOT_READY);
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 30, 300);
}

static const dk_story stories[] = {
    {"widgets-all", widgets_all, 0},
};

const dk_story *dk_stories_widgets_all(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
