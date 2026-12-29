/* The contract stories of the widgets section, in one list: what the device viewer module of this section shows (tests/fixtures/modules/design-stories/widgets). One list function per
   `<component>.contract.c` of this folder; tools/nx/check-stories.mjs keeps this list and the viewer's sources equal to the files. */
#include "../stories.h"

const dk_story *dk_stories_widgets_contracts(unsigned *count)
{
    static const dk_stories_list lists[] = {
        dk_stories_widgets_choice_icon_contract, dk_stories_widgets_dotted_frame_contract,
        dk_stories_widgets_encoder_contract,     dk_stories_widgets_indicator_contract,
        dk_stories_widgets_level_contract,       dk_stories_widgets_peaks_contract,
        dk_stories_widgets_playhead_contract,    dk_stories_widgets_range_markers_contract,
        dk_stories_widgets_slot_contract,        dk_stories_widgets_track_cell_contract,
        dk_stories_widgets_trig_hint_contract,   dk_stories_widgets_tune_contract,
        dk_stories_widgets_value_glyph_contract, dk_stories_widgets_zoom_contract,
    };
    static dk_story contracts[DK_STORY_SECTION_MAX];
    static unsigned n;
    if (!n)
        n = dk_stories_gather(lists, sizeof lists / sizeof lists[0], contracts,
                              DK_STORY_SECTION_MAX);
    *count = n;
    return contracts;
}
