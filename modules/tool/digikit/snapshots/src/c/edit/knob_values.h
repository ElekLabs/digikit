/* knob_values: the values of all knobs of all tracks, as they were when they were read, and what was seen of them since. A block of the module arena for each
   track holds them, from `knob_values_read` to `knob_values_free`. EDIT keeps the kit's own values so. All zero holds nothing. */
#ifndef DK_SNAPSHOTS_KNOB_VALUES_H
#define DK_SNAPSHOTS_KNOB_VALUES_H
#include "../device/calls.h"
#include "../rules/rules.h"

#define VALUE_TRACKS 16

typedef struct knob_value {
    dk_param_id id;
    int16_t value; /* the value to come back to: the kit's own */
    int16_t seen;  /* what the last look saw */
    uint8_t gone;  /* the knob was not there at the last look */
} knob_value;

typedef struct knob_values {
    knob_value *entries[VALUE_TRACKS];
    uint16_t count[VALUE_TRACKS];
} knob_values;

/* A knob that does not hold what the last look saw. */
typedef struct knob_change {
    knob_value *was; /* its entry */
    int16_t value;   /* what it holds now */
} knob_change;

/* Reads all knobs of all tracks, in place of what is held. 0, DK_E_NOMEM, or why a knob is not known; on a refusal nothing is held. */
int32_t knob_values_read(knob_values *values, const snapshots_calls *calls);
/* The next knob of `track` from `*at` on that holds another value than the last look saw: 1 and `out`, 0 when there is none. The caller says what it saw, in
   `seen`. A knob that is not known is none, and so is one that came back: its value is taken as it is. */
int knob_values_next_change(knob_values *values, const snapshots_calls *calls, uint8_t track,
                            uint32_t *at, knob_change *out);
/* The value of a knob as it was read, or 0 for a knob that is not held. */
knob_value *knob_values_find(const knob_values *values, uint8_t track, dk_param_id id);
/* Frees the blocks; also when nothing is held. */
void knob_values_free(knob_values *values, const snapshots_calls *calls);

#endif
