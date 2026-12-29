/**
 * @file dk/ui/components/selection_row.h
 * A selection row is one row of a list, with an optional icon. The selected row is inverted.
 *
 * Use it to draw your own list: cut the list box into rows with `dk_layout_list_rows`, then draw each row. There are two styles: the settings list (the default) and the one-line popup list.
 *
 * Limits: the row does not shorten text. The right edge of the box cuts it.
 */
#ifndef DK_UI_COMPONENTS_SELECTION_ROW_H
#define DK_UI_COMPONENTS_SELECTION_ROW_H
/* For maintainers: the stock measurements are in <dk/ui/metrics/list.h> (finding 203 sections 3 and 4). `dk_column_row_draw` and `dk_side_panel_draw` take this style into the system package, so `size` stays first. */
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/list.h>

/** The smallest `size` that a `dk_selection_row_style` can have. It never changes. */
enum { DK_SELECTION_ROW_STYLE_SIZE_V1 = 40 };

/** The measurements of a selection row. Get the stock values with `dk_selection_row_style_stock` or `dk_selection_row_style_stock_compact`, and change the fields that you need. */
typedef struct dk_selection_row_style {
    uint32_t
        size; /**< the size of this struct in bytes; the two stock functions set it; do not change it */
    int32_t
        pitch; /**< the rows from one row of the list to the next; give it to `dk_layout_list_rows` */
    int32_t height;      /**< the rows of one row and of its highlight */
    int32_t text_x;      /**< the left column of the text in a row without an icon */
    int32_t text_x_icon; /**< the left column of the text in a row with an icon */
    int32_t text_y;      /**< the top row of the text */
    int32_t icon_x;      /**< the left column of the icon */
    int32_t icon_y;      /**< the top row of the icon */
    int32_t round;       /**< not 0: the four corner pixels of the highlight stay dark */
    int32_t
        value_x; /**< the left column of the value text of `dk_selection_row_draw_value`; 0 for a list without values */
} dk_selection_row_style;

/**
 * Returns the style of the stock settings list: rows 13 pixels apart and a highlight of 11 rows with dark corners. The value column is at column 61. A NULL style means this one.
 * The stock list has no icons; digikit puts an icon at column 1, row 1.
 * @return the style
 */
static inline dk_selection_row_style dk_selection_row_style_stock(void)
{
    dk_selection_row_style s = {(uint32_t)sizeof(dk_selection_row_style),
                                DK_LIST_SETTINGS_PITCH,
                                DK_LIST_SETTINGS_BAR_H,
                                DK_LIST_SETTINGS_TEXT_X,
                                DK_SELECTION_TEXT_X_ICON,
                                DK_LIST_SETTINGS_TEXT_Y,
                                DK_SELECTION_ICON_X,
                                DK_SELECTION_ICON_Y,
                                DK_LIST_SETTINGS_ROUND,
                                DK_LIST_SETTINGS_VALUE_X};
    return s;
}

/**
 * Returns the style of the stock popup list: rows 8 pixels apart, a highlight of 7 rows, and no value column.
 * @return the style
 */
static inline dk_selection_row_style dk_selection_row_style_stock_compact(void)
{
    dk_selection_row_style s = dk_selection_row_style_stock();
    s.pitch = DK_LIST_COMPACT_PITCH;
    s.height = DK_LIST_COMPACT_BAR_H;
    s.text_x = DK_LIST_COMPACT_TEXT_X;
    s.text_y = DK_LIST_COMPACT_TEXT_Y;
    s.round = 0;
    s.value_x = 0;
    return s;
}

/**
 * Draws one row in the box `c`, with a label and a value.
 * @param c the box of the row; the call draws nothing when `c` is NULL, is empty or has no `fill_rect`, `invert_rect` or `text` call
 * @param icon a 9x9 glyph, or NULL for none
 * @param text the label; NULL for none
 * @param value the value text, at `style->value_x`; it covers a label that runs into it. NULL for none. Not drawn when `value_x` is 0
 * @param selected not 0 for the selected row
 * @param style the measurements; NULL for the settings list style
 */
static inline void dk_selection_row_draw_value(const dk_canvas *c, const dk_glyph *icon,
                                               const char *text, const char *value, int selected,
                                               const dk_selection_row_style *style)
{
    dk_selection_row_style stock;
    int32_t at, right;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text || c->width < 1)
        return;
    if (!style) {
        stock = dk_selection_row_style_stock();
        style = &stock;
    }
    right = (int32_t)c->width - 1;
    at = style->text_x;
    c->fill_rect(c, 0, 0, right, style->height - 1, 0);
    if (icon && c->glyph) {
        c->glyph(c, icon, 0, style->icon_x, style->icon_y);
        at = style->text_x_icon;
    }
    if (text)
        c->text(c, at, style->text_y, text);
    if (value && style->value_x > 0 && style->value_x <= right) {
        /* the value column covers a label that runs into it (the stock cut is open, finding 203 section 4) */
        c->fill_rect(c, style->value_x - 1, 0, right, style->height - 1, 0);
        c->text(c, style->value_x, style->text_y, value);
    }
    if (selected) {
        c->invert_rect(c, 0, 0, right, style->height - 1);
        if (style->round && right >= 1 && style->height >= 2) {
            /* inverting a corner again puts it back: the bar skips its four corners */
            c->invert_rect(c, 0, 0, 0, 0);
            c->invert_rect(c, right, 0, right, 0);
            c->invert_rect(c, 0, style->height - 1, 0, style->height - 1);
            c->invert_rect(c, right, style->height - 1, right, style->height - 1);
        }
    }
}

/**
 * Draws one row in the box `c`, with a label only.
 * @param c the box of the row; the call draws nothing when `c` is NULL, is empty or has no `fill_rect`, `invert_rect` or `text` call
 * @param icon a 9x9 glyph, or NULL for none
 * @param text the text of the row; NULL for none
 * @param selected not 0 for the selected row
 * @param style the measurements; NULL for the settings list style
 */
static inline void dk_selection_row_draw(const dk_canvas *c, const dk_glyph *icon, const char *text,
                                         int selected, const dk_selection_row_style *style)
{
    dk_selection_row_draw_value(c, icon, text, 0, selected, style);
}
#endif
