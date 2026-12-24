/* Scenario: the sample chooser screen (sdk/src/chooser/screen.c, built beside the stories as its own unit by packages/dkstories/build.rs), the code a module links, drawn by the components of the system package. The view pool is a stub that keeps the view's callbacks, so a frame
   is the screen after the keys of a script went through its `input` (the focus's routing) and one `draw`. The rows are a flow of the story's own: a slot list and a folder of files. */
#include <string.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "../../src/chooser/screen.h"

/* ---- the stub of the view pool: the one view, its callbacks ---- */
static dk_ui_view_desc story_view;
static int story_view_open;

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc)
{
    (void)ui;
    story_view = *desc;
    story_view_open = 1;
    return (dk_ui_view *)&story_view;
}
void dk_ui_view_close(dk_ui_view *view)
{
    (void)view;
    story_view_open = 0;
}

/* ---- the flow of the story ---- */
enum { CH_SLOTS = 16, CH_FILES = 14 };
static const char *const slot_names[CH_SLOTS] = {"KICK808", "SNARE_A", "LOOP", "X", "BIGONE", 0};
static const char *const slot_tails[CH_SLOTS] = {"S 1.2s", "M 0.4s", "LOADING...", "QUEUED",
                                                 "!POOL FULL"};
static const char *const file_names[CH_FILES] = {
    "AMEN.WAV",  "BASS 1.WAV",          "CLAP 1.WAV", "HAT.WAV",   "KICK 808.WAV",
    "RIM.WAV",   "SNARE LONG NAME.WAV", "TOM A.WAV",  "TOM B.WAV", "TOM C.WAV",
    "VOX 1.WAV", "VOX 2.WAV",           "ZAP.WAV",    "ZIP.WAV"};
static const char *const file_sizes[CH_FILES] = {"92K",  "310K", "4.1K", "2.2K", "310K",
                                                 "1.0K", "1.2M", "8.8K", "8.8K", "8.8K",
                                                 "64K",  "64K",  "3.0K", "3.1K"};
static int story_picked = -1;

static void chooser_put(char *to, size_t cap, const char *from)
{
    size_t i = 0;
    while (from && from[i] && i + 1 < cap) {
        to[i] = from[i];
        i++;
    }
    to[i] = 0;
}

static uint32_t slots_count(void *arg)
{
    (void)arg;
    return CH_SLOTS;
}
static void slots_cells(void *arg, uint32_t first, uint32_t n, dk_chooser_cell *out)
{
    (void)arg;
    for (uint32_t k = 0; k < n; k++) {
        uint32_t i = first + k;
        char left[4] = {(char)('0' + i / 10), (char)('0' + i % 10), i == 1 ? '>' : 0, 0};
        memset(&out[k], 0, sizeof out[k]);
        chooser_put(out[k].left, sizeof out[k].left, left);
        chooser_put(out[k].name, sizeof out[k].name, i < 5 ? slot_names[i] : "-");
        chooser_put(out[k].right, sizeof out[k].right, i < 5 ? slot_tails[i] : "");
    }
}
/* the rows of the browser the story's flow has now: the listing's count (0 while it reads) */
static uint32_t ch_files_now = 1 + CH_FILES;
static uint32_t files_count(void *arg)
{
    (void)arg;
    return ch_files_now;
}
static void files_cells(void *arg, uint32_t first, uint32_t n, dk_chooser_cell *out)
{
    (void)arg;
    for (uint32_t k = 0; k < n; k++) {
        uint32_t i = first + k;
        memset(&out[k], 0, sizeof out[k]);
        if (i == 0) {
            chooser_put(out[k].name, sizeof out[k].name, "..");
            chooser_put(out[k].right, sizeof out[k].right, "/KITS");
        } else {
            chooser_put(out[k].name, sizeof out[k].name, file_names[i - 1]);
            chooser_put(out[k].right, sizeof out[k].right, file_sizes[i - 1]);
        }
    }
}
static void story_picked_row(void *arg, uint32_t row)
{
    (void)arg;
    story_picked = (int)row;
}
static const char *const panel_items[2] = {"SELECT", "INFO"};
static void story_panel(void *arg, uint32_t row)
{
    (void)arg;
    (void)row;
    dk_chooser_screen_set_panel(panel_items, 2);
}
static uint32_t info_count(void *arg)
{
    (void)arg;
    return 3;
}
static const char *info_line(void *arg, uint32_t i)
{
    static const char *const lines[3] = {"KICK 808.WAV", "KITS/KICK 808.WAV", "SIZE 317440 BYTES"};
    (void)arg;
    return lines[i];
}
static const dk_chooser_lines info_lines = {sizeof(dk_chooser_lines), info_count, info_line, 0};
static void story_action(void *arg, uint32_t row, uint32_t item)
{
    (void)arg;
    (void)row;
    if (item == 1)
        dk_chooser_screen_set_info(&info_lines);
}
static const dk_chooser_rows slots_rows = {sizeof(dk_chooser_rows), slots_count, slots_cells, 0, 0};
static const dk_chooser_rows files_rows = {sizeof(dk_chooser_rows), files_count, files_cells, 0, 0};
static const dk_chooser_events slots_events = {
    sizeof(dk_chooser_events), story_picked_row, 0, story_panel, story_action, 0, 0};
static const dk_chooser_events files_events = {
    sizeof(dk_chooser_events), story_picked_row, 0, story_panel, story_action, 0, 0};

/* ---- a frame: the screen opened, the keys of `script`, one draw ---- */
typedef struct chooser_key {
    uint32_t control, flags;
} chooser_key;
enum {
    CH_PRESS = DK_INPUT_FLAG_DOWN,
    CH_TAP = DK_INPUT_FLAG_TAP,
    CH_FUNC_PRESS = DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC
};

static void chooser_send(const chooser_key *k)
{
    dk_input_event e = {.kind = DK_INPUT_KEY, .control = k->control, .flags = k->flags};
    story_view.input(story_view.arg, &e);
}
static void chooser_tap(uint32_t control)
{
    chooser_key down = {control, CH_PRESS}, up = {control, CH_TAP};
    chooser_send(&down);
    chooser_send(&up);
}

static void chooser_frame(const dk_canvas *c, int32_t level, const chooser_key *keys, unsigned n,
                          const char *text)
{
    ch_files_now = 1 + CH_FILES;
    dk_chooser_screen_close(0, 0, 0);
    dk_chooser_screen_open((dk_ui *)&story_view, "SAMPLES", 0);
    dk_chooser_screen_set_level(DK_CHOOSER_LEVEL_SLOTS, &slots_rows, &slots_events);
    dk_chooser_screen_set_level(DK_CHOOSER_LEVEL_BROWSER, &files_rows, &files_events);
    dk_chooser_screen_set_folder(text);
    dk_chooser_screen_show(level);
    story_view.draw(story_view.arg, c);
    for (unsigned i = 0; i < n; i++) {
        if (keys[i].flags == CH_TAP)
            chooser_tap(keys[i].control);
        else
            chooser_send(&keys[i]);
        story_view.draw(story_view.arg, c);
    }
    story_view.draw(story_view.arg, c);
}

static void chooser_slots_start(const dk_canvas *c)
{
    chooser_frame(c, DK_CHOOSER_LEVEL_SLOTS, 0, 0, "/");
}
static void chooser_slots_down(const dk_canvas *c)
{
    static const chooser_key keys[] = {{DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}};
    chooser_frame(c, DK_CHOOSER_LEVEL_SLOTS, keys, 2, "/");
}
static void chooser_browser_start(const dk_canvas *c)
{
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, 0, 0, "/KITS");
}
static void chooser_browser_follow(const dk_canvas *c)
{
    static const chooser_key keys[] = {
        {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP},
        {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP},
        {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}};
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, keys, 9, "/KITS");
}
static void chooser_browser_page(const dk_canvas *c)
{
    static const chooser_key keys[] = {{DK_KEY_DOWN, CH_FUNC_PRESS}};
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, keys, 1, "/KITS");
}
static void chooser_browser_panel(const dk_canvas *c)
{
    static const chooser_key keys[] = {{DK_KEY_DOWN, CH_TAP}, {DK_KEY_RIGHT, CH_PRESS}};
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, keys, 2, "/KITS");
}
static void chooser_browser_info(const dk_canvas *c)
{
    static const chooser_key keys[] = {{DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP},
                                       {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP},
                                       {DK_KEY_DOWN, CH_TAP}, {DK_KEY_RIGHT, CH_PRESS},
                                       {DK_KEY_DOWN, CH_TAP}, {DK_KEY_YES, CH_TAP}};
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, keys, 8, "/KITS");
}

/* The browser while its listing reads (no rows), then the rows arrive and the flow selects the file it was looking for (the late listing of `settle`): the next draw applies the select. */
static void chooser_browser_late_select(const dk_canvas *c)
{
    ch_files_now = 0;
    dk_chooser_screen_close(0, 0, 0);
    dk_chooser_screen_open((dk_ui *)&story_view, "SAMPLES", 0);
    dk_chooser_screen_set_level(DK_CHOOSER_LEVEL_SLOTS, &slots_rows, &slots_events);
    dk_chooser_screen_set_level(DK_CHOOSER_LEVEL_BROWSER, &files_rows, &files_events);
    dk_chooser_screen_set_folder("/KITS");
    dk_chooser_screen_show(DK_CHOOSER_LEVEL_BROWSER);
    story_view.draw(story_view.arg, c);
    ch_files_now = 1 + CH_FILES; /* the listing ends ... */
    dk_chooser_screen_select(DK_CHOOSER_LEVEL_BROWSER,
                             10);       /* ... the flow selects the file it was looking for ... */
    story_view.draw(story_view.arg, c); /* ... and the next draw applies it */
    story_view.draw(story_view.arg, c);
}
/* the rows shrink under the cursor (a relist with fewer rows): the cursor goes to the last row and the window follows */
static void chooser_browser_shrink(const dk_canvas *c)
{
    static const chooser_key keys[] = {
        {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP},
        {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP},
        {DK_KEY_DOWN, CH_TAP}, {DK_KEY_DOWN, CH_TAP}};
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, keys, 10, "/KITS");
    ch_files_now = 4;
    story_view.draw(story_view.arg, c);
    story_view.draw(story_view.arg, c);
}
/* DOWN past the last row and UP past the first: the ends hold (no wrap) */
static void chooser_browser_end(const dk_canvas *c)
{
    static const chooser_key keys[] = {{DK_KEY_DOWN, CH_FUNC_PRESS}, {DK_KEY_DOWN, CH_FUNC_PRESS},
                                       {DK_KEY_DOWN, CH_FUNC_PRESS}, {DK_KEY_DOWN, CH_FUNC_PRESS},
                                       {DK_KEY_DOWN, CH_TAP},        {DK_KEY_DOWN, CH_TAP}};
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, keys, 6, "/KITS");
}
/* FUNC and UP from the last row: a page up (7 rows) */
static void chooser_browser_page_up(const dk_canvas *c)
{
    static const chooser_key keys[] = {{DK_KEY_DOWN, CH_FUNC_PRESS},
                                       {DK_KEY_DOWN, CH_FUNC_PRESS},
                                       {DK_KEY_DOWN, CH_FUNC_PRESS},
                                       {DK_KEY_DOWN, CH_FUNC_PRESS},
                                       {DK_KEY_UP, CH_FUNC_PRESS}};
    chooser_frame(c, DK_CHOOSER_LEVEL_BROWSER, keys, 5, "/KITS");
}

static const dk_story chooser_stories[] = {
    {"chooser-browser-late-select", chooser_browser_late_select, 0,
     "the listing ends after a first draw with no rows, then the flow selects row 10: the cursor is on it and the window shows it",
     DK_STORY_SCREEN},
    {"chooser-browser-shrink", chooser_browser_shrink, 0,
     "ten DOWN, then the rows shrink to four: the cursor is on the last row and the window is back at the top",
     DK_STORY_SCREEN},
    {"chooser-browser-end", chooser_browser_end, 0,
     "FUNC and DOWN pages to the end and more DOWN: the cursor holds on the last row, the window at its last position",
     DK_STORY_SCREEN},
    {"chooser-browser-page-up", chooser_browser_page_up, 0,
     "from the last row FUNC and UP: a page up of seven rows", DK_STORY_SCREEN},
    {"chooser-slots-start", chooser_slots_start, 0,
     "the slot list of the sample chooser on the real screen: the title bar, the cursor block on the first slot, the current slot with '>', the tails of the states",
     DK_STORY_SCREEN},
    {"chooser-slots-down", chooser_slots_down, 0,
     "two DOWN on the slot list: the cursor block on the third slot, a loading one",
     DK_STORY_SCREEN},
    {"chooser-browser-start", chooser_browser_start, 0,
     "the file browser level: the folder bar, plain rows at pitch 8 with the sizes at the right edge, the cursor on the '..' row, the scroll bar",
     DK_STORY_SCREEN},
    {"chooser-browser-follow", chooser_browser_follow, 0,
     "nine DOWN in the browser: the window followed the cursor", DK_STORY_SCREEN},
    {"chooser-browser-page", chooser_browser_page, 0,
     "FUNC and DOWN in the browser: a page of seven rows", DK_STORY_SCREEN},
    {"chooser-browser-panel", chooser_browser_panel, 0,
     "RIGHT on a file: the side panel with SELECT and INFO over the list", DK_STORY_SCREEN},
    {"chooser-browser-info", chooser_browser_info, 0,
     "INFO of a file from the side panel: the name, the path and the size on a page of its own",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_chooser(unsigned *count)
{
    *count = (unsigned)(sizeof chooser_stories / sizeof chooser_stories[0]);
    return chooser_stories;
}
