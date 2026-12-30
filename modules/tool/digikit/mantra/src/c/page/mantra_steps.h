/* mantra_steps: the row of 16 steps on the device page, with the playhead. */
#ifndef MANTRA_STEPS_H
#define MANTRA_STEPS_H
#include <dk/platform/canvas.h>

#include "track_input.h"

/* One page of the trig keys. */
#define PAGE_STEPS 16u
#define PAGE_NO_PLAYHEAD (-1)

typedef struct mantra_steps {
    uint32_t first;
    uint32_t count;   /* the steps of the row that are within the track's length */
    int32_t playhead; /* the current step in the row (0 to 15), or PAGE_NO_PLAYHEAD */
} mantra_steps;

/* No row when the length or page is unknown: a guess can differ from the trig keys. */
mantra_steps mantra_steps_make(const track_input *in);

/* `canvas` is the full screen. `mask` has the picked steps, `trigs` the trigs that are not muted. */
void mantra_steps_draw(const dk_canvas *canvas, const mantra_steps *steps, const uint8_t *mask,
                       const uint8_t *trigs);

#endif
