/* Stories of the check list component (<dk/ui/components/check_list.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { CHECK_ROWS = 4 };

/* the stock compact style (the default): checked and unchecked rows, one selected; the unchecked keep the indent */
static void check_list_showcase(const dk_canvas *c)
{
    static const char *names[CHECK_ROWS] = {"ALL", "KICK", "SNARE", "HAT"};
    static const int checked[CHECK_ROWS] = {0, 1, 0, 1};
    dk_sub_canvas row[CHECK_ROWS];
    dk_layout_list_rows(c, DK_LIST_COMPACT_PITCH, CHECK_ROWS, row);
    for (unsigned i = 0; i < CHECK_ROWS; i++)
        dk_check_list_draw(&row[i].canvas, checked[i], names[i], i == 2, 0);
}
/* digikit's choice, not the stock list: a check list in the stock settings bar (82 columns, rounded), through the layout */
static void check_list_settings(const dk_canvas *c)
{
    static const char *names[CHECK_ROWS] = {"MACHINE", "EFFECT", "TOOL", "SERVICE"};
    static const int checked[CHECK_ROWS] = {1, 0, 1, 0};
    const dk_selection_row_style settings = dk_selection_row_style_stock();
    const dk_check_list_style check = dk_check_list_style_of(&settings);
    dk_sub_canvas bar = dk_layout_place(c, DK_LIST_SETTINGS_BAR_W, (int32_t)c->height,
                                        DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_sub_canvas row[CHECK_ROWS];
    dk_layout_list_rows(&bar.canvas, settings.pitch, CHECK_ROWS, row);
    for (unsigned i = 0; i < CHECK_ROWS; i++)
        dk_check_list_draw(&row[i].canvas, checked[i], names[i], i == 1, &check);
}
/* every row checked, the first selected: a dark mark on the lit bar */
static void check_list_all(const dk_canvas *c)
{
    static const char *names[3] = {"ONE", "TWO", "THREE"};
    dk_sub_canvas row[3];
    dk_layout_list_rows(c, DK_LIST_COMPACT_PITCH, 3, row);
    for (unsigned i = 0; i < 3; i++)
        dk_check_list_draw(&row[i].canvas, 1, names[i], i == 0, 0);
}
/* no row checked: only the indent */
static void check_list_none(const dk_canvas *c)
{
    static const char *names[3] = {"ONE", "TWO", "THREE"};
    dk_sub_canvas row[3];
    dk_layout_list_rows(c, DK_LIST_COMPACT_PITCH, 3, row);
    for (unsigned i = 0; i < 3; i++)
        dk_check_list_draw(&row[i].canvas, 0, names[i], i == 1, 0);
}
/* a text too long for the row is cut at the box's edge, after the mark */
static void check_list_long(const dk_canvas *c)
{
    dk_sub_canvas row[1];
    dk_layout_list_rows(c, DK_LIST_COMPACT_PITCH, 1, row);
    dk_check_list_draw(&row[0].canvas, 1, "A NAME THAT DOES NOT FIT THE ROW AT ALL", 0, 0);
}

static const dk_story check_list_stories[] = {
    {"check-list-showcase", check_list_showcase, 0,
     "the stock compact check list (the default): checked rows draw the mark, unchecked ones keep its indent",
     DK_STORY_PAGE},
    {"check-list-settings", check_list_settings, 0,
     "digikit's choice, not the stock list: the check list in the settings bar style (82 columns, rounded), the second row selected (finding 207 section 2)",
     DK_STORY_PAGE},
    {"check-list-all", check_list_all, 0,
     "every row checked, the first selected: a dark mark on the lit bar", DK_STORY_PAGE},
    {"check-list-none", check_list_none, 0, "no row checked: the indent only", DK_STORY_PAGE},
    {"check-list-long", check_list_long, 0, "a text too long for the row is cut at the box's edge",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
};

const dk_story *dk_stories_components_check_list(unsigned *count)
{
    *count = (unsigned)(sizeof check_list_stories / sizeof check_list_stories[0]);
    return check_list_stories;
}
