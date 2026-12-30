/* Stories of the strips layout (<dk/ui/layout/strips.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* a screen as the title strip, the body and the hint strip */
static void strips_showcase(const dk_canvas *c)
{
    dk_sub_canvas title, body, hint;
    dk_layout_strips(c, &title, &body, &hint);
    dk_story_outline(&title, "TITLE");
    dk_story_outline(&body, "BODY");
    dk_story_outline(&hint, "HINT");
}

/* a box shorter than the two strips: the title gets what it has, then the hint, and no body */
static void strips_short(const dk_canvas *c)
{
    dk_sub_canvas box =
        dk_layout_place(c, 60, DK_STRIP_TITLE_H + 2, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_sub_canvas title, body, hint;
    dk_layout_strips(&box.canvas, &title, &body, &hint);
    dk_story_outline(&title, "T");
    dk_story_outline(&body, "B");
    dk_story_outline(&hint, "H");
}

static const dk_story strips_stories[] = {
    {"strips-showcase", strips_showcase, 0, "a screen as a title strip, a body and a hint strip",
     DK_STORY_PAGE},
    {"strips-short", strips_short, 0,
     "a box shorter than the two strips: the title keeps its rows, the hint gets what is left, the body has none",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
};

const dk_story *dk_stories_layout_strips(unsigned *count)
{
    *count = (unsigned)(sizeof strips_stories / sizeof strips_stories[0]);
    return strips_stories;
}
