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
        unsigned n = dk_text_append(out, 0, 32, "FITTING TEXT", 32);
        dk_sub_canvas box =
            dk_layout_inset(&rows[i].canvas, 0, 0, (int32_t)rows[i].canvas.width - room[i], 0);
        dk_text_fit(&box.canvas, out, n, room[i]);
        dk_story_outline(&box, out);
    }
}

static const dk_story text_fit_stories[] = {
    {"text-fit-showcase", text_fit_showcase, 0,
     "one text in boxes of 60, 30 and 0 pixels: whole, cut by whole characters, and nothing",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_layout_text_fit(unsigned *count)
{
    *count = (unsigned)(sizeof text_fit_stories / sizeof text_fit_stories[0]);
    return text_fit_stories;
}
