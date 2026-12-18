/* The contract story of the column row (<dk/ui/components/column_row.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* an unselected and a selected row with a flex name and a fixed tag, the selected name wider than its room */
static void column_row_contract(const dk_canvas *c)
{
    static const char *const tags[] = {"SYN", "FX", "TOOL", "LFO"};
    static const char *const names[2] = {"REVERB", "THE LONG WAVETABLE SYNTH MACHINE"};
    const dk_column_spec spec[2] = {{DK_COLUMN_FLEX, 0, 6},
                                    {DK_COLUMN_FIXED, dk_layout_widest_text(c, tags, 4), 0}};
    for (int i = 0; i < 2; i++) {
        const dk_column_cell cell[2] = {{names[i], DK_ALIGN_LEFT}, {tags[i], DK_ALIGN_RIGHT}};
        const dk_column_row_view view = {0, 2, spec, cell};
        dk_sub_canvas row =
            dk_canvas_sub(c, 0, i * DK_LIST_COMPACT_PITCH, DK_PANEL_RIGHT_W, DK_LIST_COMPACT_BAR_H);
        dk_scroll_text s;
        dk_scroll_text_reset(&s);
        dk_column_row_draw(&row.canvas, &view, &s, i, 0);
    }
}

static const dk_story column_row_contract_stories[] = {
    {"column-row-contract", column_row_contract, "column_row",
     "an unselected row with a tag and a selected row with a name wider than its room",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_column_row_contract(unsigned *count)
{
    *count = (unsigned)(sizeof column_row_contract_stories / sizeof column_row_contract_stories[0]);
    return column_row_contract_stories;
}
