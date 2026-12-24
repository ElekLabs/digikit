/* about_screen.h: the ABOUT page as a pure drawing of a state: the title bar, the logo in the width of a left panel and, at its right, what is wrong (wrapped by width) over label and value rows,
   with a scroll bar when they do not all fit. The view (pages_view.h) and the menu stories both call it. Hand-written. */
#ifndef ABOUT_SCREEN_H
#define ABOUT_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>

typedef struct about_screen {
    const dk_glyph *logo;        /* or NULL */
    const char *const *problems; /* `problem_count` texts */
    uint32_t problem_count;
    const char *const *labels; /* `count` texts */
    const char *const *values;
    uint32_t count;
    uint32_t first; /* the first line in the window (the model's scroll position) */
} about_screen;

/* The lines a frame has, after wrapping, and the lines its box holds: what the model's scroll view needs. */
typedef struct about_screen_lines {
    uint32_t lines;
    uint32_t fit;
} about_screen_lines;

/* Draws the page on `c`, the whole screen. */
about_screen_lines about_screen_draw(const dk_canvas *c, const about_screen *s);

#endif
