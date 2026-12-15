/* Stories of the list area layout (<dk/ui/layout/list_area.h>): the boxes it writes, drawn as outlines. */
#include "../outline.h"
#include "../stories.h"

/* a box split into the list and the scrollbar strip at its right edge */
static void list_area_showcase(const dk_canvas *c)
{
    dk_sub_canvas list, bar;
    dk_layout_list_area(c, &list, &bar);
    dk_story_outline(&list, "LIST");
    dk_story_outline(&bar, 0);
}

static const dk_story list_area_stories[] = {
    {"list-area-showcase", list_area_showcase, 0,
     "the list area and the 5 pixel scrollbar strip at the right edge, with a gap between",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_list_area(unsigned *count)
{
    *count = (unsigned)(sizeof list_area_stories / sizeof list_area_stories[0]);
    return list_area_stories;
}
