/* morph_screen: draws the page of MORPH: A and B with their knobs, the bar, the position and what a key does. The view and the stories use it. */
#ifndef DK_SNAPSHOTS_MORPH_SCREEN_H
#define DK_SNAPSHOTS_MORPH_SCREEN_H
#include <dk/ui/ui.h>

typedef struct morph_screen {
    uint8_t a, b; /* 0 for not set */
    uint8_t knobs_a, knobs_b;
    int32_t position; /* 0 to 127, -1 while MORPH is off */
    const char *value, *hint;
} morph_screen;

void morph_screen_draw(const dk_canvas *canvas, const morph_screen *screen);

#endif
