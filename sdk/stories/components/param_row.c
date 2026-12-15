/* Stories of the param row component (<dk/ui/components/param_row.h>). */
#include <dk/ui.h>
#include "../stories.h"

/* the row of cells centred in the screen: the box of `n` cells at the knob grid's pitch */
static dk_sub_canvas row_box(const dk_canvas *c, int32_t n)
{
    return dk_layout_place(c, n * DK_PARAM_CELL_PITCH - (DK_PARAM_CELL_PITCH - DK_PARAM_CELL_W), DK_PARAM_CELL_H,
                           DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
}

/* three cells: a knob, a bipolar knob and a fader whose value text replaces its label while it is selected */
static void param_row_showcase(const dk_canvas *c)
{
    const dk_param_cell cells[3] = {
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
    };
    dk_sub_canvas row = row_box(c, 3);
    dk_param_row_draw(&row.canvas, cells, 3, dk_story_glyph("widget/knob"), 0);
}
/* a cell without its own glyph draws the default knob at its value */
static void param_row_no_glyph(const dk_canvas *c)
{
    const dk_param_cell cells[2] = {
        {.label = "DRIVE", .value = 32, .max = 127},
        {.label = "TUNE", .value = 0, .min = -10, .max = 10, .selected = 1, .value_text = "0"},
    };
    dk_sub_canvas row = row_box(c, 2);
    dk_param_row_draw(&row.canvas, cells, 2, dk_story_glyph("widget/knob"), 0);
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
    dk_sub_canvas row = row_box(c, 2);
    dk_param_row_draw(&row.canvas, cells, 2, 0, 0);
}
/* the minimum and the maximum of the range, and a value past both ends */
static void param_row_limits(const dk_canvas *c)
{
    const dk_param_cell cells[3] = {
        {.label = "MIN", .glyph = dk_story_glyph("widget/knob"), .value = 0, .max = 127},
        {.label = "MAX", .glyph = dk_story_glyph("widget/knob"), .value = 127, .max = 127},
        {.label = "ABOVE", .glyph = dk_story_glyph("widget/knob"), .value = 500, .max = 127},
    };
    dk_sub_canvas row = row_box(c, 3);
    dk_param_row_draw(&row.canvas, cells, 3, 0, 0);
}
/* a grid of two rows of three cells in the boxes of the knob grid, drawn cell by cell */
static void param_row_grid(const dk_canvas *c)
{
    const dk_param_cell cell = {.label = "KNOB", .glyph = dk_story_glyph("widget/knob"), .value = 80, .max = 127};
    dk_sub_canvas cells[6];
    dk_layout_knob_grid(c, 3, 6, cells);
    for (unsigned k = 0; k < 6; k++)
        dk_param_cell_draw(&cells[k].canvas, &cell, 0, 0);
}
/* four cells from the box's left edge, the first cut by the screen's left edge (the box is offset on purpose): knob, bipolar knob, selected fader, switch */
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
    dk_sub_canvas row = dk_canvas_sub(c, -1, 6, 4 * DK_PARAM_CELL_PITCH, DK_PARAM_CELL_H);
    dk_param_row_draw(&row.canvas, cells, 4, dk_story_glyph("widget/knob"), 0);
}

static const dk_story param_row_stories[] = {
    {"param-row-showcase", param_row_showcase, 0, "three cells centred in the screen: knob, bipolar knob, and a selected fader showing its value"},
    {"param-row-no-glyph", param_row_no_glyph, 0, "a cell without its own glyph draws the default knob at its value"},
    {"param-row-wide-text", param_row_wide_text, 0, "a label and a value text wider than the cell are cut to the characters that fit"},
    {"param-row-limits", param_row_limits, 0, "the minimum and maximum of the range, and a value past the maximum"},
    {"param-row-grid", param_row_grid, 0, "cells in the boxes of the knob grid: two rows of three"},
    {"param-row-contract", param_row_contract, "param_row", "four cells, the first cut by the screen's left edge (box offset on purpose)"},
};

const dk_story *dk_stories_components_param_row(unsigned *count)
{
    *count = (unsigned)(sizeof param_row_stories / sizeof param_row_stories[0]);
    return param_row_stories;
}
