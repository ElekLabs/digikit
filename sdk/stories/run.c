/* The runner's entry into a story: the story is drawn in a counted box over the page, so every cut of every box on the way (the page edge included) is counted. */
#include <dk/platform/sub_canvas.h>
#include "story.h"

void dk_story_run(void (*draw)(const dk_canvas *), const dk_canvas *page, dk_clip_count *cut)
{
    dk_sub_canvas root =
        dk_canvas_sub_counted(page, 0, 0, (int32_t)page->width, (int32_t)page->height, cut);
    draw(&root.canvas);
}
