/* Stories of the zoom widget (<dk/ui/widgets/zoom.h>). */
#include <dk/ui.h>
#include "../stories.h"

static void zoom_one(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 256);
}
static void zoom_fraction(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 362);
}
static void zoom_large(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 512 * 256);
}
static void zoom_max(const dk_canvas *c)
{
    dk_zoom_draw(c, dk_story_glyph("play/zoom"), 49, 22, 20000u * 256);
}
static void zoom_null_glyph(const dk_canvas *c)
{
    c->frame_rect(c, 37, 17, 60, 35, 1);
    dk_zoom_draw(c, 0, 49, 22, 256);
}
static void zoom_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("play/zoom");
    dk_zoom_draw(c, g, 25, 10, 256);
    dk_zoom_draw(c, g, 74, 10, 395);
    dk_zoom_draw(c, g, 25, 34, 512 * 256);
    dk_zoom_draw(c, g, 74, 34, 20000u * 256);
}

static const dk_story stories[] = {
    {"zoom-one", zoom_one, 0},
    {"zoom-fraction", zoom_fraction, 0},
    {"zoom-large", zoom_large, 0},
    {"zoom-max", zoom_max, 0},
    {"zoom-null-glyph", zoom_null_glyph, 0},
    {"zoom-contract", zoom_contract, "zoom"},
};

const dk_story *dk_stories_widgets_zoom(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
