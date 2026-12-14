/* Stories of the glyph set: the frames of the knob glyphs, drawn through `dk_canvas.glyph`. */
#include "stories.h"

/* The glyph `id` at the values `values[0..n)` of its range, left to right. */
static void row(const dk_canvas *c, const char *id, const int32_t *values, int n, int32_t min,
                int32_t max)
{
    const dk_glyph *g = dk_story_glyph(id);
    if (!g)
        return;
    for (int i = 0; i < n; i++)
        c->glyph(c, g, dk_glyph_frame_at(g, values[i], min, max), 2 + i * (g->w + 3), 18);
}

static void knob(const dk_canvas *c)
{
    static const int32_t v[] = {0, 32, 64, 96, 127};
    row(c, "widget/knob", v, 5, 0, 127);
}
static void knob_bipolar(const dk_canvas *c)
{
    static const int32_t v[] = {-127, -64, 0, 64, 127};
    row(c, "widget/knob-bipolar", v, 5, -127, 127);
}
static void fader(const dk_canvas *c)
{
    static const int32_t v[] = {0, 32, 64, 96, 127};
    row(c, "widget/fader", v, 5, 0, 127);
}
static void states(const dk_canvas *c)
{
    static const int32_t v[] = {0, 1};
    row(c, "widget/switch", v, 2, 0, 1);
}

static const dk_story stories[] = {
    {"glyph-knob", knob, 0},
    {"glyph-knob-bipolar", knob_bipolar, 0},
    {"glyph-fader", fader, 0},
    {"glyph-switch", states, 0},
};

const dk_story *dk_stories_glyphs(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
