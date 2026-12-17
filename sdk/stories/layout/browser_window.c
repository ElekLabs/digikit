/* Stories of the browser window (<dk/ui/layout/browser_window.h>): which rows of a list show where, drawn as outlined rows around the cursor's block. */
#include "../outline.h"
#include "../stories.h"

enum { ROWS_MAX = 12 };

/* the rows of a window as boxes (only the rows that lie whole in the page: a row cut by the page edge is the stock's business, not this story's): the cursor block in the middle, the rows above and below it as far as the window shows them */
static void window_rows(const dk_canvas *c, uint32_t count, uint32_t cursor)
{
    const int32_t pitch = 6, block_h = 14;
    const dk_sub_canvas block =
        dk_layout_place(c, (int32_t)c->width, block_h, DK_ALIGN_LEFT, DK_ALIGN_MIDDLE);
    const int32_t above_first = block.y - pitch, below_first = block.y + block_h;
    const dk_browser_window w = dk_layout_browser_window(
        count, cursor, dk_layout_browser_above_fit(above_first, pitch, 0),
        dk_layout_browser_below_fit(below_first, pitch, (int32_t)c->height - pitch + 1));
    dk_sub_canvas cell = dk_canvas_sub(c, 0, block.y, (int32_t)c->width, block_h);
    dk_story_outline(&cell, "CURSOR");
    for (uint32_t k = 1; k <= w.above; k++) {
        cell =
            dk_canvas_sub(c, 0, above_first - (int32_t)(k - 1) * pitch, (int32_t)c->width, pitch);
        dk_story_outline(&cell, 0);
    }
    for (uint32_t k = 1; k <= w.below; k++) {
        cell =
            dk_canvas_sub(c, 0, below_first + (int32_t)(k - 1) * pitch, (int32_t)c->width, pitch);
        dk_story_outline(&cell, 0);
    }
}

/* the cursor in the middle of a long list: the rows that fit above and below it all show items */
static void browser_window_showcase(const dk_canvas *c)
{
    window_rows(c, ROWS_MAX, 5);
}
/* the first item: nothing above the block */
static void browser_window_first(const dk_canvas *c)
{
    window_rows(c, ROWS_MAX, 0);
}
/* the last item: nothing below the block */
static void browser_window_last(const dk_canvas *c)
{
    window_rows(c, ROWS_MAX, ROWS_MAX - 1);
}
/* three items with the cursor on the second: one row above, one below */
static void browser_window_short(const dk_canvas *c)
{
    window_rows(c, 3, 1);
}

static const dk_story browser_window_stories[] = {
    {"browser-window-showcase", browser_window_showcase, 0,
     "the cursor in the middle of a long list: the block never moves and every row that fits above and below it shows an item",
     DK_STORY_PAGE},
    {"browser-window-first", browser_window_first, 0,
     "the first item: the rows above the block stay blank", DK_STORY_PAGE},
    {"browser-window-last", browser_window_last, 0,
     "the last item: the rows below the block stay blank", DK_STORY_PAGE},
    {"browser-window-short", browser_window_short, 0,
     "three items with the cursor on the second: one row above and one below, the rest blank",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_browser_window(unsigned *count)
{
    *count = (unsigned)(sizeof browser_window_stories / sizeof browser_window_stories[0]);
    return browser_window_stories;
}
