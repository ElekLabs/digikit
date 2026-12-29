/* Stories of the text page (src/scroll_page.h, package-internal): a read-only page that the scroll component of a focus moves, the text wrapped by the width of its box. */
#include <dk/ui/ui.h>
#include "../../../../sdk/stories/stories.h"
#include "scroll_page.h"
#include "focus_internal.h"

static const char *const page_text[] = {"SAMPLE 2",
                                        "KICK808",
                                        "DRUMS/KICKS/KICK808.WAV",
                                        "STEREO 48000 HZ",
                                        "57600 FRAMES",
                                        "LENGTH 1.2s",
                                        "STATE READY",
                                        "A LONG LINE OF TEXT THAT HAS TO BREAK AT A SPACE"};
static uint32_t page_count(void *arg)
{
    (void)arg;
    return (uint32_t)(sizeof page_text / sizeof page_text[0]);
}
static const char *page_line(void *arg, uint32_t i)
{
    (void)arg;
    return page_text[i];
}
static const dk_page_lines page_lines = {page_count, page_line, 0};

/* the page of a focus, as a module builds it: the keys through dk_focus_route, the draw reads the page's first row. `downs` DOWN presses (the first with FUNC held when `func`) */
static const char *const short_text[] = {"SAMPLE 2", "KICK808", "STEREO 48000 HZ", "LENGTH 1.2s",
                                         "STATE READY"};
static uint32_t short_count(void *arg)
{
    (void)arg;
    return (uint32_t)(sizeof short_text / sizeof short_text[0]);
}
static const char *short_line(void *arg, uint32_t i)
{
    (void)arg;
    return short_text[i];
}
static const dk_page_lines short_lines = {short_count, short_line, 0};

static void page_frame_of(const dk_canvas *c, const dk_page_lines *lines, uint32_t downs,
                          uint32_t func);
static void page_frame(const dk_canvas *c, uint32_t downs, uint32_t func)
{
    page_frame_of(c, &page_lines, downs, func);
}
static void page_frame_of(const dk_canvas *c, const dk_page_lines *lines, uint32_t downs,
                          uint32_t func)
{
    static union {
        dk_focus focus;
        uint8_t block[1024];
    } slot;
    dk_focus *focus = &slot.focus;
    dk_focus_sources sources = dk_focus_sources_make(0, 0);
    dk_sub_canvas title = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7),
                  box = dk_layout_inset(c, 0, 8, 0, 0);
    dk_input_event down = {
        .kind = DK_INPUT_KEY, .control = DK_KEY_DOWN, .flags = DK_INPUT_FLAG_DOWN};
    dk_route out;
    dk_component page;
    dk_focus_init_sized(focus, 0, sizeof slot);
    page = dk_focus_add_scroll(focus);
    dk_focus_scroll_page_draw(&box.canvas, focus, page, lines);
    for (uint32_t i = 0; i < downs; i++) {
        down.flags = DK_INPUT_FLAG_DOWN | (i == 0 && func ? DK_INPUT_FLAG_FUNC : 0);
        dk_focus_route(focus, &down, &sources, &out);
    }
    dk_focus_scroll_page_draw(&box.canvas, focus, page, lines);
    dk_title_bar_draw(&title.canvas, "INFO", 0);
}

/* a page whose lines all fit: no scroll bar, and DOWN moves nothing */
static void scroll_page_short(const dk_canvas *c)
{
    page_frame_of(c, &short_lines, 3, 0);
}

static void scroll_page_showcase(const dk_canvas *c)
{
    page_frame(c, 0, 0);
}
static void scroll_page_one_down(const dk_canvas *c)
{
    page_frame(c, 1, 0);
}
/* FUNC and DOWN: a page of the rows the box holds */
static void scroll_page_func_down(const dk_canvas *c)
{
    page_frame(c, 1, 1);
}
/* many DOWN presses: the page rests with its last row at the bottom */
static void scroll_page_end(const dk_canvas *c)
{
    page_frame(c, 40, 0);
}

static const dk_story scroll_page_stories[] = {
    {"scroll-page-short", scroll_page_short, 0,
     "five short lines that fit the box, three DOWN presses: no scroll bar and the page does not move",
     DK_STORY_SCREEN},
    {"scroll-page-showcase", scroll_page_showcase, 0,
     "an INFO page taller than the screen: the lines wrapped by the box's width, the first rows, the scroll bar at the right edge",
     DK_STORY_SCREEN},
    {"scroll-page-one-down", scroll_page_one_down, 0,
     "one DOWN through dk_focus_route: the page moved by a row", DK_STORY_SCREEN},
    {"scroll-page-func-down", scroll_page_func_down, 0,
     "FUNC and DOWN: the page moved by the rows the box holds", DK_STORY_SCREEN},
    {"scroll-page-end", scroll_page_end, 0,
     "DOWN pressed past the end: the page rests with its last row at the bottom", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_scroll_page(unsigned *count)
{
    *count = (unsigned)(sizeof scroll_page_stories / sizeof scroll_page_stories[0]);
    return scroll_page_stories;
}
