/* learn_steps: what the header over the page says for the state of LEARN, and for how long. After a change of the track or of the page it gives way to the header of the firmware for a
 * moment, so that the user reads where they are. It keeps only the times of the last changes. No firmware call: the state, the time and the track are what the caller
 * passes in. */
#ifndef MIDI_LEARN_STEPS_H
#define MIDI_LEARN_STEPS_H
#include <dk/platform/midi.h>

#include "learn_screen.h"

typedef enum learn_shows {
    LEARN_SHOWS_NOTHING = 0, /* LEARN is off */
    LEARN_SHOWS_PAGE,        /* the header of the firmware: the track or page just changed */
    LEARN_SHOWS_HEADER
} learn_shows;

typedef struct learn_steps {
    uint16_t serial; /* of the last state */
    uint8_t seen;    /* a state was given */
    uint32_t since;  /* the block clock when the serial changed */
    int32_t track;   /* of the last call */
    uint32_t mark;   /* the last parameter page that was open */
    uint32_t moved;  /* the block clock when the track or the page changed */
    uint8_t page;    /* the header of the firmware shows */
} learn_steps;

/* No state was given yet. */
void learn_steps_reset(learn_steps *s);
/* What shows for `state` at `now` (the block clock, 1500 a second) on `track`; `out` receives the header when it shows. `no_lights`: the device can blink NO, so the
 * header need not say how to end. `action`: the label of the action that LEARN was started for, or "". */
learn_shows learn_steps_show(learn_steps *s, const dk_midi_learn *state, uint32_t now,
                             int32_t track, int no_lights, const char *action, learn_screen *out);

#endif
