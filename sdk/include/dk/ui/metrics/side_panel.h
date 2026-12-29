/**
 * @file dk/ui/metrics/side_panel.h
 * These are the measurements of the side panels on a screen 128 columns wide.
 */
#ifndef DK_UI_METRICS_SIDE_PANEL_H
#define DK_UI_METRICS_SIDE_PANEL_H

enum {
    DK_PANEL_LEFT_W = 44,  /**< the width of the left panel */
    DK_PANEL_RIGHT_W = 61, /**< the width of the right panel */
    DK_PANEL_GAP = 4,      /**< the clear columns at the inner edge of a panel */
    DK_PANEL_SEP =
        1, /**< which of the clear columns has the line; 0 is the column next to the panel */
    DK_PANEL_TEXT_TRIM =
        2, /**< the text of an item is cut to the width of the row less this value */
    DK_PANEL_TAB_CLEAR_ROWS = 5,  /**< the height of the gap in the edge line for the tab */
    DK_PANEL_TAB_BASE_ROW = 1,    /**< the first row of the base of the tab, in the gap */
    DK_PANEL_TAB_BASE_ROWS = 3,   /**< the height of the base of the tab */
    DK_PANEL_TAB_APEX_ROW = 2,    /**< the row of the tip of the tab, in the gap */
    DK_PANEL_MAIN_X_WITH_LEFT = 2 /**< the left column of the list on a screen with a left panel */
};

#endif
