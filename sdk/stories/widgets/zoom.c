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
static const dk_story zoom_stories[] = {
    {"zoom-fraction", zoom_fraction, 0, "a fraction shows one decimal below 10", DK_STORY_PAGE},
    {"zoom-null-glyph", zoom_null_glyph, 0, "a NULL glyph draws nothing: only the box is marked",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_zoom(unsigned *count)
{
    *count = (unsigned)(sizeof zoom_stories / sizeof zoom_stories[0]);
    return zoom_stories;
}
