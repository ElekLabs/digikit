/* Stories of the inset layout (<dk/ui/layout/inset.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* the screen box and the box a margin in from each edge, and a box of that box with other margins */
static void inset_showcase(const dk_canvas *c)
{
    dk_sub_canvas outer = dk_layout_inset(c, 0, 0, 0, 0);
    dk_sub_canvas padded = dk_layout_inset(&outer.canvas, 6, 6, 6, 6);
    dk_sub_canvas deeper = dk_layout_inset(&padded.canvas, 10, 4, 2, 4);
    dk_story_outline(&outer, "BOX");
    dk_story_outline(&padded, "PAD");
    dk_story_outline(&deeper, "IN");
}
/* margins that together exceed the box leave a box with no pixels: nothing is drawn */
static void inset_exceed(const dk_canvas *c)
{
    dk_sub_canvas none = dk_layout_inset(c, 60, 0, 60, 0);
    dk_story_outline(&none, "GONE");
}

static const dk_story inset_stories[] = {
    {"inset-showcase", inset_showcase, 0,
     "a box, the box a margin in from each edge, and a deeper one with its own margins",
     DK_STORY_PAGE},
    {"inset-exceed", inset_exceed, 0,
     "margins that exceed the box leave a box with no pixels: nothing is drawn",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
};

const dk_story *dk_stories_layout_inset(unsigned *count)
{
    *count = (unsigned)(sizeof inset_stories / sizeof inset_stories[0]);
    return inset_stories;
}
