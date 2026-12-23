/* <dk/ui/widgets/choice_icon.h>: shows a discrete parameter as the static icon of the selected option. The caller gives the options as a list of glyphs of one family (the LFO
   shapes of the `lfo` category, the waves of `wave`, the envelopes of `env`, the filters of `filter`, the effects of `fx`) and the index of the selected one; the widget draws that glyph's first frame, placed
   in the box it is given. An index past the last option uses the last option. No options, a NULL list or a NULL entry draw nothing. Display only: bindings decide input. */
#ifndef DK_UI_WIDGETS_CHOICE_ICON_H
#define DK_UI_WIDGETS_CHOICE_ICON_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>

/**
 * Draws the icon of option `index`, placed in `box`.
 * @param box the box to draw in
 * @param place where the icon sits in the box
 * @param options `count` glyphs, the family of the parameter's options in order
 * @param count the number of options
 * @param index the selected option; past the last it uses the last one
 */
static inline void dk_choice_icon_draw(const dk_canvas *box, dk_place place,
                                       const dk_glyph *const *options, uint32_t count,
                                       uint32_t index)
{
    const dk_glyph *g;
    dk_sub_canvas at;
    if (!box || !box->glyph || !options || !count)
        return;
    g = options[index < count ? index : count - 1u];
    if (!g)
        return;
    at = dk_layout_place_at(box, g->w, g->h, place);
    box->glyph(box, g, 0, at.x, at.y);
}
#endif
