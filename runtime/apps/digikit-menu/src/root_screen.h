/* root_screen.h: the DIGIKIT root as a pure drawing of a state: the stock settings pane with the logo at a fixed gap under its title (a digikit choice, Em 2026-12-17) and the rows in the settings
   bar. The view (pages_view.h) and the menu stories both call it. Hand-written. */
#ifndef ROOT_SCREEN_H
#define ROOT_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>

enum { ROOT_SCREEN_TEXT = 24 }; /* the bytes of a row's text */

typedef struct root_screen {
    const dk_glyph *logo; /* or NULL */
    /* writes the text of row `i`, NUL ended, into `out` (ROOT_SCREEN_TEXT bytes); asked only for the rows drawn */
    void (*row)(const void *ctx, uint32_t i, char *out);
    const void *ctx;
    uint32_t count;
    uint32_t cursor;
    uint32_t line; /* the first row under the dotted line, 0 for no line */
} root_screen;

/* Draws the screen on `c`, the whole screen; returns the rows its bar holds. */
uint32_t root_screen_draw(const dk_canvas *c, const root_screen *s);

#endif
