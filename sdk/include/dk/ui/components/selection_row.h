/* <dk/ui/components/selection_row.h>: one row of a list. It fills the width of the box it is given and `style->height` rows from its top: an optional 9x9 `icon`
   (NULL: none) and `text` in the small font, the selected row inverted as a whole (the stock selection bar). Text is not shortened: it runs to the box's right edge and is cut there.
   The box is a row of `dk_layout_list_rows` (<dk/ui/layout/list_rows.h>); one component, two styles, both stock: the settings list (the default, a NULL style) and the compact popup list. A NULL `icon`, or a canvas without `glyph`, draws a text-only row. */
#ifndef DK_UI_COMPONENTS_SELECTION_ROW_H
#define DK_UI_COMPONENTS_SELECTION_ROW_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/list.h>

/** The size of the first version of `dk_selection_row_style`: the least `size` a style may have. Never changes. */
enum { DK_SELECTION_ROW_STYLE_SIZE_V1 = 40 };

/** The measurements of a selection row, with the two stock styles as functions below. Plain data: copy the stock value, change a field, pass it. It crosses into the system package (`dk_column_row_draw`, `dk_side_panel_draw`), so `size` comes first (the growth rule is on `dk_param_row_style`). */
typedef struct dk_selection_row_style {
    uint32_t size; /**< bytes of this struct, written by the stock constructors */
    int32_t
        pitch; /**< rows from one row of a list to the next; the layout cuts the boxes (`dk_layout_list_rows`) */
    int32_t height;      /**< rows of the row and of its highlight */
    int32_t text_x;      /**< the text's left column in a row without an icon */
    int32_t text_x_icon; /**< the text's left column in a row with an icon */
    int32_t text_y;      /**< the text's top row */
    int32_t icon_x;      /**< the icon's left column */
    int32_t icon_y;      /**< the icon's top row */
    int32_t
        round; /**< nonzero: the four corner pixels of the highlight stay dark (the stock settings list's bar) */
    int32_t
        value_x; /**< the left column of the value text of `dk_selection_row_draw_value`; 0 for a list without a value column */
} dk_selection_row_style;

/**
 * The stock settings list style, the default (a NULL style): pitch 13, an 11 row bar with the four corner pixels skipped, the capitals 3 rows below the bar's top, the label at the bar's left and the value column at 61 (finding 203 section 4 [V], <dk/ui/metrics/list.h>). A 9x9 icon sits at 1, 1 with the text after it (digikit's own place; the stock settings list has none).
 * @return the measurements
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
 * The stock compact popup list style: pitch 8, a 7 row bar, plain (not rounded), the text at the bar's left, no value column (finding 203 section 3 [V], <dk/ui/metrics/list.h>). The icon keeps digikit's place.
 * @return the measurements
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
 * Draws one row of a list in `c`, which is its box, with a value column.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param icon a 9x9 glyph of the module's set, or NULL for none
 * @param text the row's text (the label); NULL for none
 * @param value the text of the value column at `style->value_x` (drawn only when that is not 0); NULL for none
 * @param selected nonzero for the highlighted row
 * @param style the measurements; NULL for the stock (settings list) style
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
 * Draws one row of a list in `c`, which is its box, without a value column.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param icon a 9x9 glyph of the module's set, or NULL for none
 * @param text the row's text; NULL for none
 * @param selected nonzero for the highlighted row
 * @param style the measurements; NULL for the stock (settings list) style
 */
static inline void dk_selection_row_draw(const dk_canvas *c, const dk_glyph *icon, const char *text,
                                         int selected, const dk_selection_row_style *style)
{
    dk_selection_row_draw_value(c, icon, text, 0, selected, style);
}
#endif
