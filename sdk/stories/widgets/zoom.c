/* Stories of the zoom widget (<dk/ui/widgets/zoom.h>). */
#include <dk/ui.h>
#include "../outline.h"
#include "../stories.h"

/* four ratios in a grid of two rows and two columns: x1.0, x1.5, x512 and the cap xMAX */
static void zoom_showcase(const dk_canvas *c)
{
    static const uint32_t ratios[4] = {256, 395, 512u * 256, 20000u * 256};
    dk_sub_canvas row[2], cell[2];
    dk_layout_rows(c, 2, 0, row);
    for (unsigned r = 0; r < 2; r++) {
        dk_layout_cols(&row[r].canvas, 2, 0, cell);
        for (unsigned k = 0; k < 2; k++)
            dk_zoom_draw(&cell[k].canvas, DK_PLACE_CENTER, dk_story_glyph("play/zoom"),
                         ratios[r * 2 + k], 0);
    }
}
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
    {"zoom-showcase", zoom_showcase, "zoom", "the zoom readout at x1.0, x1.5, x512 and the cap xMAX"},
    {"zoom-fraction", zoom_fraction, 0, "a fraction shows one decimal below 10"},
    {"zoom-null-glyph", zoom_null_glyph, 0, "a NULL glyph draws nothing: only the box is marked"},
};

const dk_story *dk_stories_widgets_zoom(unsigned *count)
{
    *count = (unsigned)(sizeof zoom_stories / sizeof zoom_stories[0]);
    return zoom_stories;
}
