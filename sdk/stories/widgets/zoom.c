/* Stories of the zoom widget (<dk/ui/widgets/zoom.h>). */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* a fraction: one decimal below 10 */
static void zoom_fraction(const dk_canvas *c)
{
    dk_zoom_draw(c, DK_PLACE_CENTER, dk_story_glyph("play/zoom"), 362, 0);
}
/* a NULL glyph draws nothing: the box is only marked */
static void zoom_null_glyph(const dk_canvas *c)
{
    dk_sub_canvas box = dk_layout_place(c, 24, 19, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_story_outline(&box, 0);
    dk_zoom_draw(&box.canvas, DK_PLACE_CENTER, 0, 256, 0);
}
/* the text of a ratio at the steps where its shape changes: x1.0, x10, x100, x1000 and the largest, MAX */
static void zoom_range(const dk_canvas *c)
{
    static const uint32_t ratio[5] = {256, 2560, 25600, 256000, 4000000};
    dk_sub_canvas row[5];
    dk_layout_rows(c, 5, 0, row);
    for (unsigned i = 0; i < 5; i++)
        dk_zoom_draw(&row[i].canvas, DK_PLACE_CENTER, dk_story_glyph("play/zoom"), ratio[i], 0);
}

static const dk_story zoom_stories[] = {
    {"zoom-fraction", zoom_fraction, 0, "a fraction shows one decimal below 10", DK_STORY_PAGE},
    {"zoom-null-glyph", zoom_null_glyph, 0, "a NULL glyph draws nothing: only the box is marked",
     DK_STORY_PAGE},
    {"zoom-range", zoom_range, 0,
     "the ratio at x1, x10, x100, x1000 and past x9999 where it reads MAX", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_zoom(unsigned *count)
{
    *count = (unsigned)(sizeof zoom_stories / sizeof zoom_stories[0]);
    return zoom_stories;
}
