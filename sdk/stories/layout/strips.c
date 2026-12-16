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

static const dk_story strips_stories[] = {
    {"strips-showcase", strips_showcase, 0, "a screen as a title strip, a body and a hint strip",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_strips(unsigned *count)
{
    *count = (unsigned)(sizeof strips_stories / sizeof strips_stories[0]);
    return strips_stories;
}
