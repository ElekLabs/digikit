/**
 * @file dk/ui/widgets/indicator.h
 * An indicator shows a status as a glyph: busy, load, progress, health or an LED.
 *
 * Use it to show the state of an operation. Give `dk_indicator_draw` the box, the status glyph and the value. For a busy glyph, advance the value from 0 to `max`, then start again at 0.
 */
#ifndef DK_UI_WIDGETS_INDICATOR_H
#define DK_UI_WIDGETS_INDICATOR_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>

/**
 * Draws the frame of the status glyph `g` for `value`, in the box `box`.
 * @param box the box to draw in; NULL or a canvas without a `glyph` call draws nothing
 * @param place where the glyph stands in the box
 * @param g the status glyph; NULL draws nothing
 * @param value for a progress or busy glyph, 0 to `max`; for a load, health or LED glyph, the number of the state. A value too large shows the last frame
 * @param max the value of the last frame of a progress or busy glyph; not used for the other glyphs
 */
static inline void dk_indicator_draw(const dk_canvas *box, dk_place place, const dk_glyph *g,
                                     uint32_t value, uint32_t max)
{
    dk_sub_canvas at;
    uint32_t frame;
    if (!box || !box->glyph || !g || !g->frame_count)
        return;
    if (g->kind == DK_GLYPH_KIND_STATES)
        frame = value < g->frame_count ? value : g->frame_count - 1u;
    else if (g->kind == DK_GLYPH_KIND_VALUE)
        frame = dk_glyph_frame_at(g, (int32_t)(value > max ? max : value), 0, (int32_t)max);
    else
        frame = 0;
    at = dk_layout_place_at(box, g->w, g->h, place);
    box->glyph(box, g, frame, at.x, at.y);
}
#endif
