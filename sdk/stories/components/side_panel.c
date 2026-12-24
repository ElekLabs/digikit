/* Stories of the side panel component (<dk/ui/components/side_panel.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { PANEL_LIST_ROWS = 8 };

/* the list under a panel (as many rows as the page holds): compact rows from column 2 (the stock list beside a left panel), the covered part of it hidden by the panel */
static void panel_list_under(const dk_canvas *c)
{
    static const char *names[PANEL_LIST_ROWS] = {
        "KICK DRY LONG TAIL", "KICK WET LONG TAIL", "SNARE DRY LONG TAIL", "SNARE WET LONG TAIL",
        "HAT DRY LONG TAIL",  "HAT WET LONG TAIL",  "CLAP DRY LONG TAIL",  "RIDE DRY LONG TAIL"};
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    dk_sub_canvas list = dk_layout_inset(c, DK_PANEL_MAIN_X_WITH_LEFT, 0, 0, 0),
                  row[PANEL_LIST_ROWS];
    uint32_t shown = dk_layout_list_visible(&list.canvas, compact.pitch);
    if (shown > PANEL_LIST_ROWS)
        shown = PANEL_LIST_ROWS;
    dk_layout_list_rows(&list.canvas, compact.pitch, shown, row);
    for (unsigned i = 0; i < shown; i++)
        dk_selection_row_draw(&row[i].canvas, 0, names[i], i == 2, &compact);
}

/* the DIGIKIT menu's left panel open over a list: the list is covered, not shifted; FILTER is the highlighted row */
static void side_panel_showcase(const dk_canvas *c)
{
    static const char *const items[] = {"VIEW", "SEL BANK", "SORT", "FILTER", "SEARCH"};
    const dk_side_panel_view view = {DK_PANEL_SIDE_LEFT, 1, items, 5, 0, 0, 3};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}
/* a closed left panel: its edge tab on column 0 */
static void side_panel_closed_left(const dk_canvas *c)
{
    const dk_side_panel_view view = {DK_PANEL_SIDE_LEFT, 0, 0, 0, 0, 0, 0};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}
/* a closed right panel: the mirror tab on column 127 */
static void side_panel_closed_right(const dk_canvas *c)
{
    const dk_side_panel_view view = {DK_PANEL_SIDE_RIGHT, 0, 0, 0, 0, 0, 0};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}
/* the right panel, 61 columns wide */
static void side_panel_right(const dk_canvas *c)
{
    static const char *const items[] = {"PREVIEW", "INFO", "DELETE"};
    const dk_side_panel_view view = {DK_PANEL_SIDE_RIGHT, 1, items, 3, 0, 0, 0};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}
/* an item too long for the panel is cut to the room of the stock (the row less 2 columns) */
static void side_panel_long(const dk_canvas *c)
{
    static const char *const items[] = {"A LONG ITEM THAT DOES NOT FIT", "SHORT"};
    const dk_side_panel_view view = {DK_PANEL_SIDE_LEFT, 1, items, 2, 0, 0, 0};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}
/* an open panel with no items: the cleared block, the separator and the tab */
static void side_panel_empty(const dk_canvas *c)
{
    const dk_side_panel_view view = {DK_PANEL_SIDE_LEFT, 1, 0, 0, 0, 0, 0};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}
/* more items than rows: the scroll bar shows and the rows are narrower; the list is scrolled to the second page */
static void side_panel_scrolled(const dk_canvas *c)
{
    static const char *const items[] = {"ONE",   "TWO",   "THREE", "FOUR", "FIVE",   "SIX",
                                        "SEVEN", "EIGHT", "NINE",  "TEN",  "ELEVEN", "TWELVE"};
    const dk_side_panel_view view = {DK_PANEL_SIDE_LEFT, 1, items, 12, 0, 3, 5};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}
/* a panel of check rows: FILTER's choices, one of them checked and the highlighted row checked too */
static void side_panel_checks(const dk_canvas *c)
{
    static const char *const items[] = {"ALL", "MACHINE", "EFFECT", "TOOL"};
    static const uint8_t checked[] = {0, 1, 0, 1};
    const dk_side_panel_view view = {DK_PANEL_SIDE_LEFT, 1, items, 4, checked, 0, 1};
    panel_list_under(c);
    dk_side_panel_draw(c, &view, 0);
}

static const dk_story side_panel_stories[] = {
    {"side-panel-showcase", side_panel_showcase, 0,
     "a left panel open over a list (covering it, not shifting it): VIEW, SEL BANK, SORT, FILTER, SEARCH; FILTER highlighted (finding 207 section 1)",
     DK_STORY_SCREEN},
    {"side-panel-closed-left", side_panel_closed_left, 0,
     "a closed left panel: the edge tab with its 2 x 5 notch, 3 pixel base and 1 pixel apex",
     DK_STORY_SCREEN},
    {"side-panel-closed-right", side_panel_closed_right, 0,
     "a closed right panel: the mirrored tab on column 127", DK_STORY_SCREEN},
    {"side-panel-right", side_panel_right, 0, "the right panel, 61 columns, over the list",
     DK_STORY_SCREEN},
    {"side-panel-long", side_panel_long, 0,
     "an item too long for the panel is cut to the room of the stock row",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"side-panel-empty", side_panel_empty, 0,
     "an open panel with no items: the cleared block, the separator and the tab", DK_STORY_SCREEN},
    {"side-panel-scrolled", side_panel_scrolled, 0,
     "twelve items in eight rows: the scroll bar shows, the first visible item is the fourth",
     DK_STORY_SCREEN},
    {"side-panel-checks", side_panel_checks, 0,
     "a panel of check rows: the second and fourth are checked, the second is highlighted",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_side_panel(unsigned *count)
{
    *count = (unsigned)(sizeof side_panel_stories / sizeof side_panel_stories[0]);
    return side_panel_stories;
}
