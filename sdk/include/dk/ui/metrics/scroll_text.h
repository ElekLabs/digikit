/* <dk/ui/metrics/scroll_text.h>: how the stock code scrolls a text (read from code, not seen on screen) that is wider than its box (finding 209). The selected row of the compact menus (the managers of kits, projects,
   sounds and samples) shows its text from a character offset that bounces: one character per step, a pause at each end. The one source: the scroll text component
   (<dk/ui/components/scroll_text.h>) reads it here.
   The step is 100 ms: the menu's tick is 1/30 s (33.3 ms, measured on DT2 as 132 M instructions a second, finding 209 section 2 [D]) and the scroll acts on every third tick. The pause is 8
   steps after the step of arrival, so a text stands 9 steps (0.9 s) at each end. */
#ifndef DK_UI_METRICS_SCROLL_TEXT_H
#define DK_UI_METRICS_SCROLL_TEXT_H

enum {
    DK_SCROLL_TEXT_STEP_MS =
        100, /* three menu ticks of 33.3 ms: one character, or one step of a pause (finding 209 section 2 [D]) */
    DK_SCROLL_TEXT_PAUSE_STEPS =
        8 /* steps counted after the step of arrival before the text turns (finding 209 section 2 [D]) */
};

#endif
