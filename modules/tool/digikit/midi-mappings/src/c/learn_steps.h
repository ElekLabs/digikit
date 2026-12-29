/* learn_steps: what the header over the page says for the state of LEARN, and for how long. It keeps only the time of the last change. No firmware call: the state and the
 * time are what the caller passes in. */
#ifndef MIDI_LEARN_STEPS_H
#define MIDI_LEARN_STEPS_H
#include <dk/platform/midi.h>

#include "mapping_text.h"

#define LEARN_STEPS 3u
#define LEARN_WORDS_BYTES 32

typedef enum learn_icon {
    LEARN_ICON_NONE = 0,
    LEARN_ICON_PRESS,
    LEARN_ICON_MOVE,
    LEARN_ICON_SAVED,
    LEARN_ICON_WARN
} learn_icon;

typedef struct learn_header {
    learn_icon icon;
    uint32_t step; /* 1 to LEARN_STEPS, 0 for no step squares */
    char words[LEARN_WORDS_BYTES];
} learn_header;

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
                     learn_header *out);

#endif
