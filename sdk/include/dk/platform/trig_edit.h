/**
 * @file dk/platform/trig_edit.h
 *
 * These structs hold the trigs of a track as step masks, to read them and to change them.
 *
 * Use them with `dk_sequencer_trigs` and `dk_sequencer_edit_trigs` (<dk/sequencer/gen/imports.h>).
 * A step mask is 16 bytes. Bit `s % 8` of byte `s / 8` is step `s`, from 0 to 127. */
#ifndef DK_TRIG_EDIT_H
#define DK_TRIG_EDIT_H
/* For maintainers: hand-written (sdk/decl declares calls and handles, not structs). No version or size field: the owner of a surface adds a field only with a new floor of the call that takes it. */
#include <stdint.h>

/* What `dk_sequencer_trigs` writes. */
typedef struct dk_trig_state dk_trig_state; /* also declared by <dk/shared/imports.h> */
/** The trigs of a track. */
struct dk_trig_state {
    uint8_t trig[16];  /**< the steps that have a trig */
    uint8_t muted[16]; /**< the steps with a muted trig */
};

/* What `dk_sequencer_edit_trigs` takes. */
typedef struct dk_trig_edit dk_trig_edit; /* also declared by <dk/shared/imports.h> */
/** The changes to the trigs of a track. A step must not be in two of the masks. */
struct dk_trig_edit {
    uint8_t set[16];   /**< the steps that get a trig; a muted trig is unmuted */
    uint8_t clear[16]; /**< the steps that lose their trig */
    uint8_t mute[16];  /**< the steps to mute; a step without a trig does not change */
};

#endif
