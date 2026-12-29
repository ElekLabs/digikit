/* mantra_steps: the row of 16 steps of the device page: which steps of the pattern it shows, where the playhead is, and its drawing. No component draws a row of steps (the track toggle grid has labelled
 * cells in two fixed rows, the steps glyph is one picture of a knob's size); this moves to the SDK with a second user. */
#ifndef MANTRA_STEPS_H
#define MANTRA_STEPS_H
#include <dk/platform/canvas.h>

#include "track_input.h"

/* The steps of the row: one page of the pattern, the steps the firmware's trig keys show. */
#define PAGE_STEPS 16u
/* No playhead on the page. */
#define PAGE_NO_PLAYHEAD (-1)

typedef struct mantra_steps {
    uint32_t first; /* the first step of the row: 16 * the trig keys' page */
    uint32_t count; /* the steps of the row that the track has: 0 to 16, none past its length */
    int32_t
        playhead; /* the box of the row (0 to 15) of the step playing now, PAGE_NO_PLAYHEAD when it is not on the page or the transport is stopped */
} mantra_steps;

/* A length or a page that is not known (busy, a pattern change, a port without the page) has no row: a guessed page would show steps the trig keys do not. */
mantra_steps mantra_steps_make(const track_input *in);

/* Draws the row on `canvas`, the whole screen. `mask` is the steps that play (bit s of byte s / 8). */
void mantra_steps_draw(const dk_canvas *canvas, const mantra_steps *steps, const uint8_t *mask);

#endif
