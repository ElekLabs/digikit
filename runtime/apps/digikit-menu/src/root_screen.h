/* root_screen.h: the DIGIKIT root as a pure drawing of a state: the stock settings pane with the logo centred beside the rows, under its title (a digikit choice, Em 2026-12-17) and the rows in the settings
   bar. The view (pages_view.h) and the menu stories both call it. Hand-written. */
#ifndef ROOT_SCREEN_H
#define ROOT_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>

typedef struct root_screen {
    const dk_glyph *logo; /* or NULL */
    const char *const *rows;
    uint32_t count;
    uint32_t cursor;
} root_screen;

/* Draws the screen on `c`, the whole screen; returns the rows its bar holds. */
uint32_t root_screen_draw(const dk_canvas *c, const root_screen *s);

#endif
