/* saved_place: what changes one of the 16 places from the page, outside EDIT. Each write names what the caller saw: a place or a knob that holds another thing now is
   refused (DK_E_BUSY) and nothing changes. What is on in the live kit goes back first, by the rule of the way back. Each call is safe to repeat. */
#ifndef DK_SNAPSHOTS_SAVED_PLACE_H
#define DK_SNAPSHOTS_SAVED_PLACE_H
#include "snapshots.h"

/* Takes the knob `seen` out of snapshot `slot`. The last knob leaves the place empty. A knob that is not in it is done already. */
int32_t saved_place_remove(const snapshots_calls *calls, uint8_t slot, const knob *seen);
/* Puts `knobs` in the place of what snapshot `slot` holds. `seen`: the mark of the place (snapshot_store_mark). A snapshot that is on goes off first. */
int32_t saved_place_replace(const snapshots_calls *calls, uint8_t slot, uint32_t seen,
                            const knob_list *knobs);
/* Empties the place. A snapshot that is on goes off first. */
int32_t saved_place_clear(const snapshots_calls *calls, uint8_t slot, uint32_t seen);

#endif
