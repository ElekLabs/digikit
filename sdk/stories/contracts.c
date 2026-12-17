/* The contract stories: one per public widget and component, each in its own <component>.contract.c. The only list the device viewer
   (tests/fixtures/modules/design-stories) links; index.c takes these and the other stories for the host runner. check-stories.mjs keeps this list and the viewer's sources equal to the .contract.c files. */
#include "stories.h"

enum { DK_CONTRACT_MAX = 32 };

const dk_story *dk_story_contracts(unsigned *count)
{
    static dk_story contracts[DK_CONTRACT_MAX];
    static unsigned n;
    if (!n) {
        const dk_story *(*const lists[])(unsigned *) = {
            dk_stories_components_browser_list_contract,
            dk_stories_components_check_list_contract,
            dk_stories_components_hint_strip_contract,
            dk_stories_components_page_dots_contract,
            dk_stories_components_param_page_contract,
            dk_stories_components_param_row_contract,
            dk_stories_components_route_contract,
            dk_stories_components_scroll_text_contract,
            dk_stories_components_column_row_contract,
            dk_stories_components_scrollbar_contract,
            dk_stories_components_search_bar_contract,
            dk_stories_components_selection_block_contract,
            dk_stories_components_selection_row_contract,
            dk_stories_components_settings_pane_contract,
            dk_stories_components_side_panel_contract,
            dk_stories_components_title_bar_contract,
            dk_stories_components_track_grid_contract,
            dk_stories_components_value_bar_contract,
            dk_stories_widgets_choice_icon_contract,
            dk_stories_widgets_dotted_frame_contract,
            dk_stories_widgets_encoder_contract,
            dk_stories_widgets_indicator_contract,
            dk_stories_widgets_level_contract,
            dk_stories_widgets_slot_contract,
            dk_stories_widgets_track_cell_contract,
            dk_stories_widgets_trig_hint_contract,
            dk_stories_widgets_tune_contract,
            dk_stories_widgets_value_glyph_contract,
            dk_stories_widgets_zoom_contract,
        };
        for (unsigned i = 0; i < sizeof lists / sizeof lists[0]; i++) {
            unsigned k;
            const dk_story *s = lists[i](&k);
            for (unsigned j = 0; j < k && n < DK_CONTRACT_MAX; j++)
                contracts[n++] = s[j];
        }
    }
    *count = n;
    return contracts;
}
