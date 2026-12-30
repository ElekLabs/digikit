/* The contract stories of the components section, in one list: what the device viewer module of this section shows (tests/fixtures/modules/design-stories/components). One list function per
   `<component>.contract.c` of this folder; tools/nx/check-stories.mjs keeps this list and the viewer's sources equal to the files. */
#include "../stories.h"

const dk_story *dk_stories_components_contracts(unsigned *count)
{
    static const dk_stories_list lists[] = {
        dk_stories_components_browser_list_contract,
        dk_stories_components_check_list_contract,
        dk_stories_components_hint_strip_contract,
        dk_stories_components_page_dots_contract,
        dk_stories_components_param_page_contract,
        dk_stories_components_param_row_contract,
        dk_stories_components_route_contract,
        dk_stories_components_scroll_text_contract,
        dk_stories_components_column_row_contract,
        dk_stories_components_detail_list_contract,
        dk_stories_components_detail_row_contract,
        dk_stories_components_empty_page_contract,
        dk_stories_components_key_caps_contract,
        dk_stories_components_scrollbar_contract,
        dk_stories_components_search_bar_contract,
        dk_stories_components_selection_block_contract,
        dk_stories_components_selection_row_contract,
        dk_stories_components_settings_pane_contract,
        dk_stories_components_side_panel_contract,
        dk_stories_components_title_bar_contract,
        dk_stories_components_track_grid_contract,
        dk_stories_components_value_bar_contract,
        dk_stories_components_waveform_contract,
    };
    static dk_story contracts[DK_STORY_SECTION_MAX];
    static unsigned n;
    if (!n)
        n = dk_stories_gather(lists, sizeof lists / sizeof lists[0], contracts,
                              DK_STORY_SECTION_MAX);
    *count = n;
    return contracts;
}
