/* snapshot_store: the 16 snapshots, and the way back of each kit, in the settings of the current project. It keeps no copy: the project is the truth, so a project
   that is loaded shows its own. A read tells "there is none" (0, empty) from "not known" (a status): C of rules/rules.h. */
#ifndef DK_SNAPSHOTS_STORE_H
#define DK_SNAPSHOTS_STORE_H
#include "../device/calls.h"
#include "../way_back/way_back.h"

#define SNAPSHOTS 16

/* The knobs of snapshot `slot` (1 to 16). 0; DK_E_SET_VALUE when its bytes do not decode, or the status of the read: the list is then empty. */
int32_t snapshot_store_load(const snapshots_calls *calls, uint8_t slot, knob_list *list);
/* Keeps the snapshot. 0 or the status of the refused write. */
int32_t snapshot_store_keep(const snapshots_calls *calls, uint8_t slot, const knob_list *list);
/* Empties the place. 0, also when it was empty, or the status of the refused write. */
int32_t snapshot_store_clear(const snapshots_calls *calls, uint8_t slot);
/* A number of the saved bytes of the place, 0 for an empty one; also for bytes that do not decode. 0, or the status of the read. */
int32_t snapshot_store_mark(const snapshots_calls *calls, uint8_t slot, uint32_t *mark);
/* A and B, each 0 (not set) or a snapshot, and the position of MORPH; they belong to the project. */
typedef struct snapshot_ends {
    uint8_t a, b;
    uint16_t position; /* 0 (A) to MORPH_END (B) */
} snapshot_ends;

/* All 0 when the project has none. As `snapshot_store_load`. */
int32_t snapshot_store_ends(const snapshots_calls *calls, snapshot_ends *ends);
/* 0 or the status of the refused write. */
int32_t snapshot_store_keep_ends(const snapshots_calls *calls, const snapshot_ends *ends);
/* The way back of the kit `kit`, clear when there is none. As `snapshot_store_load`. */
int32_t snapshot_store_way_back(const snapshots_calls *calls, uint32_t kit, way_back *back);
/* Keeps the way back of the kit; an empty one is removed. 0, or the status of the refused write with the saved one as it was. A way back that goes into two
   parts takes the room for all its later writes here: while it stays in two parts, a full project refuses none of them (G of rules/rules.h). */
int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, uint32_t kit,
                                     const way_back *back);
/* A number of the content of `back`: the same for the same saved bytes. */
uint32_t snapshot_store_stamp(const way_back *back);

#endif
