/* outline.h: draws a layout box as an outline with a short label, for the stories of the layout tier (sdk/stories/layout): the boxes `dk_layout_*` produce, made visible. */
#ifndef DK_STORY_OUTLINE_H
#define DK_STORY_OUTLINE_H
#include <dk/ui/ui.h>

/* The outline of `box` (one pixel inside its edge) in the canvas it is a box of, and `label` in its top-left corner (cut by the box). */
static inline void dk_story_outline(const dk_sub_canvas *box, const char *label)
{
    const dk_canvas *c = box->parent;
    if (box->canvas.width && box->canvas.height)
        c->frame_rect(c, box->x, box->y, box->x + (int32_t)box->canvas.width - 1,
                      box->y + (int32_t)box->canvas.height - 1, 1);
    if (label)
        box->canvas.text(&box->canvas, 2, 2, label);
}
#endif
