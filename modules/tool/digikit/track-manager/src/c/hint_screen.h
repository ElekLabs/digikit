/* hint_screen: the track name hint: one line at the foot of the screen, over what is there. It only draws; hint_view.h fills the view. */
#ifndef HINT_SCREEN_H
#define HINT_SCREEN_H
#include <stdint.h>
#include <dk/platform/canvas.h>

/* What the hint shows. Plain data: the caller fills it on every draw. */
typedef struct hint_screen {
    uint32_t track;   /* from 0 */
    const char *name; /* "" for a track with no name */
} hint_screen;

/* Draws on the bottom rows of `canvas`, the whole screen; the rows above are not touched. */
void hint_screen_draw(const dk_canvas *canvas, const hint_screen *screen);

#endif
