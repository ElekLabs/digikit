/* <dk/ui/metrics/side_panel.h>: the measurements of the stock side panels (finding 207 section 1 [V], MenuWithPopoutSideBarsView; one geometry on every device). Screen rows count from the top.
   A panel is drawn over the list, which is covered and not shifted; it clears its columns over the full height and shows no title. A panel's items are compact list rows (<dk/ui/metrics/list.h>).
   The columns are of a 128 pixel screen: a left panel is columns 0..43, a right panel 67..127. The columns past a panel's inner edge are clear, the separator is the second of them (45 on the
   left, 65 on the right), and the tab, the mark that a panel exists, is a 1 pixel apex on a 3 pixel base in a 2 x 5 notch. The one source: the side panel component
   (<dk/ui/components/side_panel.h>) reads it here. */
#ifndef DK_UI_METRICS_SIDE_PANEL_H
#define DK_UI_METRICS_SIDE_PANEL_H

enum {
    DK_PANEL_LEFT_W = 44,  /* the left panel: columns 0..43 (finding 207 section 1 [V]) */
    DK_PANEL_RIGHT_W = 61, /* the right panel: columns 67..127 */
    DK_PANEL_H = 64,       /* full screen height, no title bar */
    DK_PANEL_ROWS = 8,     /* rows of items: pitch 8 (the compact list), no title */
    DK_PANEL_GAP =
        4, /* clear columns past the panel's inner edge: 44..47 on the left, 63..66 on the right */
    DK_PANEL_SEP =
        1, /* the separator is the second of them (column 45; right: 65); the others are clear */
    DK_PANEL_TEXT_TRIM =
        2, /* the text's room is the row's width less this (36 of 38 with a scrollbar, 42 of 44 without; -5 more with checks) */
    DK_PANEL_TAB_CLEAR_ROWS =
        5, /* the tab's notch: 2 columns cleared over 5 rows, centred in the box height (rows 29..33 of 64) */
    DK_PANEL_TAB_BASE_ROW = 1, /* the base: 3 pixels, from this row of the notch */
    DK_PANEL_TAB_BASE_ROWS = 3,
    DK_PANEL_TAB_APEX_ROW = 2, /* the apex: 1 pixel on the notch's middle row */
    DK_PANEL_MAIN_X_WITH_LEFT =
        2, /* where the list under the panels sits (for the layout of a screen that has them): x 2 with a left panel */
    DK_PANEL_MAIN_X1_WITH_RIGHT = 125 /* and ends at column 125 with a right panel */
};

#endif
