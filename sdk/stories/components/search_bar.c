/* Stories of the search bar component (<dk/ui/components/search_bar.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { BAR_LIST_ROWS = 8 };

/* a full list the bar covers the last row of */
static void bar_list_under(const dk_canvas *c)
{
    static const char *names[BAR_LIST_ROWS] = {"KICK 01", "KICK 02", "SNARE 01", "SNARE 02",
                                               "HAT 01",  "HAT 02",  "CLAP 01",  "RIDE 01"};
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    dk_sub_canvas row[BAR_LIST_ROWS];
    uint32_t shown = dk_layout_list_visible(c, compact.pitch);
    if (shown > BAR_LIST_ROWS)
        shown = BAR_LIST_ROWS;
    dk_layout_list_rows(c, compact.pitch, shown, row);
    for (unsigned i = 0; i < shown; i++)
        dk_selection_row_draw(&row[i].canvas, 0, names[i], i == 1, &compact);
}
/* the bar's box: the bottom of the list box */
static dk_sub_canvas bar_box(const dk_canvas *c)
{
    return dk_layout_place(c, (int32_t)c->width, DK_SEARCH_BAR_H, DK_ALIGN_LEFT, DK_ALIGN_BOTTOM);
}

/* a list with the stock search bar over its last row (finding 207 section 3) */
static void search_bar_showcase(const dk_canvas *c)
{
    dk_sub_canvas bar = bar_box(c);
    bar_list_under(c);
    dk_search_bar_draw(&bar.canvas, "KICK", 0);
}
/* digikit's filter bar, the same bar with `FILTER: <value>` (the stock has none) */
static void search_bar_filter(const dk_canvas *c)
{
    const dk_search_bar_style filter = dk_search_bar_style_filter();
    dk_sub_canvas bar = bar_box(c);
    bar_list_under(c);
    dk_search_bar_draw(&bar.canvas, "TYPE: MACHINE", &filter);
}
/* a search text of more than 12 characters is cut at 12 (`%.12s`) */
static void search_bar_long(const dk_canvas *c)
{
    dk_sub_canvas bar = bar_box(c);
    bar_list_under(c);
    dk_search_bar_draw(&bar.canvas, "ABCDEFGHIJKLMNOPQRST", 0);
}
/* an empty search: the quotes only */
static void search_bar_empty(const dk_canvas *c)
{
    dk_sub_canvas bar = bar_box(c);
    bar_list_under(c);
    dk_search_bar_draw(&bar.canvas, "", 0);
}

static const dk_story search_bar_stories[] = {
    {"search-bar-showcase", search_bar_showcase, 0,
     "the stock search bar over the last row of a list: the rule on its second row, SEARCH at the left, FN+NO: CLEAR at the right (finding 207 section 3)",
     DK_STORY_SCREEN},
    {"search-bar-filter", search_bar_filter, 0,
     "digikit's filter bar: FILTER and the value, no hint (the stock has no filter indicator)",
     DK_STORY_SCREEN},
    {"search-bar-long", search_bar_long, 0, "a search text of more than 12 characters is cut at 12",
     DK_STORY_SCREEN},
    {"search-bar-empty", search_bar_empty, 0, "an empty search: the quotes only", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_search_bar(unsigned *count)
{
    *count = (unsigned)(sizeof search_bar_stories / sizeof search_bar_stories[0]);
    return search_bar_stories;
}
