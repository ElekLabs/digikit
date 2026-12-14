/* <dk/ui/widgets/slot.h>: a sample slot readout (the SMP cell): the slot icon (`play/slot`, 9x9) and the slot number in the small font, centred in a 22x17 box at (x, y).
   `state` shows what the slot holds: READY the number (0..99, larger values clamp), EMPTY "-", LOADING "..." and MISSING the number with the icon
   inverted. Display conventions only, independent of the firmware's sample banks and parameter codes. Content wider than the box starts at its left edge. The background is not cleared: the caller clears the box. */
#ifndef DK_UI_WIDGETS_SLOT_H
#define DK_UI_WIDGETS_SLOT_H
#include <dk/platform/canvas.h>

typedef enum dk_slot_state {
    DK_SLOT_EMPTY = 0,
    DK_SLOT_READY = 1,
    DK_SLOT_LOADING = 2,
    DK_SLOT_MISSING = 3
} dk_slot_state;

enum { DK_SLOT_WIDTH = 22, DK_SLOT_HEIGHT = 17 };

static inline void dk_slot_draw(const dk_canvas *c, const dk_glyph *icon, int32_t x, int32_t y,
                                uint32_t slot, dk_slot_state state)
{
    char text[4];
    uint32_t at = 0;
    int32_t total, left;
    if (!c || !c->glyph || !c->text || !c->text_width || !icon)
        return;
    if (slot > 99)
        slot = 99;
    if (state == DK_SLOT_READY || state == DK_SLOT_MISSING) {
        if (slot >= 10)
            text[at++] = (char)('0' + slot / 10);
        text[at++] = (char)('0' + slot % 10);
    } else if (state == DK_SLOT_LOADING) {
        text[at++] = '.';
        text[at++] = '.';
        text[at++] = '.';
    } else {
        text[at++] = '-';
    }
    text[at] = 0;
    total = (int32_t)icon->w + 2 + c->text_width(c, text);
    left = x + (DK_SLOT_WIDTH - total) / 2;
    if (left < x)
        left = x; /* wider than the box: starts at its left edge and runs out on the right */
    c->glyph(c, icon, 0, left, y + 4);
    if (state == DK_SLOT_MISSING && c->invert_rect)
        c->invert_rect(c, left, y + 4, left + (int32_t)icon->w - 1, y + 4 + (int32_t)icon->h - 1);
    c->text(c, left + (int32_t)icon->w + 2, y + 6, text);
}
#endif
