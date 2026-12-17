/* The components section of the design-stories viewer: the contract stories of sdk/stories/components (the viewer source, ../src/design_stories.c, is the same for every section). */
#include <dk_glyphs.h>
#include "../../../../sdk/stories/stories.h"

const dk_story *dk_story_section(unsigned *count)
{
    return dk_stories_components_contracts(count);
}

/* The glyphs of this section's stories by id: the digikit set's glyphs, compiled into this module for the names spelled here (a module links only the glyphs its sources name, so a row per glyph the stories draw; tools/nx/check-stories.mjs fails a story glyph with no row and a row no story draws). The viewer's `dk_story_glyph` looks them up. */
const dk_story_glyph_entry *dk_story_glyph_list(unsigned *count)
{
    static const dk_story_glyph_entry table[] = {
        {"nav/enter", &dk_glyph_nav_enter},
        {"widget/fader", &dk_glyph_widget_fader},
        {"widget/knob", &dk_glyph_widget_knob},
        {"widget/knob-bipolar", &dk_glyph_widget_knob_bipolar},
        {"widget/switch", &dk_glyph_widget_switch},
    };
    *count = sizeof table / sizeof table[0];
    return table;
}
