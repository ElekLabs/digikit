/* <dk/ui/widgets/indicator.h>: shows a status as a status glyph: the busy spinner (`status/busy`), the load state (`status/load`), the progress (`status/progress`), the health
   (`status/health`) or the LED (`widget/led`). The glyph is placed in the box it is given. A value glyph (busy, progress) takes `value` of 0..`max` and shows the frame
   `dk_glyph_frame_at` picks (a spinner's `value` is its step: the caller advances it); a states glyph (load, health, LED) takes `value` as the state's index and an index past the last
   state uses the last one (`max` is not used). A NULL glyph draws nothing. Display only. */
#ifndef DK_UI_WIDGETS_INDICATOR_H
#define DK_UI_WIDGETS_INDICATOR_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>

/**
 * Draws the status glyph `g` for `value`, placed in `box`.
 * @param box the box to draw in
 * @param place where the glyph sits in the box
 * @param g the status glyph
 * @param value the progress (value glyph) or the state index (states glyph)
 * @param max the value of the last frame of a value glyph; not used for a states glyph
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
