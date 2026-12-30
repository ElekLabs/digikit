/* The runner's entry into a story: the story is drawn in a counted box over the page, so every cut of every box on the way (the page edge included) is counted. */
#include <dk/platform/sub_canvas.h>
#include <dk/ui/layout/text_fit.h>
#include "story.h"

#ifdef DK_TEXT_CUT_COUNTED
/* The record of the story that draws: what its components say they leave out. The host runner draws one story at a time. */
static dk_clip_count *counting;

void dk_text_cut_note(uint32_t chars)
{
    if (counting)
        counting->chars += chars;
}

void dk_story_count_cuts(dk_clip_count *cut)
{
    counting = cut;
}
#endif

void dk_story_run(void (*draw)(const dk_canvas *), const dk_canvas *page, dk_clip_count *cut)
{
    dk_sub_canvas root =
        dk_canvas_sub_counted(page, 0, 0, (int32_t)page->width, (int32_t)page->height, cut);
#ifdef DK_TEXT_CUT_COUNTED
    dk_story_count_cuts(cut);
#endif
    draw(&root.canvas);
#ifdef DK_TEXT_CUT_COUNTED
    dk_story_count_cuts(0);
#endif
}
