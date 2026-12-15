/* <dk/ui/metrics/check_list.h>: the check mark of a stock check list (finding 207 section 2 [V], compact paint; the same on every device). The mark is the character 0x1b of the stock UI
   font: 4 columns, `10 20 10 08`, three rows at rows 2..4 of a compact row (7 row bar) whose text starts on its top row. It sits at the text's left column, then a blank column, and the text moves
   5 columns right; an unchecked row draws no mark but keeps the indent (the list reserves it, not the item). The one source: the check list component (<dk/ui/components/check_list.h>) reads it. */
#ifndef DK_UI_METRICS_CHECK_LIST_H
#define DK_UI_METRICS_CHECK_LIST_H

enum {
    DK_CHECK_GLYPH_W = 4, /* the mark's columns */
    DK_CHECK_GLYPH_H = 3, /* the mark's rows */
    DK_CHECK_ROW_Y = 2,   /* the mark's top row below the text's top row (rows 2..4 of the bar) */
    DK_CHECK_INDENT =
        5 /* the text's move right: the mark's 4 columns and one blank (x0 + 1 -> x0 + 6) */
};

#endif
