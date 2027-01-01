/* way_back: what is on in one kit, and how to put it back: the knobs, their values from before and what we wrote. The store keeps one for each kit. What its
   fields mean is known here alone. */
#ifndef DK_SNAPSHOTS_WAY_BACK_H
#define DK_SNAPSHOTS_WAY_BACK_H
#include "../device/calls.h"
#include "../knob/knob_list.h"

#define WAY_BACK_MORPH 17 /* `slot`: MORPH is on, and no snapshot */

/* `slot`: the snapshot that is on, 1 to 16, or WAY_BACK_MORPH; 0: none, and the knobs wait to be put back (a knob that could not be read).
   `let_go`: MORPH only, a bit for each track that MORPH has left (H): it writes nothing there until it is turned on again.
   `edit`: EDIT of snapshot `slot` wrote it and has not ended. Such a way back is kept also with no knob in it. */
typedef struct way_back {
    uint8_t slot;
    uint8_t edit;
    uint16_t let_go;
    knob_list knobs;
} way_back;

void way_back_clear(way_back *back);
/* What is on: a snapshot, WAY_BACK_MORPH, or 0 for nothing. */
uint8_t way_back_on(const way_back *back);
/* The snapshot whose EDIT wrote it and has not ended, 0 for none. */
uint8_t way_back_edit(const way_back *back);
/* Knobs that wait to be put back with no snapshot on. */
int way_back_waits(const way_back *back);
/* Whether there is nothing to keep. */
int way_back_empty(const way_back *back);
/* It holds at most KNOB_LIST_MAX knobs, whatever is on, so that what could not be given back stays whole.
   Keeps the entry. With no room, an entry of a knob that is not there now gives way. -1 when every entry is of a knob that is there. */
int way_back_hold(way_back *back, const knob *entry, const snapshots_calls *calls);
/* `way_back_hold` for the next knob of a walk in the order of `knob_order`: it is not searched for. */
int way_back_append(way_back *back, const knob *entry, const snapshots_calls *calls);
/* Ends the way back of one knob: 1 when it had one. */
int way_back_forget(way_back *back, dk_param_id id, uint8_t track);
/* Ends the way back of the knobs of `track` (E). */
void way_back_forget_track(way_back *back, uint8_t track);
/* The sounds of `tracks` (bit 0: track 0) are other ones now (H): the way back loses their knobs, and that of MORPH also keeps the tracks in `let_go`. 1 when it
   changed. */
int way_back_let_go(way_back *back, uint32_t tracks);

#endif
