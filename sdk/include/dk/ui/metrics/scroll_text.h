/**
 * @file dk/ui/metrics/scroll_text.h
 * These are the times of a scrolling text.
 */
#ifndef DK_UI_METRICS_SCROLL_TEXT_H
#define DK_UI_METRICS_SCROLL_TEXT_H

enum {
    DK_SCROLL_TEXT_STEP_MS =
        100, /**< the milliseconds of one step: one character, or one step of a wait */
    DK_SCROLL_TEXT_PAUSE_STEPS =
        8 /**< the steps that the text waits at each end, after the step that reaches it */
};

#endif
