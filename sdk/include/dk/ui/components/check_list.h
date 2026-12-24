/**
 * @file dk/ui/components/check_list.h
 * A check list row is a selection row with a check mark before the text.
 *
 * Use it for a list where the user switches items on and off. Cut the list box with `dk_layout_list_rows`, then give each row to `dk_check_list_draw` with its checked state. A row with no mark keeps the same indent.
 */
#ifndef DK_UI_COMPONENTS_CHECK_LIST_H
#define DK_UI_COMPONENTS_CHECK_LIST_H
/* For maintainers: the stock compact check list is finding 207 section 2; the mark is the character 0x1b of the stock UI font. */
#include <dk/design/glyph.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/metrics/check_list.h>

/**
 * Returns the check mark of the stock firmware as a 4x3 glyph.
 * @return the glyph; it is static and never changes
 */
static inline const dk_glyph *dk_check_list_mark(void)
{
    static const uint32_t columns[DK_CHECK_GLYPH_W] = {0x40000000u, 0x20000000u, 0x40000000u,
                                                       0x80000000u};
    static const dk_glyph mark = {DK_CHECK_GLYPH_W,
                                  DK_CHECK_GLYPH_H,
                                  DK_GLYPH_KIND_STATIC,
                                  DK_GLYPH_RANGE_NONE,
                                  1,
                                  0,
                                  0,
                                  0,
                                  columns,
                                  0,
                                  0};
    return &mark;
}

/** The measurements of a check list. Make it with `dk_check_list_style_of` or `dk_check_list_style_stock`. */
typedef struct dk_check_list_style {
    dk_selection_row_style row; /**< the style of the row */
    int32_t mark_x;             /**< the column of the mark in the row */
    int32_t mark_y;             /**< the top row of the mark in the row */
    int32_t text_x;             /**< the column of the text, in checked and unchecked rows */
} dk_check_list_style;

/**
 * Returns a check list style for a list with the row style `row`: the mark is at the text column of the row. The text is 5 columns to the right.
 * @param row the style of the rows; not NULL
 * @return the style
 */
static inline dk_check_list_style dk_check_list_style_of(const dk_selection_row_style *row)
{
    dk_check_list_style s;
    s.row = *row;
    s.mark_x = row->text_x;
    s.mark_y = row->text_y + DK_CHECK_ROW_Y;
    s.text_x = row->text_x + DK_CHECK_INDENT;
    return s;
}

/**
 * Returns the style of the stock check list: the one-line popup list with check marks.
 * @return the style
 */
static inline dk_check_list_style dk_check_list_style_stock(void)
{
    dk_selection_row_style row = dk_selection_row_style_stock_compact();
    return dk_check_list_style_of(&row);
}

/**
 * Draws one row of a check list in the box `c`.
 * @param c the box of the row; the call draws nothing when `c` is NULL, is empty or has no `fill_rect`, `invert_rect` or `text` call. Without a `glyph` call there is no mark
 * @param checked not 0 draws the mark
 * @param text the text of the row; NULL for none
 * @param selected not 0 for the selected row
 * @param style the style; NULL for the stock style
 */
static inline void dk_check_list_draw(const dk_canvas *c, int checked, const char *text,
                                      int selected, const dk_check_list_style *style)
{
    const dk_check_list_style stock = dk_check_list_style_stock();
    const dk_check_list_style *k = style ? style : &stock;
    dk_selection_row_style s = k->row;
    s.icon_x = k->mark_x;
    s.icon_y = k->mark_y;
    s.text_x_icon = k->text_x;
    s.text_x = k->text_x; /* a row without the mark keeps the indent */
    dk_selection_row_draw(c, checked ? dk_check_list_mark() : 0, text, selected, &s);
}
#endif
