/**
 * @file dk/ui/metrics/strips.h
 * These are the measurements of the title strip and the hint strip of a screen.
 */
#ifndef DK_UI_METRICS_STRIPS_H
#define DK_UI_METRICS_STRIPS_H

enum {
    DK_STRIP_TITLE_BAR_H = 7,   /**< the rows of the title bar */
    DK_STRIP_TITLE_H = 8,       /**< the rows of the title strip: the bar and one empty row */
    DK_STRIP_HINT_H = 8,        /**< the rows of the hint strip */
    DK_STRIP_TITLE_CENTRED = 1, /**< not 0: the title stands in the centre */
    DK_STRIP_TITLE_TEXT_X =
        2, /**< the left column of the title; for a centred title, the smallest left column */
    DK_STRIP_TITLE_TEXT_Y = 0, /**< the top row of the title */
    DK_STRIP_TITLE_ROUND = 1,  /**< not 0: the four corner pixels of the title bar stay dark */
    DK_STRIP_TITLE_SHORTEN_PX = 120, /**< a title wider than this many pixels is shortened */
    DK_STRIP_HINT_TEXT_Y = 1,        /**< the top row of the hint text in the strip */
    DK_STRIP_HINT_RULE_STEP = 2,     /**< the columns from one dot of the line to the next */
    DK_STRIP_PLAIN_H = 7,            /**< the rows of a plain title bar */
    DK_STRIP_PLAIN_TEXT_Y = 1,       /**< the top row of the words of a plain title bar */
    DK_STRIP_PLAIN_ICON_Y = 1,       /**< the top row of its icon */
    DK_STRIP_PLAIN_ICON_GAP = 2,     /**< the columns between its icon and its words */
    DK_STRIP_PLAIN_TRAILING_Y = 2,   /**< the top row of its trailing box */
    DK_STRIP_PLAIN_TRAILING_END = 1, /**< the columns right of its trailing box */
    DK_STRIP_PLAIN_TRAILING_GAP =
        3,                         /**< the least columns between its words and its trailing box */
    DK_STRIP_OVER_PAGE_H = 11,     /**< the rows of a plain title bar over a stock page */
    DK_STRIP_OVER_PAGE_TEXT_Y = 2, /**< the top row of its words */
    DK_STRIP_OVER_PAGE_TRAILING_Y = 3, /**< the top row of its trailing box */
    DK_STRIP_OVER_PAGE_RULE_STEP = 3   /**< the columns from one dot of its line to the next */
};

#endif
