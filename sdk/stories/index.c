/* The stories of the build in one list (story.h). Add a file's list here. */
#include "stories.h"

enum { DK_STORY_MAX = 256 };

const dk_story *dk_story_list(unsigned *count)
{
    static dk_story all[DK_STORY_MAX];
    static unsigned n;
    if (!n) {
        const dk_story *(*const lists[])(unsigned *) = {
            dk_stories_text,
            dk_stories_widgets_encoder,
            dk_stories_widgets_level,
            dk_stories_widgets_tune,
            dk_stories_widgets_slot,
            dk_stories_widgets_zoom,
            dk_stories_widgets_value_glyph,
            dk_stories_widgets_choice_icon,
            dk_stories_widgets_indicator,
            dk_stories_components_title_bar,
            dk_stories_components_selection_row,
            dk_stories_components_hint_strip,
            dk_stories_components_page_dots,
            dk_stories_components_value_bar,
            dk_stories_components_scrollbar,
            dk_stories_components_param_row,
            dk_stories_layout_split,
            dk_stories_layout_inset,
            dk_stories_layout_align,
            dk_stories_layout_knob_grid,
            dk_stories_layout_list_area,
            dk_stories_layout_list_rows,
            dk_stories_layout_strips,
        };
        for (unsigned i = 0; i < sizeof lists / sizeof lists[0]; i++) {
            unsigned k;
            const dk_story *s = lists[i](&k);
            for (unsigned j = 0; j < k && n < DK_STORY_MAX; j++)
                all[n++] = s[j];
        }
    }
    *count = n;
    return all;
}

const dk_story *dk_story_contracts(unsigned *count)
{
    static dk_story contracts[DK_STORY_MAX];
    static unsigned n;
    if (!n) {
        unsigned all_count;
        const dk_story *all = dk_story_list(&all_count);
        for (unsigned i = 0; i < all_count; i++)
            if (all[i].contract)
                contracts[n++] = all[i];
    }
    *count = n;
    return contracts;
}
