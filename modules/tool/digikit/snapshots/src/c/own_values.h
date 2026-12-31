/* own_values: the value of every knob of every track as it was when EDIT began: the kit's own values. A block of the module arena holds them, from `own_values_read`
   to `own_values_free`. */
#ifndef DK_SNAPSHOTS_OWN_VALUES_H
#define DK_SNAPSHOTS_OWN_VALUES_H
#include "calls.h"

#define OWN_TRACKS 16

typedef struct own_value {
    dk_param_id id;
    int16_t value;
} own_value;

typedef struct own_values {
    own_value *entries;             /* track after track */
    uint32_t first[OWN_TRACKS + 1]; /* the first entry of each track */
} own_values;

/* Reads all knobs. 0, DK_E_BUSY, or DK_E_NOMEM; on a refusal nothing is held. */
int32_t own_values_read(own_values *own, const snapshots_calls *calls);
/* Frees the block; also when nothing is held. */
void own_values_free(own_values *own, const snapshots_calls *calls);

#endif
