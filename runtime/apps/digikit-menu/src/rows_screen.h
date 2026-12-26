/* rows_screen.h: the one screen of the menu's read-only pages (INFO, ABOUT, HEALTH and MEMORY) as a pure drawing of a state: the title bar over rows, pulled one at a time, with a scroll bar when
   they do not all fit. A page of label and value columns has the labels in a column as wide as the widest, and wraps a note or a value by width; a page of gauges has a bar beside each share. A picture, when
   the page has one, stands in the width of a left panel, centred on the first ROWS_SCREEN_PICTURE_ROWS rows' box, so it stays in one place when the page scrolls. The views and the menu stories call it. Hand-written. */
#ifndef ROWS_SCREEN_H
#define ROWS_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>
#include "dkm_row.h"

/* The rows a picture is centred beside: ABOUT's five versions. */
enum { ROWS_SCREEN_PICTURE_ROWS = 5 };

typedef struct rows_screen {
    const char *title;
    const dk_glyph *picture; /* or NULL */
    uint32_t gauges;         /* 1: label, bar, value; 0: label and value columns */
    /* Returns the rows of the page; writes row `i` into `out` when there is one. */
    uint32_t (*row)(void *arg, uint32_t i, dkm_row *out);
    void *arg;
    uint32_t first; /* the first line in the window (the model's scroll position) */
} rows_screen;

/* The lines a frame has, after wrapping, and the lines its box holds: what the model's scroll view needs. */
typedef struct rows_screen_lines {
    uint32_t lines;
    uint32_t fit;
} rows_screen_lines;

/* Draws the page on `c`, the whole screen. */
rows_screen_lines rows_screen_draw(const dk_canvas *c, const rows_screen *s);

#endif
