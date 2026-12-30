/**
 * @file dk/ui/metrics/check_list.h
 * These are the measurements of the check mark in a check list row.
 */
#ifndef DK_UI_METRICS_CHECK_LIST_H
#define DK_UI_METRICS_CHECK_LIST_H

enum {
    DK_CHECK_GLYPH_W = 4, /**< the width of the mark */
    DK_CHECK_GLYPH_H = 3, /**< the height of the mark */
    DK_CHECK_ROW_Y = 2,   /**< the top row of the mark, below the top row of the text */
    DK_CHECK_INDENT =
        5 /**< the columns that the text moves to the right to make room for the mark */
};

#endif
