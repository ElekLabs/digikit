/**
 * @file dk/ui/metrics/search_bar.h
 * These are the measurements of the search bar at the bottom of a list.
 */
#ifndef DK_UI_METRICS_SEARCH_BAR_H
#define DK_UI_METRICS_SEARCH_BAR_H

enum {
    DK_SEARCH_BAR_H = 9,          /**< the height of the bar */
    DK_SEARCH_BAR_RULE_Y = 1,     /**< the row of the line in the bar */
    DK_SEARCH_BAR_TEXT_X = 0,     /**< the left column of the text */
    DK_SEARCH_BAR_TEXT_Y = 3,     /**< the top row of the text in the bar */
    DK_SEARCH_BAR_MAX_CHARS = 12, /**< the most characters of a search text that show */
    DK_FILTER_BAR_MAX_CHARS = 16  /**< the most characters of a filter value that show */
};

#endif
