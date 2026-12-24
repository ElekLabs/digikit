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

static const dk_story selection_block_stories[] = {
    {"selection-block-top-long", selection_block_top_long, 0,
     "a top line longer than the block (the left text \"TAKEN BY ...\"): the right text keeps its width and the left text is cut by whole characters to the room left, with a gap, never overflowing",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"selection-block-top-long-alone", selection_block_top_long_alone, 0,
     "a long left text and no right text: it fills the top line and is cut at the block's right margin",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"selection-block-showcase", selection_block_showcase, 0,
     "the tall selected item of the preset browser: the bank and slot at the left and the category at the right of the top line in the small font, the name in the large font below",
     DK_STORY_PAGE},
    {"selection-block-bare", selection_block_bare, 0,
     "no left or right text: the top line is empty and the name does not move", DK_STORY_PAGE},
    {"selection-block-long", selection_block_long, 0,
     "a name wider than the block is cut by whole characters, as the stock cuts it",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"selection-block-scrolling", selection_block_scrolling, 0,
     "digikit's choice: the name scrolls when it does not fit; shown after 3 seconds, the start cut off",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_selection_block(unsigned *count)
{
    *count = (unsigned)(sizeof selection_block_stories / sizeof selection_block_stories[0]);
    return selection_block_stories;
}
