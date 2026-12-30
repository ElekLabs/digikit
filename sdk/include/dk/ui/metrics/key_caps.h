/**
 * @file dk/ui/metrics/key_caps.h
 * These are the measurements of key caps.
 */
#ifndef DK_UI_METRICS_KEY_CAPS_H
#define DK_UI_METRICS_KEY_CAPS_H

enum {
    DK_KEY_CAPS_SMALL_H = 9,        /**< the rows of a small cap */
    DK_KEY_CAPS_SMALL_TEXT_Y = 1,   /**< the top row of the name in a small cap */
    DK_KEY_CAPS_SMALL_PAD = 3,      /**< the columns from the edge of a small cap to its name */
    DK_KEY_CAPS_SMALL_PLUS_GAP = 1, /**< the columns from a small cap to the plus sign after it */
    DK_KEY_CAPS_SMALL_JOIN = 7,     /**< the columns from one small cap to the next */
    DK_KEY_CAPS_LARGE_H = 22,       /**< the rows of the box of large caps */
    DK_KEY_CAPS_LARGE_Y = 3,        /**< the top row of a large cap in that box */
    DK_KEY_CAPS_LARGE_CAP_H = 19,   /**< the rows of a large cap */
    DK_KEY_CAPS_LARGE_PAD = 4,      /**< the columns from the edge of a large cap to its name */
    DK_KEY_CAPS_LARGE_JOIN = 9,     /**< the columns from one large cap to the next */
    DK_KEY_CAPS_LARGE_PLUS_X = 2,   /**< the columns from a large cap to the plus sign after it */
    DK_KEY_CAPS_LARGE_PLUS_Y = 6 /**< the top row of the plus sign below the top of a large cap */
};

#endif
