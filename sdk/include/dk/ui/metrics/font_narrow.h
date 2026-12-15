/* <dk/ui/metrics/font_narrow.h>: the place of the stock narrow font (5 rows high), besides the UI font (6 rows, <dk/ui/metrics/font_metrics.h>) and the large font (15 rows). Each font has a
   bearing: the rows below the text's y that the letters hang. The font data comes later (the stock geometry study); this header holds the one number known so far. */
#ifndef DK_UI_METRICS_FONT_NARROW_H
#define DK_UI_METRICS_FONT_NARROW_H

enum {
    DK_FONT_NARROW_ROWS = 5 /* the height of the narrow font */
};

#endif
