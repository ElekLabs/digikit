/* saved_place: what changes one of the 16 places from the page, outside EDIT. Each write names what the caller saw: the project and the whole place. When either is
   another now, it is refused (DK_E_BUSY) and nothing changes, so a repeat changes nothing more. The place is written before a knob is: a refused write leaves the
   places and the knobs as they were. What is on in the live kit goes back, by the rule of the way back. */
#ifndef DK_SNAPSHOTS_SAVED_PLACE_H
#define DK_SNAPSHOTS_SAVED_PLACE_H
#include "snapshots.h"

/* A place as a screen showed it. */
typedef struct saved_place_seen {
    uint32_t project; /* snapshots_calls::project */
    uint32_t mark;    /* snapshot_store_mark */
} saved_place_seen;

/* What the place holds now. 0, or why that is not known: `out` then matches no place. */
int32_t saved_place_see(const snapshots_calls *calls, uint8_t slot, saved_place_seen *out);
/* Takes the knob `gone` out of snapshot `slot`. The last knob leaves the place empty. */
int32_t saved_place_remove(const snapshots_calls *calls, uint8_t slot, const saved_place_seen *seen,
                           const knob *gone);
/* Puts `knobs` in the place of what snapshot `slot` holds. A snapshot that is on goes off. */
int32_t saved_place_replace(const snapshots_calls *calls, uint8_t slot,
                            const saved_place_seen *seen, const knob_list *knobs);
/* Empties the place. A snapshot that is on goes off. */
int32_t saved_place_clear(const snapshots_calls *calls, uint8_t slot, const saved_place_seen *seen);

#endif
