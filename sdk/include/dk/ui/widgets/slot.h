/**
 * @file dk/ui/widgets/slot.h
 * The slot widget shows a sample slot: an icon and the slot number, or its state.
 *
 * Use it for a parameter that selects a sample. Give `dk_slot_draw` the box, the slot icon, the slot number and the state. You decide the state, and you clear the box before the call.
 */
#ifndef DK_UI_WIDGETS_SLOT_H
#define DK_UI_WIDGETS_SLOT_H
/* For maintainers: the stock cell is finding 188. The states are display rules only; they do not depend on the sample banks or parameter codes of the firmware. */
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/metrics/slot.h>

/** What a slot holds. */
typedef enum dk_slot_state {
    DK_SLOT_EMPTY = 0,   /**< no sample: shows "-" */
    DK_SLOT_READY = 1,   /**< a sample: shows the slot number */
    DK_SLOT_LOADING = 2, /**< a sample that loads: shows "..." */
    DK_SLOT_MISSING = 3  /**< a sample that is missing: shows the number, with the icon inverted */
} dk_slot_state;

/** The measurements of the slot widget. Get the stock values with `dk_slot_style_stock`, change the fields that you need, and give the struct to `dk_slot_draw`. */
typedef struct dk_slot_style {
    int32_t width;  /**< the width of the cell; the content stands in its centre */
    int32_t height; /**< the height of the cell */
    int32_t gap;    /**< the pixels between the icon and the number */
    int32_t icon_y; /**< the top row of the icon in the cell */
    int32_t text_y; /**< the top row of the number in the cell */
} dk_slot_style;

/**
 * Returns the style of the stock slot cell, 22x17 pixels.
 * @return the style
 */
static inline dk_slot_style dk_slot_style_stock(void)
{
    dk_slot_style s = {DK_SLOT_WIDTH, DK_SLOT_HEIGHT, DK_SLOT_GAP, DK_SLOT_ICON_Y, DK_SLOT_TEXT_Y};
    return s;
}

/**
 * Draws the slot cell in the box `box`. Content that is wider than the cell starts at the left edge of the cell.
 * @param box the box to draw in; NULL or a canvas without a `glyph`, `text` or `text_width` call draws nothing
 * @param place where the cell stands in the box
 * @param icon the slot icon, `&dk_glyph_play_slot`; NULL draws nothing
 * @param slot the slot number, shown for `DK_SLOT_READY` and `DK_SLOT_MISSING`; above 99 shows 99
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
        left = cell.x; /* wider than the cell: starts at its left edge */
    box->glyph(box, icon, 0, left, cell.y + style->icon_y);
    if (state == DK_SLOT_MISSING && box->invert_rect)
        box->invert_rect(box, left, cell.y + style->icon_y, left + (int32_t)icon->w - 1,
                         cell.y + style->icon_y + (int32_t)icon->h - 1);
    box->text(box, left + (int32_t)icon->w + style->gap, cell.y + style->text_y, text);
}
#endif
