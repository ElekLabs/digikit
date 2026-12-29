/**
 * @file dk/ui/layout/strips.h
 * The strip functions split a screen into a title strip, a body and a hint strip.
 *
 * Use them to lay out your own screen. Call `dk_layout_strips`, then draw `dk_title_bar_draw` in the title strip and `dk_hint_strip_draw` in the hint strip. Each strip is 8 rows high.
 *
 * Limits: in a box with fewer than 16 rows, the title strip gets its rows first and the body is empty.
 */
#ifndef DK_UI_LAYOUT_STRIPS_H
#define DK_UI_LAYOUT_STRIPS_H
/* For maintainers: the stock title is 8 rows (finding 188 section 3.1). The stock has no hint strip; it is the choice of digikit. For other heights use `dk_layout_rows_sized`. */
#include <stdint.h>
#include <dk/ui/layout/split.h>
#include <dk/ui/metrics/strips.h>

/**
 * Splits `box` into the title strip at the top, the body and the hint strip at the bottom. All are as wide as `box`.
 * @param box the box to split; NULL writes nothing
 * @param title receives the title strip; NULL to skip
 * @param body receives the body; NULL to skip
 * @param hint receives the hint strip; NULL to skip
 */
static inline void dk_layout_strips(const dk_canvas *box, dk_sub_canvas *title, dk_sub_canvas *body,
                                    dk_sub_canvas *hint)
{
    const int32_t sizes[3] = {DK_STRIP_TITLE_H, 0, DK_STRIP_HINT_H};
    dk_sub_canvas part[3];
    if (!box)
        return;
    dk_layout_rows_sized(box, 3, 0, sizes, part);
    if (title)
        *title = part[0];
    if (body)
        *body = part[1];
    if (hint)
        *hint = part[2];
}

#endif
