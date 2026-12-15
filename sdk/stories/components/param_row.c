/* Stories of the param row component (<dk/ui/components/param_row.h>). */
#include <dk/ui.h>
#include "../stories.h"

/* the parameter row: four cells (knob, bipolar knob, fader, switch), the third selected so its value text replaces the label */
static void param_row_contract(const dk_canvas *c)
{
    const dk_param_cell cells[4] = {
        {.label = "CUTOFF", .glyph = dk_story_glyph("widget/knob"), .value = 40, .max = 127},
        {.label = "PAN",
         .glyph = dk_story_glyph("widget/knob-bipolar"),
         .value = -20,
         .min = -64,
         .max = 63},
        {.label = "LEVEL",
         .value_text = "-6.0DB",
         .glyph = dk_story_glyph("widget/fader"),
         .value = 100,
         .max = 127,
         .selected = 1},
        {.label = "MODE", .glyph = dk_story_glyph("widget/switch"), .value = 1, .max = 1},
    };
    dk_param_row_draw(c, -1, 6, cells, 4, dk_story_glyph("widget/knob"));
}
/* a cell without its own glyph draws the default knob at its value */
static void param_row_no_glyph(const dk_canvas *c)
{
    const dk_param_cell cells[2] = {
        {.label = "DRIVE", .value = 32, .max = 127},
        {.label = "TUNE", .value = 0, .min = -10, .max = 10, .selected = 1, .value_text = "0"},
    };
    dk_param_row_draw(c, 24, 6, cells, 2, dk_story_glyph("widget/knob"));
}
/* a label and a value text wider than the cell are cut to the characters that fit */
static void param_row_wide_text(const dk_canvas *c)
{
    const dk_param_cell cells[2] = {
        {.label = "A VERY LONG LABEL",
         .glyph = dk_story_glyph("widget/knob"),
         .value = 64,
         .max = 127},
        {.label = "SHORT",
         .value_text = "123456789012345",
         .glyph = dk_story_glyph("widget/knob"),
         .value = 64,
         .max = 127,
         .selected = 1},
    };
    dk_param_row_draw(c, 24, 6, cells, 2, 0);
}
/* the minimum and the maximum of the range, and a value past both ends */
static void param_row_limits(const dk_canvas *c)
{
    const dk_param_cell cells[4] = {
        {.label = "MIN", .glyph = dk_story_glyph("widget/knob"), .value = 0, .max = 127},
        {.label = "MAX", .glyph = dk_story_glyph("widget/knob"), .value = 127, .max = 127},
        {.label = "BELOW", .glyph = dk_story_glyph("widget/knob"), .value = -50, .max = 127},
        {.label = "ABOVE", .glyph = dk_story_glyph("widget/knob"), .value = 500, .max = 127},
    };
    dk_param_row_draw(c, -1, 6, cells, 4, 0);
}

static const dk_story stories[] = {
    {"param-row-contract", param_row_contract, "param_row"},
    {"param-row-no-glyph", param_row_no_glyph, 0},
    {"param-row-wide-text", param_row_wide_text, 0},
    {"param-row-limits", param_row_limits, 0},
};

const dk_story *dk_stories_components_param_row(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
