/* Stories of the plain list of a focus (`dk_focus_list_draw_plain`, focus/focus_internal.h), the stock sample browser's look. They sit beside the component: it is the package's own, no module calls it. */
#include <dk/ui/ui.h>
#include "../../../../sdk/stories/stories.h"
#include "focus_internal.h"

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

static const dk_story plain_list_stories[] = {
    {"plain-list-start", plain_list_start, 0,
     "the plain list of a focus, the stock sample browser's look: a folder bar over rows at pitch 8, the cursor row inverted, the size at the right edge, the scroll bar",
     DK_STORY_SCREEN},
    {"plain-list-follow", plain_list_follow, 0,
     "nine DOWN presses: the cursor has left the box, so the window followed it by one row and the cursor rests on the bottom row",
     DK_STORY_SCREEN},
    {"plain-list-page", plain_list_page, 0,
     "FUNC and DOWN: the cursor steps by the rows the box holds (7), the draw told the focus",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_plain_list(unsigned *count)
{
    *count = (unsigned)(sizeof plain_list_stories / sizeof plain_list_stories[0]);
    return plain_list_stories;
}
