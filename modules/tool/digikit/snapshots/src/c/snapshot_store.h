/* snapshot_store: the 16 snapshots, and the way back of each kit, in the settings of the current project. It keeps no copy: the project is the truth, so a project
   that is loaded shows its own. */
#ifndef DK_SNAPSHOTS_STORE_H
#define DK_SNAPSHOTS_STORE_H
#include "calls.h"
#include "way_back.h"

#define SNAPSHOTS 16

/* The knobs of snapshot `slot` (1 to 16): empty when there is none or its bytes are broken (`*broken` set). */
void snapshot_store_load(const snapshots_calls *calls, uint8_t slot, knob_list *list, int *broken);
/* Keeps the snapshot. 0 or the status of the refused write. */
int32_t snapshot_store_keep(const snapshots_calls *calls, uint8_t slot, const knob_list *list);
/* The way back of the kit `kit`; off when there is none. */
void snapshot_store_way_back(const snapshots_calls *calls, uint32_t kit, way_back *back);
/* Keeps the way back of the kit; one without knobs that no EDIT holds is removed. 0 or the status of the refused write. */
int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, uint32_t kit,
                                     const way_back *back);

#endif
