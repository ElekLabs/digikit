/**
 * @file dk/ui/metrics/browser_list.h
 * These are the measurements of the preset browser list: one large selected item, with one-line rows above and below it.
 */
#ifndef DK_UI_METRICS_BROWSER_LIST_H
#define DK_UI_METRICS_BROWSER_LIST_H

enum {
    DK_BROWSER_BLOCK_Y = 13, /**< the top row of the selected item, below the title bar */
    DK_BROWSER_BLOCK_H = 20, /**< the height of the selected item */
    DK_BROWSER_BLOCK_X = 1,  /**< the left column of the selected item */
    DK_BROWSER_BLOCK_TEXT_X =
        2, /**< the left column of the texts in the selected item, and the right margin of its top line */
    DK_BROWSER_BLOCK_TOP_Y = 1,  /**< the top row of the top line in the selected item */
    DK_BROWSER_BLOCK_NAME_Y = 3, /**< the top row of the name in the selected item */
    DK_BROWSER_ROW_PITCH = 6,    /**< the rows from one row to the next */
    DK_BROWSER_ROW_X = 2,        /**< the left column of the text of a row */
    DK_BROWSER_ROW_GAP = 4,      /**< the columns between the slot number and the name */
    DK_BROWSER_TAG_GAP = 6,      /**< the columns between the name of a row and its tag */
    DK_BROWSER_BLOCK_TOP_GAP =
        3, /**< the least columns between the left and right text of the top line */
    DK_BROWSER_HEADER_GAP = 3, /**< the columns between a group header and its line */
    DK_BROWSER_HEADER_RULE_Y =
        3,                  /**< the row of the line of a group header, below the top of its text */
    DK_BROWSER_ABOVE_Y = 5, /**< the top row of the text of the row just above the selected item */
    DK_BROWSER_BELOW_Y = 34 /**< the top row of the text of the row just below the selected item */
};

#endif
