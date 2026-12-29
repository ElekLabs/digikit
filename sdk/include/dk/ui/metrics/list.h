/**
 * @file dk/ui/metrics/list.h
 * These are the measurements of one row of a list, for the settings list and the one-line popup list.
 */
#ifndef DK_UI_METRICS_LIST_H
#define DK_UI_METRICS_LIST_H

enum {
    DK_SELECTION_TEXT_X_ICON = 12, /**< the left column of the text in a row with an icon */
    DK_SELECTION_ICON_SIZE = 9,    /**< the width and height of the icon */
    DK_SELECTION_ICON_X = 1,       /**< the left column of the icon */
    DK_SELECTION_ICON_Y = 1,       /**< the top row of the icon */
    DK_LIST_COMPACT_PITCH = 8,     /**< popup list: the rows from one row to the next */
    DK_LIST_COMPACT_BAR_H = 7,     /**< popup list: the height of the highlight */
    DK_LIST_COMPACT_TEXT_X = 1,    /**< popup list: the left column of the text */
    DK_LIST_COMPACT_TEXT_Y = 0,    /**< popup list: the top row of the text */
    DK_LIST_SETTINGS_PITCH = 13,   /**< settings list: the rows from one row to the next */
    DK_LIST_SETTINGS_BAR_H = 11,   /**< settings list: the height of the highlight */
    DK_LIST_SETTINGS_TEXT_X = 3,   /**< settings list: the left column of the text */
    DK_LIST_SETTINGS_TEXT_Y = 2,   /**< settings list: the top row of the text */
    DK_LIST_SETTINGS_VISIBLE = 5,  /**< settings list: the number of rows on the screen */
    DK_LIST_SETTINGS_BAR_W = 82,   /**< settings list: the width of the highlight */
    DK_LIST_SETTINGS_ROUND = 1,    /**< not 0: the four corner pixels of the highlight stay dark */
    DK_LIST_SETTINGS_VALUE_X = 61  /**< settings list: the left column of the value text in a row */
};

#endif
