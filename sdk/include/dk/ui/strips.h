/* <dk/ui/strips.h>: a screen as a title strip on top, a hint strip at the bottom and the body between. The stock title takes 8 rows from the list: 7 rows of title bar plus a 1 row
   separator (the title height is set to 7 by the constructor of the compact menu, DT2 0x401106d0, DN2 0x40112044, ST 0x400f548c; finding 188). DK_STRIP_TITLE_H is those 8 rows.
   The stock UI has no hint or footer strip (none found; finding 188): the hint strip is a digikit choice, not a stock fact, and mirrors the title at 8 rows. A screen that needs
   other heights takes `dk_layout_rows_sized` (<dk/ui/split.h>). A box shorter than the two strips gives the title and hint what it has, in that order, and no body.
   Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_STRIPS_H
#define DK_UI_STRIPS_H
#include <stdint.h>
#include <dk/ui/split.h>

enum {
    DK_STRIP_TITLE_H = 8, /* the title strip: 7 rows and the separator row */
    DK_STRIP_HINT_H = 8   /* the hint strip (digikit choice, mirrors the title) */
};

/**
 * Splits `box` into the title strip (top), the body (the rest) and the hint strip (bottom), all as wide as `box`, with no gap.
 * @param box the box to split
 * @param title written: the title strip; NULL to skip
 * @param body written: the body; NULL to skip
 * @param hint written: the hint strip; NULL to skip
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
