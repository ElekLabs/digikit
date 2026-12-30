/**
 * @file dk/ui/metrics/settings_pane.h
 * These are the measurements of the settings pane, the left part of a settings screen.
 */
#ifndef DK_UI_METRICS_SETTINGS_PANE_H
#define DK_UI_METRICS_SETTINGS_PANE_H

enum {
    DK_SETTINGS_PANE_W = 39,     /**< the width of the pane; the list rows start at this column */
    DK_SETTINGS_PANE_TEXT_X = 3, /**< the left column of the title */
    DK_SETTINGS_PANE_TEXT_Y = 2, /**< the top row of the title */
    DK_SETTINGS_PANE_TEXT_ROWS = 7,  /**< the rows that are cleared for the title */
    DK_SETTINGS_PANE_RULE_Y = 11,    /**< the row of the line under the title */
    DK_SETTINGS_PANE_RULE_X = 3,     /**< the left column of the line */
    DK_SETTINGS_PANE_RULE_W = 34,    /**< the width of the line */
    DK_SETTINGS_PANE_ICON_X = 1,     /**< the left column of the icon */
    DK_SETTINGS_PANE_ICON_BOTTOM = 1 /**< the empty rows under the icon */
};

#endif
