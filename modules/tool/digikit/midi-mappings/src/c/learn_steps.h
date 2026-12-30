/* learn_steps: what the header over the page says for the state of LEARN, and for how long. It keeps only the time of the last change. No firmware call: the state and the
 * time are what the caller passes in. */
#ifndef MIDI_LEARN_STEPS_H
#define MIDI_LEARN_STEPS_H
#include <dk/platform/midi.h>

#include "learn_screen.h"

typedef struct learn_steps {
    uint16_t serial; /* of the last state */
    uint8_t seen;    /* a state was given */
    uint32_t since;  /* the block clock when the serial changed */
} learn_steps;

/* No state was given yet. */
void learn_steps_reset(learn_steps *s);
/* The header for `state` at `now` (the block clock, 1500 a second). `no_lights`: the device can blink NO, so the header need not say how to end. 0 when LEARN is off
 * and there is no header. */
int learn_steps_show(learn_steps *s, const dk_midi_learn *state, uint32_t now, int no_lights,
                     learn_screen *out);

#endif
