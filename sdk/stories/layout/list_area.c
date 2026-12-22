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

/* a wider strip, and a box narrower than the strip and its gap: the list has no pixels */
static void list_area_narrow(const dk_canvas *c)
{
    dk_sub_canvas col[2], list, bar;
    dk_layout_cols(c, 2, 2, col);
    dk_layout_list_area_w(&col[0].canvas, 9, &list, &bar);
    dk_story_outline(&list, "LIST");
    dk_story_outline(&bar, 0);
    {
        dk_sub_canvas thin = dk_layout_place(&col[1].canvas, 5, (int32_t)col[1].canvas.height,
                                             DK_ALIGN_LEFT, DK_ALIGN_TOP);
        dk_layout_list_area(&thin.canvas, &list, &bar);
        dk_story_outline(&thin, 0);
        dk_story_outline(&bar, "B");
    }
}

static const dk_story list_area_stories[] = {
    {"list-area-showcase", list_area_showcase, 0,
     "the list area and the 5 pixel scrollbar strip at the right edge, with a gap between",
     DK_STORY_PAGE},
    {"list-area-narrow", list_area_narrow, 0,
     "a 9 pixel strip on the left, and a box 5 pixels wide on the right: the strip takes the box and the list has no pixels",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_list_area(unsigned *count)
{
    *count = (unsigned)(sizeof list_area_stories / sizeof list_area_stories[0]);
    return list_area_stories;
}
