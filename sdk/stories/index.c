/* The stories of the host runner in one list (story.h): the contract stories of each section (<tier>/contracts.c), then every other story file's list, which is added here. */
#include "stories.h"

enum { DK_STORY_MAX = 512 };

const dk_story *dk_story_list(unsigned *count)
{
    static dk_story all[DK_STORY_MAX];
    static unsigned n;
    if (!n) {
        static const dk_stories_list lists[] = {
            dk_stories_components_contracts,
            dk_stories_widgets_contracts,
            dk_stories_text,
            dk_stories_widgets_encoder,
            dk_stories_widgets_level,
            dk_stories_widgets_tune,
            dk_stories_widgets_slot,
            dk_stories_widgets_zoom,
            dk_stories_widgets_value_glyph,
            dk_stories_widgets_choice_icon,
            dk_stories_widgets_indicator,
            dk_stories_widgets_peaks,
            dk_stories_widgets_range_markers,
            dk_stories_widgets_playhead,
            dk_stories_components_title_bar,
            dk_stories_components_selection_row,
            dk_stories_components_side_panel,
            dk_stories_components_scroll_page,
            dk_stories_components_plain_list,
            dk_stories_components_waveform,
            dk_stories_widgets_dotted_frame,
            dk_stories_widgets_track_cell,
            dk_stories_widgets_trig_hint,
            dk_stories_components_browser_list,
            dk_stories_components_selection_block,
            dk_stories_components_settings_pane,
            dk_stories_components_check_list,
            dk_stories_components_search_bar,
            dk_stories_components_scroll_text,
            dk_stories_components_column_row,
            dk_stories_components_hint_strip,
            dk_stories_components_page_dots,
            dk_stories_components_route,
            dk_stories_components_value_bar,
            dk_stories_components_scrollbar,
            dk_stories_components_param_page,
            dk_stories_components_param_row,
            dk_stories_components_track_grid,
            dk_stories_layout_split,
            dk_stories_layout_inset,
            dk_stories_layout_align,
            dk_stories_layout_grid,
            dk_stories_layout_knob_grid,
            dk_stories_layout_list_area,
            dk_stories_layout_list_rows,
            dk_stories_layout_strips,
            dk_stories_layout_text_fit,
            dk_stories_layout_row_columns,
            dk_stories_layout_browser_window,
            dk_stories_scenarios_demo_machine,
            dk_stories_scenarios_demo_fx,
            dk_stories_scenarios_menu_current,
            dk_stories_scenarios_menu_proposed,
            dk_stories_scenarios_browser,
            dk_stories_scenarios_shortcuts,
            dk_stories_scenarios_cells_peek,
            dk_stories_scenarios_cells_pages,
            dk_stories_scenarios_panel,
            dk_stories_scenarios_chooser,
            dk_stories_scenarios_track_toggle,
            dk_stories_scenarios_info_page,
        };
        n = dk_stories_gather(lists, sizeof lists / sizeof lists[0], all, DK_STORY_MAX);
    }
    *count = n;
    return all;
}
