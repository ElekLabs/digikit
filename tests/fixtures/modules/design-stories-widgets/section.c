/* The widgets section of the design-stories viewer: the contract stories of sdk/stories/widgets (the viewer source, ../src/design_stories.c, is the same for every section). */
#include <dk_glyphs.h>
#include "../../../../sdk/stories/stories.h"

const dk_story *dk_story_section(unsigned *count)
{
    return dk_stories_widgets_contracts(count);
}

/* The glyphs of this section's stories by id: the digikit set's glyphs, compiled into this module for the names spelled here (a module links only the glyphs its sources name, so a row per glyph the stories draw; tools/nx/check-stories.mjs fails a story glyph with no row and a row no story draws). The viewer's `dk_story_glyph` looks them up. */
const dk_story_glyph_entry *dk_story_glyph_list(unsigned *count)
{
    static const dk_story_glyph_entry table[] = {
        {"env/ad", &dk_glyph_env_ad},
        {"env/adsr", &dk_glyph_env_adsr},
        {"env/ar", &dk_glyph_env_ar},
        {"env/curve", &dk_glyph_env_curve},
        {"play/slot", &dk_glyph_play_slot},
        {"play/zoom", &dk_glyph_play_zoom},
        {"status/busy", &dk_glyph_status_busy},
        {"status/progress", &dk_glyph_status_progress},
        {"widget/fader", &dk_glyph_widget_fader},
        {"widget/knob", &dk_glyph_widget_knob},
        {"widget/knob-bipolar", &dk_glyph_widget_knob_bipolar},
        {"widget/tune", &dk_glyph_widget_tune},
    };
    *count = sizeof table / sizeof table[0];
    return table;
}
