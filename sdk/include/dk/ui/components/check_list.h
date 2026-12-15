/* <dk/ui/components/check_list.h>: one row of a check list, as the stock compact list draws it (finding 207 section 2 [V]). It is a selection row (<dk/ui/components/selection_row.h>) with the
   stock check mark before the text: the mark (4 x 3, the character 0x1b of the UI font, <dk/ui/metrics/check_list.h>) at the row's text column, the text 5 columns right of it; an unchecked row
   draws no mark and keeps the indent. The selected row is inverted whole after the mark, so a checked selected row shows a dark mark on the lit bar. The row styles are the selection row's: the stock
   compact style by default (the only stock check list is a compact list) and the settings style by passing it. A canvas without `glyph` draws the indent without the mark. The box is a row of
   `dk_layout_list_rows`. */
#ifndef DK_UI_COMPONENTS_CHECK_LIST_H
#define DK_UI_COMPONENTS_CHECK_LIST_H
#include <dk/design/glyph.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/metrics/check_list.h>

/**
 * The stock check mark as a glyph: the columns `10 20 10 08` of the UI font's character 0x1b, 4 x 3.
 * @return the glyph, static and constant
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

/**
 * Draws one row of a check list in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param checked nonzero draws the mark; 0 keeps the indent without it
 * @param text the row's text; NULL for none
 * @param selected nonzero for the highlighted row
 * @param style the selection row's measurements; NULL for the stock compact style
 */
static inline void dk_check_list_draw(const dk_canvas *c, int checked, const char *text,
                                      int selected, const dk_selection_row_style *style)
{
    dk_selection_row_style s = style ? *style : dk_selection_row_style_stock_compact();
    s.icon_x = s.text_x;
    s.icon_y = s.text_y + DK_CHECK_ROW_Y;
    s.text_x_icon = s.text_x + DK_CHECK_INDENT;
    if (!checked)
        s.text_x += DK_CHECK_INDENT;
    dk_selection_row_draw(c, checked ? dk_check_list_mark() : 0, text, selected, &s);
}
#endif
