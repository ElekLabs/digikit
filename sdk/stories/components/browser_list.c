/* Stories of the browser list component (<dk/ui/components/browser_list.h>): the stock preset browser's layout (finding 210) with neutral demo data. */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { DEMO_COUNT = 12 };

static const dk_browser_item demo[DEMO_COUNT] = {
    {"A:001", "KICK ONE", "KICK", 0, 0, 0},   {"A:002", "NO NO NO", "SNRE", 0, 0, 0},
    {"A:003", "SOFT TAP", "PERC", 0, 0, 0},   {"A:004", "DUSTY HAT", "HAT", 0, 0, 0},
    {"A:005", "LONG TAIL", "CYMB", 0, 0, 0},  {"A:006", "WOOD BLOCK", "PERC", 0, 0, 0},
    {"A:007", "DEEP SUB", "BASS", 0, 0, 0},   {"A:008", "BRIGHT STAB", "SYNT", 0, 0, 0},
    {"A:009", "WARM PAD", "PAD", 0, 0, 0},    {"A:010", "ROOM CLAP", "CLAP", 0, 0, 0},
    {"A:011", "METAL RING", "PERC", 0, 0, 0}, {"A:012", "TAPE NOISE", "FX", 0, 0, 0}};

/* the screen: the title bar over the list, the closed left panel's tab on the edge, as the stock browser composes them */
static void screen_with(const dk_canvas *c, const dk_browser_view *view,
                        const dk_browser_list_style *style)
{
    dk_sub_canvas title = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7),
                  list = dk_layout_inset(c, 2, 8, 0, 0);
    const dk_side_panel_view tab = {DK_PANEL_SIDE_LEFT, 0, 0, 0, 0, 0, 0};
    dk_browser_list_draw(&list.canvas, view, style);
    dk_title_bar_draw(&title.canvas, "LOAD PRESET > TRACK 1", 0);
    dk_side_panel_draw(c, &tab, 0);
}

static void screen(const dk_canvas *c, const dk_browser_view *view)
{
    screen_with(c, view, 0);
}

/* five items, the second in the block: one row above and three below, all whole */
static void browser_list_showcase(const dk_canvas *c)
{
    const dk_browser_view view = {demo, 5, 1, 0, 0};
    screen(c, &view);
}
/* the cursor in the middle of a long list: two rows above (the third is under the title) and four below, the last cut by the bottom edge */
static void browser_list_middle(const dk_canvas *c)
{
    const dk_browser_view view = {demo, DEMO_COUNT, 4, 0, 0};
    screen(c, &view);
}
/* the first item: nothing above the block, the block does not move */
static void browser_list_first(const dk_canvas *c)
{
    const dk_browser_view view = {demo, DEMO_COUNT, 0, 0, 0};
    screen(c, &view);
}
/* the last item: nothing below the block */
static void browser_list_last(const dk_canvas *c)
{
    const dk_browser_view view = {demo, DEMO_COUNT, DEMO_COUNT - 1, 0, 0};
    screen(c, &view);
}
/* one item: only the block, and no scroll bar */
static void browser_list_one(const dk_canvas *c)
{
    const dk_browser_view view = {demo, 1, 0, 0, 0};
    screen(c, &view);
}
/* an empty list: its text, centred */
static void browser_list_empty(const dk_canvas *c)
{
    const dk_browser_view view = {0, 0, 0, "NO PRESETS", 0};
    screen(c, &view);
}
/* long names: the large name is cut at the block's width, a compact row at the list's; an item without a left or a right text has an empty top line side */
static void browser_list_long(const dk_canvas *c)
{
    static const dk_browser_item items[] = {
        {"A:001", "A VERY LONG COMPACT NAME THAT DOES NOT FIT", "KICK", 0, 0, 0},
        {"A:002", "A VERY LONG PRESET NAME INDEED", "SNARE", 0, 0, 0},
        {0, "NO LEFT TEXT", 0, 0, 0, 0},
        {"A:004", "SHORT NAME", "HAT", 0, 0, 0}};
    const dk_browser_view view = {items, 4, 1, 0, 0};
    screen(c, &view);
}

/* digikit's choice: the name of the block scrolls when it does not fit; here after 3 seconds, so its start is cut off */
static void browser_list_scrolling(const dk_canvas *c)
{
    static const dk_browser_item items[] = {
        {"A:001", "SHORT", "KICK", 0, 0, 0},
        {"A:002", "A VERY LONG PRESET NAME INDEED", "SNRE", 0, 0, 0},
        {"A:003", "ANOTHER", "HAT", 0, 0, 0}};
    dk_browser_list_style style = dk_browser_list_style_stock();
    dk_scroll_text state = dk_scroll_text_make();
    dk_browser_view view = {items, 3, 1, 0, &state};
    dk_sub_canvas list = dk_layout_inset(c, 2, 8, 0, 0);
    style.block = dk_selection_block_style_scrolling();
    dk_scroll_text_wind(&state, 3000);
    dk_browser_list_advance(&list.canvas, &view, &state, &style);
    screen_with(c, &view, &style);
}

/* a list grouped by module (a header row over the rows of each module; the compact rows' left column and tag measured over the actions shown, not the headers) */
static const dk_browser_item grouped[] = {
    {0, "ARPEGGIATOR", 0, 0, 0, 1},
    {"FUNC+UP", "NEXT TRACK", "CLASH", 0, "OK", 0},
    {"FUNC+DN", "PREVIOUS TRACK", 0, 0, "OK", 0},
    {"FLTR", "RANDOM MANTRA", 0, 0, "STOCK", 0},
    {0, "MANTRA PLAYER", 0, 0, 0, 1},
    {"TRIG+1", "NEXT MANTRA", 0, 0, "OK", 0},
    {"TRIG+2", "PREVIOUS MANTRA", 0, 0, "OK", 0},
    {0, "A MODULE WITH A NAME THAT IS FAR TOO LONG", 0, 0, 0, 1},
    {"YES", "RECORD", 0, 0, 0, 0}};

/* the cursor on the first action under a header: the header is the row above the block (the cursor never rests on it) */
static void browser_list_grouped_top(const dk_canvas *c)
{
    const dk_browser_view view = {grouped, 9, 1, 0, 0};
    screen(c, &view);
}
/* the cursor in the middle: a header above (cut by the title bar's edge) and one below, the actions' columns line up over the rows shown only */
static void browser_list_grouped_middle(const dk_canvas *c)
{
    const dk_browser_view view = {grouped, 9, 3, 0, 0};
    screen(c, &view);
}
/* the cursor on the last action of a group: the next group's header is the row below, and a header whose name is wider than the row is cut (no rule is drawn after it) */
static void browser_list_grouped_end(const dk_canvas *c)
{
    const dk_browser_view view = {grouped, 9, 6, 0, 0};
    screen(c, &view);
}

static const dk_story browser_list_stories[] = {
    {"browser-list-grouped-top", browser_list_grouped_top, 0,
     "a list grouped by module: a header row (the module's name and a rule to the right margin) above its rows; the cursor, on the first action under a header, has the header as the row above the block",
     DK_STORY_SCREEN},
    {"browser-list-grouped-middle", browser_list_grouped_middle, 0,
     "the cursor in the middle of two modules: headers above and below the block among the compact rows; the left and tag columns are measured over the actions shown, so the headers do not widen them",
     DK_STORY_SCREEN},
    {"browser-list-grouped-end", browser_list_grouped_end, 0,
     "the cursor on the last action of a module: the next module's header is the row below, and a header name wider than the row is cut by whole characters with no rule",
     DK_STORY_SCREEN},
    {"browser-list-showcase", browser_list_showcase, 0,
     "the stock preset browser (finding 210), five items: the cursor item as the tall block, compact rows at pitch 6 above and below, the scroll bar, the title and the panel tab",
     DK_STORY_SCREEN},
    {"browser-list-middle", browser_list_middle, 0,
     "the middle of a long list: two rows above the block and four below, the second above and the fourth below cut by the box edges, as the stock cuts them",
     DK_STORY_SCREEN},
    {"browser-list-scrolling", browser_list_scrolling, 0,
     "the block's name scrolls when it does not fit (digikit's choice, the stock cuts it): shown after 3 seconds, the start cut off",
     DK_STORY_SCREEN},
    {"browser-list-first", browser_list_first, 0,
     "the first item: the block stays, the rows above are blank", DK_STORY_SCREEN},
    {"browser-list-last", browser_list_last, 0,
     "the last item: the block stays, the rows below are blank", DK_STORY_SCREEN},
    {"browser-list-one", browser_list_one, 0, "one item: only the block and no scroll bar",
     DK_STORY_SCREEN},
    {"browser-list-empty", browser_list_empty, 0, "an empty list: the text centred",
     DK_STORY_SCREEN},
    {"browser-list-long", browser_list_long, 0,
     "long names are cut by whole characters (the block's large name and the compact rows); an item with no left or right text leaves that side of the top line empty",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_browser_list(unsigned *count)
{
    *count = (unsigned)(sizeof browser_list_stories / sizeof browser_list_stories[0]);
    return browser_list_stories;
}
