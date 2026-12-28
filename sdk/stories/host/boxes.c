/* The run of a story whose text boxes are wanted (DK_STORY_BOXES): the story draws through a recording canvas (<dk/platform/canvas_record.h>, the one rule of a box). Host only: the
   device viewer does not compile it. */
#include <dk/platform/canvas_record.h>

#include "../story.h"

/* The runner keeps the box (packages/dkstories). */
void dk_story_text_box(int32_t x, int32_t y, int32_t w, int32_t h);

static void note(void *arg, int32_t x, int32_t y, int32_t w, int32_t h)
{
    (void)arg;
    dk_story_text_box(x, y, w, h);
}

void dk_story_run_recorded(void (*draw)(const dk_canvas *), const dk_canvas *page,
                           dk_clip_count *cut)
{
    const dk_recorder recorder = dk_recorder_make(page, note, 0);
    dk_story_run(draw, &recorder.canvas, cut);
}
