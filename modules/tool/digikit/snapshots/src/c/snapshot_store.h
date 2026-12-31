/* snapshot_store: the 16 snapshots and the way back in the settings of the current project. It keeps no copy: the project is the truth, so a project that is
   loaded shows its own. */
#ifndef DK_SNAPSHOTS_STORE_H
#define DK_SNAPSHOTS_STORE_H
#include "calls.h"
#include "way_back.h"

#define SNAPSHOTS 16

/* The knobs of snapshot `slot` (1 to 16): empty when there is none or its bytes are broken (`*broken` set). */
void snapshot_store_load(const snapshots_calls *calls, uint8_t slot, knob_list *list, int *broken);
/* Keeps the snapshot, with room for its way back first, so that setting it never fails. 0 or the status of the refused write. */
int32_t snapshot_store_keep(const snapshots_calls *calls, uint8_t slot, const knob_list *list);
/* The way back; off when there is none. */
void snapshot_store_way_back(const snapshots_calls *calls, way_back *back);
/* Writes the way back in the room kept for it. 0 or the status of the refused write. */
int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, const way_back *back);

#endif
