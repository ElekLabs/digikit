/* Stories of the browser list component (<dk/ui/components/browser_list.h>): the stock preset browser's layout (finding 210) with neutral demo data. */
#include <dk/ui/ui.h>
#include "../stories.h"
#include "focus_internal.h"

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
    dk_browser_view view = dk_browser_view_make(demo, 5);
    view.cursor = 1;
    screen(c, &view);
}
/* the cursor in the middle of a long list: two rows above (the third is under the title) and four below, the last cut by the bottom edge */
static void browser_list_middle(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(demo, DEMO_COUNT);
    view.cursor = 4;
    screen(c, &view);
}
/* the first item: nothing above the block, the block does not move */
static void browser_list_first(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(demo, DEMO_COUNT);
    screen(c, &view);
}
/* the last item: nothing below the block */
static void browser_list_last(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(demo, DEMO_COUNT);
    view.cursor = DEMO_COUNT - 1;
    screen(c, &view);
}
/* one item: only the block, and no scroll bar */
static void browser_list_one(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(demo, 1);
    screen(c, &view);
}
/* an empty list: its text, centred */
static void browser_list_empty(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(0, 0);
    view.empty = "NO PRESETS";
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
    dk_browser_view view = dk_browser_view_make(items, 4);
    view.cursor = 1;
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
    dk_browser_view view = dk_browser_view_make(items, 3);
    view.cursor = 1;
    view.scroll = &state;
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
    dk_browser_view view = dk_browser_view_make(grouped, 9);
    view.cursor = 1;
    screen(c, &view);
}
/* the cursor in the middle: a header above (cut by the title bar's edge) and one below, the actions' columns line up over the rows shown only */
static void browser_list_grouped_middle(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(grouped, 9);
    view.cursor = 3;
    screen(c, &view);
}
/* the cursor on the last action of a group: the next group's header is the row below, and a header whose name is wider than the row is cut (no rule is drawn after it) */
static void browser_list_grouped_end(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(grouped, 9);
    view.cursor = 6;
    screen(c, &view);
}

/* a list of a thousand rows that the module builds one at a time (the view's row function): the draw asks for the rows it shows and no others, and one buffer serves each row, as the text only has to
   live until the next call */
static void thousand_row(void *arg, uint32_t index, dk_browser_item *out)
{
    static char name[16], bank[8];
    uint32_t n = index + 1, k = 0, d = 100;
    (void)arg;
    name[k++] = 'R';
    name[k++] = 'O';
    name[k++] = 'W';
    name[k++] = ' ';
    while (d > 1 && n < d)
        d /= 10;
    for (; d; d /= 10)
        name[k++] = (char)('0' + (n / d) % 10);
    name[k] = 0;
    bank[0] = 'A';
    bank[1] = ':';
    bank[2] = (char)('0' + (index / 10) % 10);
    bank[3] = (char)('0' + index % 10);
    bank[4] = 0;
    *out = dk_browser_item_make(bank, name, "KICK", 0, 0);
}

/* the rows are built by the module's function, not given as an array: the picture is a list like the others, with the cursor in the middle of a thousand rows */
static void browser_list_row_function(const dk_canvas *c)
{
    dk_browser_view view = dk_browser_view_make(0, 1000);
    view.item = thousand_row;
    view.cursor = 500;
    screen(c, &view);
}

/* the list of a focus (dk_focus_add_list): the keys go through dk_focus_route, the cursor is the focus's and the draw reads it. On the host the state sits in a bigger block than the device's, as the Rust
   state is larger on a 64-bit host (runtime/core/focus/tests/c/focus.c). `presses` DOWN presses, with FUNC held for the first when `func` */
static void focus_list_frame(const dk_canvas *c, uint32_t presses, uint32_t func)
{
    static union {
        dk_focus focus;
        uint8_t block[1024];
    } slot;
    dk_focus *focus = &slot.focus;
    dk_browser_view rows = dk_browser_view_make(grouped, 9);
    dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_sub_canvas list = dk_layout_inset(c, 2, 8, 0, 0),
                  title = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7);
    dk_input_event down = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_DOWN, .flags = DK_INPUT_FLAG_DOWN};
    dk_route out;
    dk_component id;
    dk_focus_init_sized(focus, 0, sizeof slot);
    id = dk_focus_add_list(focus);
    /* the first frame tells the focus how many rows the box holds: the page of the FUNC move below */
    dk_focus_list_draw(&list.canvas, focus, id, &rows, 0);
    for (uint32_t i = 0; i < presses; i++) {
        down.flags = DK_INPUT_FLAG_DOWN | (i == 0 && func ? DK_INPUT_FLAG_FUNC : 0);
        dk_focus_route(focus, &down, &sources, &out);
    }
    dk_focus_list_draw(&list.canvas, focus, id, &rows, 0);
    dk_title_bar_draw(&title.canvas, "LOAD PRESET > TRACK 1", 0);
}

/* the cursor starts on a header: the focus settles it on the first action and the draw shows that row in the block, with no event */
static void browser_list_focus_start(const dk_canvas *c)
{
    focus_list_frame(c, 0, 0);
}
/* one DOWN: the next action */
static void browser_list_focus_down(const dk_canvas *c)
{
    focus_list_frame(c, 1, 0);
}
/* three DOWN: the second header is passed over, the cursor lands on the first action of the next module */
static void browser_list_focus_over_header(const dk_canvas *c)
{
    focus_list_frame(c, 3, 0);
}
/* FUNC and DOWN: a page, the rows the draw reported (the box's own count, not a guess) */
static void browser_list_focus_page(const dk_canvas *c)
{
    focus_list_frame(c, 1, 1);
}

/* The plain list of a focus (`dk_focus_list_draw_plain`), the look of the stock sample browser (finding 234): a folder bar over rows at pitch 8 that the window follows. `presses` DOWN presses, with FUNC
   held for the first when `func`; the keys go through dk_focus_route as in a module. */
static void plain_list_frame(const dk_canvas *c, uint32_t presses, uint32_t func)
{
    static union {
        dk_focus focus;
        uint8_t block[1024];
    } slot;
    static const dk_browser_item files[] = {{"..", "/KITS", 0, 0, 0, 0},
                                            {0, "> BASS", 0, 0, 0, 0},
                                            {0, "> DRUMS", 0, 0, 0, 0},
                                            {0, "AMEN.WAV", "92K", 0, 0, 0},
                                            {0, "CLAP 1.WAV", "4.1K", 0, 0, 0},
                                            {0, "HAT.WAV", "2.2K", 0, 0, 0},
                                            {0, "KICK 808.WAV", "310K", 0, 0, 0},
                                            {0, "RIM.WAV", "1.0K", 0, 0, 0},
                                            {0, "SNARE LONG NAME.WAV", "1.2M", 0, 0, 0},
                                            {0, "TOM.WAV", "8.8K", 0, 0, 0},
                                            {0, "+3 MORE", 0, 0, 0, 0}};
    dk_focus *focus = &slot.focus;
    dk_browser_view rows = dk_browser_view_make(files, 11);
    dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_sub_canvas bar = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7),
                  list = dk_layout_inset(c, 0, 8, 0, 0);
    dk_input_event down = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_DOWN, .flags = DK_INPUT_FLAG_DOWN};
    dk_route out;
    dk_component id;
    dk_focus_init_sized(focus, 0, sizeof slot);
    id = dk_focus_add_list(focus);
    dk_focus_list_draw_plain(&list.canvas, focus, id, &rows, 0);
    for (uint32_t i = 0; i < presses; i++) {
        down.flags = DK_INPUT_FLAG_DOWN | (i == 0 && func ? DK_INPUT_FLAG_FUNC : 0);
        dk_focus_route(focus, &down, &sources, &out);
        dk_focus_list_draw_plain(&list.canvas, focus, id, &rows, 0);
    }
    dk_focus_list_draw_plain(&list.canvas, focus, id, &rows, 0);
    dk_title_bar_draw(&bar.canvas, "/KITS", 0);
}
static void plain_list_start(const dk_canvas *c)
{
    plain_list_frame(c, 0, 0);
}
/* DOWN past the last row of the box: the window moves by one row and the cursor stays on the bottom row */
static void plain_list_follow(const dk_canvas *c)
{
    plain_list_frame(c, 9, 0);
}
static void plain_list_page(const dk_canvas *c)
{
    plain_list_frame(c, 1, 1);
}

static const dk_story browser_list_stories[] = {
    {"plain-list-start", plain_list_start, 0,
     "the plain list of a focus, the stock sample browser's look: a folder bar over rows at pitch 8, the cursor row inverted, the size at the right edge, the scroll bar",
     DK_STORY_SCREEN},
    {"plain-list-follow", plain_list_follow, 0,
     "nine DOWN presses: the cursor has left the box, so the window followed it by one row and the cursor rests on the bottom row",
     DK_STORY_SCREEN},
    {"plain-list-page", plain_list_page, 0,
     "FUNC and DOWN: the cursor steps by the rows the box holds (7), the draw told the focus",
     DK_STORY_SCREEN},
    {"browser-list-row-function", browser_list_row_function, 0,
     "a list of a thousand rows that the module builds one at a time through the view's row function: the draw asks for the rows it shows, the cursor in the middle",
     DK_STORY_SCREEN},
    {"browser-list-focus-start", browser_list_focus_start, 0,
     "a list a focus drives (dk_focus_add_list), as a module builds it: the cursor, which starts on a header, is the focus's and rests on the first action, drawn with no cursor field set by the module",
     DK_STORY_SCREEN},
    {"browser-list-focus-down", browser_list_focus_down, 0,
     "one DOWN through dk_focus_route: the cursor is on the second action and the draw shows it",
     DK_STORY_SCREEN},
    {"browser-list-focus-over-header", browser_list_focus_over_header, 0,
     "three DOWN: the cursor passes the header between the modules and lands on the next action, never on the header",
     DK_STORY_SCREEN},
    {"browser-list-focus-page", browser_list_focus_page, 0,
     "FUNC and DOWN: the cursor steps by the rows the box holds, which the draw told the focus",
     DK_STORY_SCREEN},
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
