/**
 * @file dk/ui/metrics/empty_page.h
 * These are the measurements of an empty page.
 */
#ifndef DK_UI_METRICS_EMPTY_PAGE_H
#define DK_UI_METRICS_EMPTY_PAGE_H

enum {
    DK_EMPTY_PAGE_WORDS_Y = 22, /**< the top row of the words without a picture */
    DK_EMPTY_PAGE_PICTURE_WORDS_Y =
        30, /**< the top row of the words below a picture; the picture is in the middle of the rows above */
    DK_EMPTY_PAGE_HINT_Y = 54, /**< the top row of the hint line */
    DK_EMPTY_PAGE_HINT_H = 7,  /**< the rows of the hint line: the height of the arrow */
    DK_EMPTY_PAGE_ARROW_X =
        47, /**< the left column of the arrow, which centres a short word such as LEARN */
    DK_EMPTY_PAGE_ARROW_W = 4,  /**< the width of the arrow */
    DK_EMPTY_PAGE_ARROW_GAP = 4 /**< the columns between the arrow and the word */
};

#endif
