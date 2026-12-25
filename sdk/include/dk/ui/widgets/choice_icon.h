/**
 * @file dk/ui/widgets/choice_icon.h
 * A choice icon shows the selected option of a parameter as its icon, for example an LFO shape.
 *
 * Use it for a parameter with a list of options. Give `dk_choice_icon_draw` the box, one glyph for each option and the number of the selected option.
 */
#ifndef DK_UI_WIDGETS_CHOICE_ICON_H
#define DK_UI_WIDGETS_CHOICE_ICON_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>

/**
 * Draws the icon of option `index`, in the box `box`.
 * @param box the box to draw in; NULL or a canvas without a `glyph` call draws nothing
 * @param place where the icon stands in the box
 * @param options `count` glyphs, one for each option, in order; NULL, or a NULL entry, draws nothing
 * @param count the number of options; 0 draws nothing
 * @param index the selected option; a value after the last option counts as the last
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
