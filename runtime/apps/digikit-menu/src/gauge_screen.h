/* gauge_screen.h: HEALTH and MEMORY as one pure drawing of a state: the title bar over rows of label, bar and value (the bar only where the figure is a share of a limit), with a scroll bar when
   they do not all fit. The view (pages_view.h) and the menu stories both call it. Hand-written. */
#ifndef GAUGE_SCREEN_H
#define GAUGE_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>
#include "dkm_pages.h"

typedef struct gauge_screen {
    const char *title;
    const dkm_gauge *rows;
    uint32_t count;
    uint32_t first; /* the first row in the window */
} gauge_screen;

/* Draws the page on `c`, the whole screen; returns the rows its box holds. */
uint32_t gauge_screen_draw(const dk_canvas *c, const gauge_screen *s);

#endif
