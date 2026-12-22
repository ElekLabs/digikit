/* info_screen.h: the INFO page of a module as a pure drawing of a state: the title bar over rows of label and value (the `row_columns` layout and `column_row` component: the labels in a column as wide as the widest,
   the value in the rest, cut by whole characters) and a scroll bar when the rows do not all fit. The view (browser_view.h) fills an `info_screen` from the model and calls `info_screen_draw`; the menu stories
   include info_screen.c and call the same functions with fixture state, so the page is composed once. Hand-written. */
#ifndef INFO_SCREEN_H
#define INFO_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>

/* What the page shows. Nothing is owned here: the caller keeps every pointer valid for the call. */
typedef struct info_screen {
    const char *title;         /* the module's name */
    const char *const *labels; /* `count` texts */
    const char *const *values; /* `count` texts */
    uint32_t count;            /* the rows in all */
    uint32_t first;            /* the first row in the window (the model's scroll position) */
} info_screen;

/* The rows the page shows at once on `c` (the whole screen): the one number the model's scroll view needs. */
uint32_t info_screen_fit(const dk_canvas *c);

/* Draws the page on `c`, the whole screen. */
void info_screen_draw(const dk_canvas *c, const info_screen *s);

/* The rows alone, from `first`, in `area`: as many as the area holds, with the scroll bar at its right edge when the rest do not fit (also the ABOUT page's rows). */
void info_rows_draw(const dk_canvas *area, const char *const *labels, const char *const *values,
                    uint32_t first, uint32_t count);

#endif
