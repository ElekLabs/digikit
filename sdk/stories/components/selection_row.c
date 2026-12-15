/* Stories of the selection row component (<dk/ui/components/selection_row.h>). */
#include <dk/ui.h>
#include "../stories.h"

enum { ROWS = 4 };

/* a list: rows with an icon, one of them selected, in the rows the list layout cuts */
static void selection_row_showcase(const dk_canvas *c)
{
    static const char *names[ROWS] = {"SETTINGS", "TRACKS", "SAMPLES", "ABOUT"};
    dk_sub_canvas row[ROWS];
    dk_layout_list_rows(c, dk_selection_row_style_stock().pitch, ROWS, row);
    for (unsigned i = 0; i < ROWS; i++)
        dk_selection_row_draw(&row[i].canvas, dk_story_glyph("nav/enter"), names[i], i == 1, 0);
}
/* rows without an icon: the text starts further left */
static void selection_row_plain(const dk_canvas *c)
{
    dk_sub_canvas row[2];
    dk_layout_list_rows(c, dk_selection_row_style_stock().pitch, 2, row);
    dk_selection_row_draw(&row[0].canvas, 0, "KICK", 0, 0);
    dk_selection_row_draw(&row[1].canvas, 0, "SNARE", 1, 0);
}
/* a text too long for the row runs to the box's edge and is cut there */
static void selection_row_long(const dk_canvas *c)
{
    dk_sub_canvas row[1];
    dk_layout_list_rows(c, dk_selection_row_style_stock().pitch, 1, row);
    dk_selection_row_draw(&row[0].canvas, 0, "A NAME THAT DOES NOT FIT THE ROW AT ALL", 1, 0);
}
/* a row with no text, selected: the bar only */
static void selection_row_empty(const dk_canvas *c)
{
    dk_sub_canvas row[1];
    dk_layout_list_rows(c, dk_selection_row_style_stock().pitch, 1, row);
    dk_selection_row_draw(&row[0].canvas, 0, "", 1, 0);
}
/* the stock compact popup list: pitch 8, a plain 7 row bar, the text at the bar's left (finding 203 section 3) */
static void selection_row_stock_compact(const dk_canvas *c)
{
    static const char *names[3] = {"ONE", "TWO", "THREE"};
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    dk_sub_canvas row[3];
    dk_layout_list_rows(c, compact.pitch, 3, row);
    for (unsigned i = 0; i < 3; i++)
        dk_selection_row_draw(&row[i].canvas, 0, names[i], i == 1, &compact);
}
/* the default, the stock settings list: pitch 13, an 11 row bar of 82 columns with rounded corners, the label at the bar's left and the value column (finding 203 section 4) */
static void selection_row_values(const dk_canvas *c)
{
    static const char *labels[3] = {"VOLUME", "TEMPO", "SWING"};
    static const char *values[3] = {"100", "120", "ON"};
    const dk_selection_row_style settings = dk_selection_row_style_stock();
    dk_sub_canvas bar = dk_layout_place(c, DK_LIST_SETTINGS_BAR_W, (int32_t)c->height, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_sub_canvas row[3];
    dk_layout_list_rows(&bar.canvas, settings.pitch, 3, row);
    for (unsigned i = 0; i < 3; i++)
        dk_selection_row_draw_value(&row[i].canvas, 0, labels[i], values[i], i == 1, &settings);
}
/* four rows, the icon rows first and the selected ones second and fourth */
static void selection_row_contract(const dk_canvas *c)
{
    dk_sub_canvas row[ROWS];
    dk_layout_list_rows(c, dk_selection_row_style_stock().pitch, ROWS, row);
    dk_selection_row_draw(&row[0].canvas, dk_story_glyph("nav/enter"), "ONE", 0, 0);
    dk_selection_row_draw(&row[1].canvas, dk_story_glyph("nav/enter"), "TWO", 1, 0);
    dk_selection_row_draw(&row[2].canvas, 0, "THREE", 0, 0);
    dk_selection_row_draw(&row[3].canvas, 0, "", 1, 0);
}

static const dk_story selection_row_stories[] = {
    {"selection-row-showcase", selection_row_showcase, 0, "a list of rows with an icon in the rows of the list layout; the second is selected"},
    {"selection-row-plain", selection_row_plain, 0, "rows without an icon: the text starts further left"},
    {"selection-row-long", selection_row_long, 0, "a text too long for the row is cut at the box's edge"},
    {"selection-row-empty", selection_row_empty, 0, "a selected row with no text: the bar only"},
    {"selection-row-stock-compact", selection_row_stock_compact, 0, "the stock compact popup list: pitch 8, a plain 7 row bar (finding 203 section 3)"},
    {"selection-row-values", selection_row_values, 0, "the default, the stock settings list: rounded 11 row bar of 82 columns, label at the left, value column (finding 203 section 4)"},
    {"selection-row-contract", selection_row_contract, "selection_row", "four rows: with and without an icon, selected and not"},
};

const dk_story *dk_stories_components_selection_row(unsigned *count)
{
    *count = (unsigned)(sizeof selection_row_stories / sizeof selection_row_stories[0]);
    return selection_row_stories;
}
