/* stories.h: the story lists of the files of sdk/stories, gathered by index.c (host) and by <tier>/contracts.c (the contract stories of a section, the device viewer's). Layout: text.c, then widgets/<component>.c, components/<component>.c and layout/<component>.c, one file per public component of that tier, and the one contract story of a widget or component in widgets|components/<component>.contract.c (the only story files the device viewer compiles) (the section of the preview is derived from the place). */
#ifndef DK_STORIES_H
#define DK_STORIES_H
#include <dk/ui/ui.h>
#include "story.h"

/* A story file's list function, and the one function that joins lists into an array (gather.c). */
typedef const dk_story *(*dk_stories_list)(unsigned *count);
enum { DK_STORY_SECTION_MAX = 32 };
unsigned dk_stories_gather(const dk_stories_list *lists, unsigned count, dk_story *out,
                           unsigned max);

/* The contract stories of a section (a tier with contract files), in <tier>/contracts.c. */
const dk_story *dk_stories_components_contracts(unsigned *count);
const dk_story *dk_stories_widgets_contracts(unsigned *count);

/* Helpers of a contract story that its component's other stories use too: they live in the contract file (compiled once, the viewer has no other story file). */
enum { DK_STORY_VALUE_BARS = 4, DK_STORY_CHOICE_OPTIONS = 4 };
void dk_story_value_bars(const dk_canvas *c, const uint32_t values[DK_STORY_VALUE_BARS],
                         uint32_t max, const dk_value_bar_style *style);
void dk_story_choice_family(const char *const ids[DK_STORY_CHOICE_OPTIONS],
                            const dk_glyph *out[DK_STORY_CHOICE_OPTIONS]);

/* The waveform stories' shared box (95 x 31 centred on the page) and test audio: the overview is a burst, `loud` is full scale in every bin (waveform_fixture.c). */
enum { DK_STORY_WAVE_BINS = 512 };
dk_sub_canvas dk_story_waveform_box(const dk_canvas *c);
void dk_story_waveform_peaks(dk_sample_peak out[DK_STORY_WAVE_BINS], int loud);

const dk_story *dk_stories_text(unsigned *count);
const dk_story *dk_stories_widgets_encoder(unsigned *count);
const dk_story *dk_stories_widgets_level(unsigned *count);
const dk_story *dk_stories_widgets_tune(unsigned *count);
const dk_story *dk_stories_widgets_slot(unsigned *count);
const dk_story *dk_stories_widgets_zoom(unsigned *count);
const dk_story *dk_stories_widgets_value_glyph(unsigned *count);
const dk_story *dk_stories_widgets_choice_icon(unsigned *count);
const dk_story *dk_stories_widgets_indicator(unsigned *count);
const dk_story *dk_stories_widgets_peaks(unsigned *count);
const dk_story *dk_stories_widgets_playhead(unsigned *count);
const dk_story *dk_stories_widgets_range_markers(unsigned *count);
const dk_story *dk_stories_widgets_dotted_frame(unsigned *count);
const dk_story *dk_stories_widgets_track_cell(unsigned *count);
const dk_story *dk_stories_widgets_trig_hint(unsigned *count);
const dk_story *dk_stories_components_track_grid(unsigned *count);
const dk_story *dk_stories_layout_grid(unsigned *count);
const dk_story *dk_stories_components_title_bar(unsigned *count);
const dk_story *dk_stories_components_check_list(unsigned *count);
const dk_story *dk_stories_components_search_bar(unsigned *count);
const dk_story *dk_stories_components_scroll_text(unsigned *count);
const dk_story *dk_stories_components_column_row(unsigned *count);
const dk_story *dk_stories_components_side_panel(unsigned *count);
const dk_story *dk_stories_components_scroll_page(unsigned *count);
const dk_story *dk_stories_components_plain_list(unsigned *count);
const dk_story *dk_stories_components_browser_list(unsigned *count);
const dk_story *dk_stories_components_selection_block(unsigned *count);
const dk_story *dk_stories_components_settings_pane(unsigned *count);
const dk_story *dk_stories_components_selection_row(unsigned *count);
const dk_story *dk_stories_components_waveform(unsigned *count);
const dk_story *dk_stories_components_hint_strip(unsigned *count);
const dk_story *dk_stories_components_page_dots(unsigned *count);
const dk_story *dk_stories_components_route(unsigned *count);
const dk_story *dk_stories_components_value_bar(unsigned *count);
const dk_story *dk_stories_components_scrollbar(unsigned *count);
const dk_story *dk_stories_components_param_page(unsigned *count);
const dk_story *dk_stories_components_param_row(unsigned *count);
const dk_story *dk_stories_layout_split(unsigned *count);
const dk_story *dk_stories_layout_inset(unsigned *count);
const dk_story *dk_stories_layout_align(unsigned *count);
const dk_story *dk_stories_layout_knob_grid(unsigned *count);
const dk_story *dk_stories_layout_list_area(unsigned *count);
const dk_story *dk_stories_layout_list_rows(unsigned *count);
const dk_story *dk_stories_layout_text_fit(unsigned *count);
const dk_story *dk_stories_layout_row_columns(unsigned *count);
const dk_story *dk_stories_layout_browser_window(unsigned *count);
const dk_story *dk_stories_scenarios_demo_fx(unsigned *count);
const dk_story *dk_stories_layout_strips(unsigned *count);
const dk_story *dk_stories_scenarios_demo_machine(unsigned *count);
const dk_story *dk_stories_scenarios_menu_current(unsigned *count);
const dk_story *dk_stories_scenarios_menu_proposed(unsigned *count);
const dk_story *dk_stories_scenarios_browser(unsigned *count);
const dk_story *dk_stories_scenarios_shortcuts(unsigned *count);
const dk_story *dk_stories_scenarios_cells_peek(unsigned *count);
const dk_story *dk_stories_scenarios_cells_pages(unsigned *count);
const dk_story *dk_stories_scenarios_panel(unsigned *count);
const dk_story *dk_stories_scenarios_track_toggle(unsigned *count);
const dk_story *dk_stories_scenarios_info_page(unsigned *count);
const dk_story *dk_stories_scenarios_chooser(unsigned *count);

const dk_story *dk_stories_components_check_list_contract(unsigned *count);
const dk_story *dk_stories_components_hint_strip_contract(unsigned *count);
const dk_story *dk_stories_components_page_dots_contract(unsigned *count);
const dk_story *dk_stories_components_param_page_contract(unsigned *count);
const dk_story *dk_stories_components_route_contract(unsigned *count);
const dk_story *dk_stories_components_param_row_contract(unsigned *count);
const dk_story *dk_stories_components_scroll_text_contract(unsigned *count);
const dk_story *dk_stories_components_column_row_contract(unsigned *count);
const dk_story *dk_stories_components_scrollbar_contract(unsigned *count);
const dk_story *dk_stories_components_search_bar_contract(unsigned *count);
const dk_story *dk_stories_components_selection_row_contract(unsigned *count);
const dk_story *dk_stories_components_settings_pane_contract(unsigned *count);
const dk_story *dk_stories_components_side_panel_contract(unsigned *count);
const dk_story *dk_stories_components_browser_list_contract(unsigned *count);
const dk_story *dk_stories_components_selection_block_contract(unsigned *count);
const dk_story *dk_stories_components_title_bar_contract(unsigned *count);
const dk_story *dk_stories_components_value_bar_contract(unsigned *count);
const dk_story *dk_stories_components_waveform_contract(unsigned *count);
const dk_story *dk_stories_widgets_choice_icon_contract(unsigned *count);
const dk_story *dk_stories_widgets_encoder_contract(unsigned *count);
const dk_story *dk_stories_widgets_indicator_contract(unsigned *count);
const dk_story *dk_stories_widgets_dotted_frame_contract(unsigned *count);
const dk_story *dk_stories_widgets_track_cell_contract(unsigned *count);
const dk_story *dk_stories_widgets_trig_hint_contract(unsigned *count);
const dk_story *dk_stories_components_track_grid_contract(unsigned *count);
const dk_story *dk_stories_widgets_level_contract(unsigned *count);
const dk_story *dk_stories_widgets_peaks_contract(unsigned *count);
const dk_story *dk_stories_widgets_playhead_contract(unsigned *count);
const dk_story *dk_stories_widgets_range_markers_contract(unsigned *count);
const dk_story *dk_stories_widgets_slot_contract(unsigned *count);
const dk_story *dk_stories_widgets_tune_contract(unsigned *count);
const dk_story *dk_stories_widgets_value_glyph_contract(unsigned *count);
const dk_story *dk_stories_widgets_zoom_contract(unsigned *count);

#endif
