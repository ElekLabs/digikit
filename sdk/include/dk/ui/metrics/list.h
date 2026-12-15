/* <dk/ui/metrics/list.h>: the measurements of one row of a list. The one source: the selection row component (<dk/ui/components/selection_row.h>) takes its styles from here and the
   list layout (<dk/ui/layout/list_rows.h>) cuts rows of the pitch a style names.
   The stock has two list styles (finding 203 sections 3 and 4 [V]; a verified change is a change of these numbers only): the compact popup lists (pitch 8, a 7 row
   full-width inverted highlight, the text 1 pixel from the bar's left) and the settings lists (5 visible rows, pitch 13, an 11 row bar). digikit's own list (pitch 11, the 11 row bar,
   the text 3 rows under the top, 3 pixels in from the left, 12 with a 9x9 icon at 1, 1; finding 188 section 3.1) matches neither and is the default. */
#ifndef DK_UI_METRICS_LIST_H
#define DK_UI_METRICS_LIST_H

enum {
    DK_SELECTION_ROW_HEIGHT = 11, /* digikit's list: the pitch of the rows, and the rows of the highlight */
    DK_SELECTION_TEXT_X = 3,      /* the text of a row without an icon */
    DK_SELECTION_TEXT_X_ICON = 12, /* the text of a row with an icon */
    DK_SELECTION_TEXT_Y = 3,      /* the top row of the text, from the top of the row */
    DK_SELECTION_ICON_SIZE = 9,   /* the icon slot of a row: a 9x9 glyph */
    DK_SELECTION_ICON_X = 1,      /* the icon's left column */
    DK_SELECTION_ICON_Y = 1,      /* the icon's top row */
    DK_LIST_COMPACT_PITCH = 8,    /* stock compact popup list (finding 203 section 3): pitch, highlight rows, text origin [V] (capitals one row inside the bar's top, the text box starts at the bar's top) */
    DK_LIST_COMPACT_BAR_H = 7,
    DK_LIST_COMPACT_TEXT_X = 1,
    DK_LIST_COMPACT_TEXT_Y = 0,
    DK_LIST_SETTINGS_PITCH = 13,  /* stock settings list (finding 203 section 4): pitch, bar rows, text origin, visible rows, rounded bar [V] (capitals 3 rows below the bar's top; the four corner pixels of the bar are not inverted) */
    DK_LIST_SETTINGS_BAR_H = 11,
    DK_LIST_SETTINGS_TEXT_X = 3,
    DK_LIST_SETTINGS_TEXT_Y = 2,
    DK_LIST_SETTINGS_VISIBLE = 5,
    DK_LIST_SETTINGS_BAR_W = 82,  /* the bar of a settings row: screen columns 39..120 (finding 203 section 4) */
    DK_LIST_SETTINGS_ROUND = 1,
    DK_LIST_SETTINGS_VALUE_X = 61 /* the value column of the settings list: the screen column 100 less the bar's left column 39 (finding 203 section 4) */
};

#endif
