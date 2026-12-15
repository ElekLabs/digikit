/* Stories of the sub-canvas (<dk/platform/sub_canvas.h>): a component drawn in a box that cuts it. */
#include <dk/ui.h>
#include <dk/ui/components/value_bar.h>
#include <dk/platform/sub_canvas.h>
#include "../stories.h"

/* The marker: the box's outline, one pixel outside it. */
static void mark(const dk_canvas *c, int x, int y, int w, int h)
{
    c->frame_rect(c, x - 1, y - 1, x + w, y + h, 1);
}
/* a component in a box: the same bar in a box that cuts it, and the contract of the box's size */
static void sub_canvas_contract(const dk_canvas *c)
{
    dk_sub_canvas sub = dk_canvas_sub(c, 14, 10, 70, 30);
    const dk_canvas *box = &sub.canvas;
    mark(c, 14, 10, 70, 30);
    dk_value_bar_draw(box, 4, 4, 80, 100, 127); /* 80 wide: cut at the right edge */
    dk_value_bar_draw(box, 4, 24, 40, 64, 127); /* 7 high from row 24: cut at the bottom */
    box->text(box, 30, 14, "HELLO WORLD");
    c->text(c, 1, 46, "OUTSIDE");
}

static const dk_story stories[] = {
    {"sub-canvas-contract", sub_canvas_contract, 0},
};

const dk_story *dk_stories_components_sub_canvas(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
