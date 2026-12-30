/**
 * @file dk/ui/metrics/font_boxes.h
 * These are the rows of each stock font above and below the baseline.
 */
#ifndef DK_UI_METRICS_FONT_BOXES_H
#define DK_UI_METRICS_FONT_BOXES_H

enum {
    DK_FONT_UI_ASCENT = 5,      /**< the rows of the small font from the baseline up */
    DK_FONT_UI_DESCENT = 1,     /**< the rows of the small font under the baseline */
    DK_FONT_NARROW_ASCENT = 5,  /**< the rows of the narrow font from the baseline up */
    DK_FONT_NARROW_DESCENT = 0, /**< the rows of the narrow font under the baseline */
    DK_FONT_LARGE_ASCENT = 13,  /**< the rows of the large font from the baseline up */
    DK_FONT_LARGE_DESCENT = 2   /**< the rows of the large font under the baseline */
};

#endif
