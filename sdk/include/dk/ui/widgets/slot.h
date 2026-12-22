/* <dk/ui/widgets/slot.h>: a sample slot readout (the SMP cell). It draws the slot icon (`play/slot`, 9x9) and the slot number in the small font.
   Both are centred in a 22x17 cell (<dk/ui/metrics/slot.h>). `place` puts the cell in the box.
   `state` shows what the slot holds:
   - READY: the number (0..99; a larger value becomes 99).
   - EMPTY: "-".
   - LOADING: "...".
   - MISSING: the number, with the icon inverted.
   These are display rules only. They do not depend on the sample banks or the parameter codes of the firmware.
   Content that is wider than the cell starts at the left edge of the cell.
   The widget does not clear the background. The caller clears the box. */
#ifndef DK_UI_WIDGETS_SLOT_H
#define DK_UI_WIDGETS_SLOT_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/metrics/slot.h>

/** What a slot holds. */
typedef enum dk_slot_state {
    DK_SLOT_EMPTY = 0,   /**< no sample: shows "-" */
    DK_SLOT_READY = 1,   /**< a sample: shows the slot number */
    DK_SLOT_LOADING = 2, /**< a sample is loading: shows "..." */
    DK_SLOT_MISSING = 3  /**< the sample is gone: shows the number with the icon inverted */
} dk_slot_state;

/** The measurements inside a slot cell. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_slot_style {
    int32_t width;  /**< the cell's width: the content is centred in it */
    int32_t height; /**< the cell's height */
    int32_t gap;    /**< between the icon and the number */
    int32_t icon_y; /**< the icon's top row in the cell */
    int32_t text_y; /**< the number's top row in the cell */
} dk_slot_style;

/**
 * The stock style, from <dk/ui/metrics/slot.h>.
 * @return the stock measurements
 */
static inline dk_slot_style dk_slot_style_stock(void)
{
    dk_slot_style s = {DK_SLOT_WIDTH, DK_SLOT_HEIGHT, DK_SLOT_GAP, DK_SLOT_ICON_Y, DK_SLOT_TEXT_Y};
    return s;
}

/**
 * Draws the slot cell in `box`. Draws nothing when `box` lacks a needed call or `icon` is NULL.
 * @param box the box to draw in
 * @param place where the cell sits in the box
 * @param icon the slot icon (`&dk_glyph_play_slot`); NULL draws nothing
 * @param slot the slot number; READY and MISSING show it, larger than 99 shows as 99
 * @param state what the slot holds
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_slot_draw(const dk_canvas *box, dk_place place, const dk_glyph *icon,
                                uint32_t slot, dk_slot_state state, const dk_slot_style *style)
{
    dk_slot_style stock;
    dk_sub_canvas cell;
    char text[4];
    uint32_t at = 0;
    int32_t total, left;
    if (!box || !box->glyph || !box->text || !box->text_width || !icon)
        return;
    if (!style) {
        stock = dk_slot_style_stock();
        style = &stock;
    }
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
    cell = dk_layout_place_at(box, style->width, style->height, place);
    total = (int32_t)icon->w + style->gap + box->text_width(box, text);
    left = cell.x + (style->width - total) / 2;
    if (left < cell.x)
        left = cell.x; /* wider than the cell: starts at its left edge and runs out on the right */
    box->glyph(box, icon, 0, left, cell.y + style->icon_y);
    if (state == DK_SLOT_MISSING && box->invert_rect)
        box->invert_rect(box, left, cell.y + style->icon_y, left + (int32_t)icon->w - 1,
                         cell.y + style->icon_y + (int32_t)icon->h - 1);
    box->text(box, left + (int32_t)icon->w + style->gap, cell.y + style->text_y, text);
}
#endif
