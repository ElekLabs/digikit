/* Stories of the text fitting (<dk/ui/layout/text_fit.h>): a text cut by whole characters to the room of a box, drawn under the outline of that box. */
#include "../outline.h"
#include "../stories.h"

/* the same text in boxes of three widths: whole where it fits, cut by whole characters where it does not, nothing where there is no room */
static void text_fit_showcase(const dk_canvas *c)
{
    static const int32_t room[3] = {60, 30, 0};
    dk_sub_canvas rows[3];
    dk_layout_rows(c, 3, 2, rows);
    for (unsigned i = 0; i < 3; i++) {
        char out[33];
        unsigned n = dk_text_fit_append(out, 0, 32, "FITTING TEXT", 32);
        dk_sub_canvas box =
            dk_layout_inset(&rows[i].canvas, 0, 0, (int32_t)rows[i].canvas.width - room[i], 0);
        dk_text_fit(&box.canvas, out, n, room[i]);
        dk_story_outline(&box, out);
    }
}

/* A text with its last rows below the box: at the screen's bottom edge the bitmap cuts it (the box reaches the edge, so the partial line is let through, to a single row); in a box inside the screen
   the line is refused whole. The same six offsets in both: the text's top row `k` rows below the position where it ends on the box's last row. An edge case that cuts on purpose. */
static void text_fit_screen_edge(const dk_canvas *c)
{
    enum { STEPS = 6, STEP_X = 20, BOX_H = 16 };
    int32_t fh = c->text_height_in(c, DK_FONT_SMALL), h = (int32_t)c->height;
    dk_sub_canvas inside = dk_canvas_sub(c, 0, 8, (int32_t)c->width, BOX_H);
    dk_sub_canvas bottom = dk_canvas_sub(c, 0, h - BOX_H, (int32_t)c->width, BOX_H);
    for (int32_t k = 0; k < STEPS; k++) {
        inside.canvas.text(&inside.canvas, k * STEP_X + 1, BOX_H - fh + k, "EE");
        bottom.canvas.text(&bottom.canvas, k * STEP_X + 1, BOX_H - fh + k, "EE");
    }
}

static const dk_story text_fit_stories[] = {
    {"text-fit-showcase", text_fit_showcase, 0,
     "one text in boxes of 60, 30 and 0 pixels: whole, cut by whole characters, and nothing",
     DK_STORY_PAGE},
    {"text-fit-screen-edge", text_fit_screen_edge, 0,
     "a text 0 to 5 rows below its box: in a box inside the screen refused whole, in a box at the screen bottom cut by the bitmap's edge (clips on purpose)",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
};

const dk_story *dk_stories_layout_text_fit(unsigned *count)
{
    *count = (unsigned)(sizeof text_fit_stories / sizeof text_fit_stories[0]);
    return text_fit_stories;
}
