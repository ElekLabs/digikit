/* Scenario: the detail list under keys. The behaviour is the list of a focus, as a module has it: the keys go through dk_focus_route, the list draws from dk_focus_list_selected and gives the
   number of its rows back with dk_focus_list_shown. The long name scrolls with the time, as the device moves it at each redraw.
   Script: DOWN, DOWN, FUNC + DOWN (a screen), FUNC + UP, then the long name after 3 seconds. */
#include <dk/ui/components/detail_list.h>
#include <dk/ui/controls/focus.h>
#include <dk/ui/ui.h>
#include "../stories.h"

static const dk_detail_list_item keys_items[] = {
    {.name = "CUTOFF", .value = "CC 74"},
    {.name = "DECAY", .value = "CC 75"},
    {.name = "A MAPPING WITH A LONG NAME", .value = "CC 76"},
    {.name = "RESONANCE", .value = "CC 77"},
    {.name = "TRACK 2", .header = 1},
    {.name = "PLUCK DECAY", .value = "CC 21"},
    {.name = "FILTER PAN", .value = "CC 10"},
    {.name = "FILTER ENV", .value = "NRPN 1:20"},
    {.name = "DELAY TIME", .value = "CC 82"},
};

/* the key presses of the script, with their flags */
static const struct {
    uint16_t key;
    uint16_t func;
} keys_presses[] = {{DK_KEY_DOWN, 0}, {DK_KEY_DOWN, 0}, {DK_KEY_DOWN, 1}, {DK_KEY_UP, 1}};

/* The screen after `presses` key presses, and `ms` milliseconds later. */
static void keys_frame(const dk_canvas *c, uint32_t presses, int32_t ms)
{
    static union {
        dk_focus focus;
        uint8_t block[1024];
    } slot;
    dk_focus *focus = &slot.focus;
    dk_detail_list_view view = {0};
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_browser_view rows;
    dk_focus_sources sources;
    dk_component list;
    dk_route out;
    view.items = keys_items;
    view.count = sizeof keys_items / sizeof keys_items[0];
    view.device = dk_story_device();
    rows = dk_detail_list_rows(&view);
    sources = dk_focus_sources_make(0, &rows);
    dk_focus_init_sized(focus, 0, sizeof slot);
    list = dk_focus_add_list(focus);
    for (uint32_t i = 0; i <= presses; i++) {
        view.cursor = dk_focus_list_selected(focus, list, &rows);
        view.group = view.cursor > 4 ? "TRACK 2" : "TRACK 1";
        /* the owner of the rows: eight items, and one heading before the rows of the second group */
        view.item_count = view.count - 1;
        view.item_position = view.cursor - (view.cursor > 4);
        dk_focus_list_shown(focus, list, dk_detail_list_draw(c, &view));
        if (i < presses) {
            dk_input_event key = {.kind = DK_INPUT_KEY, .control = keys_presses[i].key};
            key.flags = DK_INPUT_FLAG_DOWN | (keys_presses[i].func ? DK_INPUT_FLAG_FUNC : 0);
            dk_focus_route(focus, &key, &sources, &out);
            key.flags = DK_INPUT_FLAG_TAP;
            dk_focus_route(focus, &key, &sources, &out);
        }
    }
    if (ms) {
        dk_scroll_text_wind(&scroll, ms);
        dk_detail_list_advance(c, &view, &scroll);
        view.scroll = &scroll;
        dk_detail_list_draw(c, &view);
    }
}

static void keys_start(const dk_canvas *c)
{
    keys_frame(c, 0, 0);
}
static void keys_down(const dk_canvas *c)
{
    keys_frame(c, 1, 0);
}
static void keys_long(const dk_canvas *c)
{
    keys_frame(c, 2, 0);
}
static void keys_scrolled(const dk_canvas *c)
{
    keys_frame(c, 2, 3000);
}
static void keys_screen_down(const dk_canvas *c)
{
    keys_frame(c, 3, 0);
}
static void keys_screen_up(const dk_canvas *c)
{
    keys_frame(c, 4, 0);
}

static const dk_story keys_stories[] = {
    {"detail-list-keys-1-start", keys_start, 0, "step 1: the cursor is on the first row",
     DK_STORY_SCREEN},
    {"detail-list-keys-2-down", keys_down, 0, "step 2, DOWN: one row down", DK_STORY_SCREEN},
    {"detail-list-keys-3-long", keys_long, 0, "step 3, DOWN: a name that does not fit",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"detail-list-keys-4-scrolled", keys_scrolled, 0, "step 4, after 3 s: the name has scrolled",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"detail-list-keys-5-screen-down", keys_screen_down, 0,
     "step 5, FUNC + DOWN: one screen down, past a group heading",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"detail-list-keys-6-screen-up", keys_screen_up, 0, "step 6, FUNC + UP: one screen up",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
};

const dk_story *dk_stories_scenarios_detail_list_keys(unsigned *count)
{
    *count = (unsigned)(sizeof keys_stories / sizeof keys_stories[0]);
    return keys_stories;
}
