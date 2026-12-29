/**
 * @file dk/ui/metrics/page_dots.h
 * These are the measurements of the page dots.
 */
#ifndef DK_UI_METRICS_PAGE_DOTS_H
#define DK_UI_METRICS_PAGE_DOTS_H

enum {
    DK_PAGE_DOTS_PITCH = 7, /**< the rows from one dot to the next */
    DK_PAGE_DOTS_WIDTH =
        3, /**< the width of the column and the side of the square of the current page */
    DK_PAGE_DOTS_STEP_PITCH = 6, /**< the columns from one step square to the next */
    DK_PAGE_DOTS_STEP_SIDE = 4   /**< the side of a step square */
};

#endif
