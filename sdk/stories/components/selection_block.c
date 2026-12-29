/* Stories of the selection block (<dk/ui/components/selection_block.h>): the tall selected item of the preset browser (finding 210) with neutral demo data. */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { BLOCK_W = 90 };

/* the block in its box: the stock browser's height, centred across the page */
static void block_with(const dk_canvas *c, const char *left, const char *right, const char *name,
                       const dk_scroll_text *state, const dk_selection_block_style *style)
{
    dk_sub_canvas box =
        dk_layout_place(c, BLOCK_W, DK_BROWSER_BLOCK_H, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_selection_block_draw(&box.canvas, left, right, name, state, style);
}

/* bank and slot at the left, the category at the right, the name below in the large font */
static void selection_block_showcase(const dk_canvas *c)
{
    block_with(c, "A:002", "SNRE", "SOFT TAP", 0, 0);
}
/* no left and no right text: the top line is empty and the name stays where it is */
static void selection_block_bare(const dk_canvas *c)
{
    block_with(c, 0, 0, "SOFT TAP", 0, 0);
}
/* a name wider than the block is cut by whole characters, as the stock cuts it */
static void selection_block_long(const dk_canvas *c)
{
    block_with(c, "A:002", "SNRE", "A VERY LONG PRESET NAME INDEED", 0, 0);
}
/* digikit's choice: the name scrolls when it does not fit; shown after 3 seconds, so its start is cut off */
static void selection_block_scrolling(const dk_canvas *c)
{
    const dk_selection_block_style style = dk_selection_block_style_scrolling();
    dk_scroll_text state = dk_scroll_text_make();
    dk_sub_canvas box =
        dk_layout_place(c, BLOCK_W, DK_BROWSER_BLOCK_H, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    const char *name = "A VERY LONG PRESET NAME INDEED";
    dk_scroll_text_wind(&state, 3000);
    dk_selection_block_advance(&box.canvas, name, &state, &style);
    dk_selection_block_draw(&box.canvas, "A:002", "SNRE", name, &state, &style);
}

/* a top line longer than the block: the right text stays whole, the left text is cut by whole characters to the room that is left (a gap kept), and does not reach it */
static void selection_block_top_long(const dk_canvas *c)
{
    block_with(c, "TAKEN BY A LONG MODULE NAME", "STOCK", "NEXT TRACK", 0, 0);
}
/* a long top line with no right text: the left text takes the whole top line, cut at the block's right margin */
static void selection_block_top_long_alone(const dk_canvas *c)
{
    block_with(c, "KEYS HELD BY A LONG MODULE NAME", 0, "NEXT TRACK", 0, 0);
}

static void detail_with(const dk_canvas *c, const dk_selection_block_detail *detail,
                        const char *name)
{
    dk_sub_canvas box =
        dk_canvas_sub(c, DK_DETAIL_BLOCK_X, 0, (int32_t)c->width - 2 * DK_DETAIL_BLOCK_X,
                      detail->state ? DK_DETAIL_BLOCK_STATE_H : DK_DETAIL_BLOCK_H);
    dk_selection_block_detail_draw(&box.canvas, detail, name, 0);
}
/* the opened row: corner texts, the signal square and a state line, with rounded corners */
static void selection_block_detail_state(const dk_canvas *c)
{
    const dk_selection_block_detail detail = {
        .left = "CC 74", .right = "CHAN 1", .state = "THIS PROJECT", .signal = 1};
    detail_with(c, &detail, "CUTOFF");
}
/* the opened row with keys in place of the left text */
static void selection_block_detail_keys(const dk_canvas *c)
{
    const dk_selection_block_detail detail = {.chord = {DK_KEY_FUNC, DK_KEY_UP, 1}};
    detail_with(c, &detail, "NEXT TRACK");
}

static const dk_story selection_block_stories[] = {
    {"selection-block-top-long", selection_block_top_long, 0,
     "a left text that is too long is cut by whole characters; the right text stays whole",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"selection-block-top-long-alone", selection_block_top_long_alone, 0,
     "a long left text with no right text is cut at the right margin of the block",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"selection-block-showcase", selection_block_showcase, 0,
     "the selected item of a browser: a left and a right text in the small font, the name in the large font",
     DK_STORY_PAGE},
    {"selection-block-bare", selection_block_bare, 0,
     "no left or right text: the top line is empty and the name stays in its place", DK_STORY_PAGE},
    {"selection-block-long", selection_block_long, 0,
     "a name wider than the block is cut by whole characters", DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"selection-block-scrolling", selection_block_scrolling, 0,
     "the scrolling style after 3 seconds: a long name has moved to the left", DK_STORY_PAGE},
    {"selection-block-detail-state", selection_block_detail_state, 0,
     "the opened row: corner texts, the signal square and a state line", DK_STORY_PAGE},
    {"selection-block-detail-keys", selection_block_detail_keys, 0,
     "the opened row with key caps at the top left", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_selection_block(unsigned *count)
{
    *count = (unsigned)(sizeof selection_block_stories / sizeof selection_block_stories[0]);
    return selection_block_stories;
}
