/* <dk/ui/metrics/search_bar.h>: the stock search bar at the bottom of a list (finding 207 section 3 [V]; SoundManager and KitManager; the stock has no search bar on the third device): the bottom 9 rows (55..63) of the
   list box, cleared, with a 1 pixel rule on the second (row 56), `SEARCH: "%.12s"` at the left edge and `FN+NO: CLEAR` ending at the right edge, in the header font (the UI font's box; only
   its space is 1 pixel narrow), not inverted. Its capitals sit on rows 59..63, so the text box starts 3 rows below the bar's top (finding 203 section 1 for the box). The bar covers the last list row.
   The filter value is digikit's own (the stock has no filter indicator: finding 207 section 3): the same bar with `FILTER: ` and the value, its numbers below are digikit choices. The one source: the search bar
   component (<dk/ui/components/search_bar.h>) reads it here. */
#ifndef DK_UI_METRICS_SEARCH_BAR_H
#define DK_UI_METRICS_SEARCH_BAR_H

enum {
    DK_SEARCH_BAR_H =
        9, /* rows of the bar: 55..63 of a 64 row list box (finding 207 section 3 [V]) */
    DK_SEARCH_BAR_RULE_Y = 1,     /* the rule: the bar's second row (row 56) */
    DK_SEARCH_BAR_TEXT_X = 0,     /* the text's left column */
    DK_SEARCH_BAR_TEXT_Y = 3,     /* the text box's top row in the bar (capitals on rows 59..63) */
    DK_SEARCH_BAR_MAX_CHARS = 12, /* `%.12s`: the search string is cut at 12 characters */
    DK_FILTER_BAR_MAX_CHARS = 16  /* digikit's filter value: cut at 16 characters (not stock) */
};

#endif
