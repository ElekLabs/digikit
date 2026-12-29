/**
 * @file dk/ui/metrics/detail_list.h
 * These are the measurements of the detail list and of its opened row.
 */
#ifndef DK_UI_METRICS_DETAIL_LIST_H
#define DK_UI_METRICS_DETAIL_LIST_H

enum {
    DK_DETAIL_BLOCK_X = 1,        /**< the left column of the opened row */
    DK_DETAIL_BLOCK_Y = 8,        /**< the top row of the opened row, below the heading */
    DK_DETAIL_BLOCK_W = 121,      /**< the width of the opened row */
    DK_DETAIL_BLOCK_H = 24,       /**< the rows of an opened row without a state line */
    DK_DETAIL_BLOCK_STATE_H = 33, /**< the rows of an opened row with a state line */
    DK_DETAIL_BLOCK_TEXT_X = 3,   /**< the margin of the texts at each side of the opened row */
    DK_DETAIL_BLOCK_TOP_Y = 2,    /**< the top row of the top line in the opened row */
    DK_DETAIL_BLOCK_NAME_Y = 6,   /**< the top row of the name in the opened row */
    DK_DETAIL_BLOCK_NAME_H = 15,  /**< the rows of the name in the opened row */
    DK_DETAIL_BLOCK_STATE_Y = 24, /**< the top row of the state line in the opened row */
    DK_DETAIL_SIGNAL_GAP = 4,     /**< the columns from the left corner to the signal square */
    DK_DETAIL_SIGNAL_SIZE = 3,    /**< the side of the signal square */
    DK_DETAIL_ROW_X = 4,          /**< the left column of the name of a closed row */
    DK_DETAIL_ROW_RIGHT = 121,    /**< the column after the value of a closed row */
    DK_DETAIL_ROW_PITCH = 10,     /**< the rows from one closed row to the next */
    DK_DETAIL_ROW_GAP = 3,        /**< the rows from the opened row to the first closed row */
    DK_DETAIL_ROW_LAST_Y = 55,    /**< the lowest top row of a closed row */
    DK_DETAIL_VALUE_GAP = 6,      /**< the least columns between a name and its value */
    DK_DETAIL_ALERT_X = 7,        /**< the columns from the alert mark to the value */
    DK_DETAIL_GROUP_X = 2,        /**< the left column of a group heading */
    DK_DETAIL_GROUP_GAP = 2,      /**< the rows above a group heading */
    DK_DETAIL_ONLY_GAP = 5,       /**< the columns after the word ONLY */
    DK_DETAIL_SCROLL_X = 125,     /**< the left column of the scroll bar */
    DK_DETAIL_SCROLL_W = 3,       /**< the width of the scroll bar */
    DK_DETAIL_SCROLL_H = 54,      /**< the rows of the scroll bar */
    DK_DETAIL_NAMES_TITLE_Y = 1,  /**< the top row of the group name of the names column */
    DK_DETAIL_NAMES_Y = 12,       /**< the top row of the first name of the names column */
    DK_DETAIL_NAMES_H = 7,        /**< the rows of one line of the names column */
    DK_DETAIL_HINT_CLEAR_Y = 43,  /**< the first row that the hint of the list clears */
    DK_DETAIL_HINT_Y = 52         /**< the top row of the hint of the list */
};

#endif
