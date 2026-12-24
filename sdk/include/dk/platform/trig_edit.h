/* <dk/platform/trig_edit.h>: the two plain structs of the trig edit of the sequencer service (`dk_sequencer_trigs`, `dk_sequencer_edit_trigs`,
   <dk/shared/imports.h>). Hand-written (sdk/decl declares calls and handles, not structs).

   A step mask is 16 bytes: bit `s % 8` of byte `s / 8` is step `s` (0 to 127), as the step masks of `dk_sequencer_shape_mask` are.
   There is no version or size field: the owner of a surface adds a field only with a new floor of the call that takes it. */
#ifndef DK_TRIG_EDIT_H
#define DK_TRIG_EDIT_H
#include <stdint.h>

/* What `dk_sequencer_trigs` writes: the steps that carry a trig, and which of those are muted. */
typedef struct dk_trig_state dk_trig_state; /* also declared by <dk/shared/imports.h> */
/** The trigs of a track, as two step masks. */
struct dk_trig_state {
    uint8_t trig[16];  /**< the steps that have a trig */
    uint8_t muted[16]; /**< the steps whose trig is muted */
};

/* What `dk_sequencer_edit_trigs` takes: the steps to give a trig, to clear and to mute. A step in two of the masks is refused. */
typedef struct dk_trig_edit dk_trig_edit; /* also declared by <dk/shared/imports.h> */
/** The changes to the trigs of a track, as three step masks. */
struct dk_trig_edit {
    uint8_t set[16];   /**< the steps that get a trig; a muted trig becomes unmuted */
    uint8_t clear[16]; /**< the steps that lose their trig */
    uint8_t mute[16];  /**< the steps to mute; a step with no trig does not change */
};

#endif
