/* Stories of the selection row component (<dk/ui/components/selection_row.h>). */
#include <dk/ui.h>
#include <dk/ui/components/selection_row.h>
#include "../stories.h"

static void selection_row_plain(const dk_canvas *c)
{
    dk_selection_row_draw(c, 0, 0, 10, 99, "KICK", 0);
    dk_selection_row_draw(c, 0, 0, 21, 99, "SNARE", 1);
}
static void selection_row_icon(const dk_canvas *c)
{
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 10, 99, "SETTINGS", 0);
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 21, 99, "TRACKS", 1);
}
static void selection_row_long(const dk_canvas *c)
{
    dk_selection_row_draw(c, 0, 0, 10, 99, "A NAME THAT DOES NOT FIT THE ROW AT ALL", 1);
}
static void selection_row_contract(const dk_canvas *c)
{
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 0, 99, "ONE", 0);
    dk_selection_row_draw(c, dk_story_glyph("nav/enter"), 0, 11, 99, "TWO", 1);
    dk_selection_row_draw(c, 0, 0, 22, 99, "THREE", 0);
    dk_selection_row_draw(c, 0, 0, 33, 99, "", 1);
}
/* a row without an icon draws its text only (a canvas without `glyph` is a copy, which a canvas must not be: tests/page/components.c holds that case) */
static void selection_row_no_glyph(const dk_canvas *c)
{
    dk_selection_row_draw(c, 0, 0, 10, 99, "NO GLYPH CALL", 1);
}

static const dk_story stories[] = {
    {"selection-row-plain", selection_row_plain, 0},
    {"selection-row-icon", selection_row_icon, 0},
    {"selection-row-long", selection_row_long, 0},
    {"selection-row-no-glyph", selection_row_no_glyph, 0},
    {"selection-row-contract", selection_row_contract, "selection_row"},
};

const dk_story *dk_stories_components_selection_row(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
