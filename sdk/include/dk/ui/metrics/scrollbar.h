/**
 * @file dk/ui/metrics/scrollbar.h
 * These are the measurements of the scroll bar of a list.
 */
#ifndef DK_UI_METRICS_SCROLLBAR_H
#define DK_UI_METRICS_SCROLLBAR_H

enum {
    DK_LIST_SCROLL_W = 5, /**< the width of the scroll bar of a menu */
    DK_LIST_SCROLL_W_NARROW =
        4, /**< the width of the narrow scroll bar of the sample, machine and mod destination lists */
    DK_LIST_SCROLL_GAP = 1,  /**< the clear columns between the list and the scroll bar */
    DK_LIST_SCROLL_MIN_H = 3 /**< the least height of a scroll bar; a shorter box draws nothing */
};

#endif
