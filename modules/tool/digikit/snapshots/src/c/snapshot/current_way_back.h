/* current_way_back: the way back of a kit as it counts now. Everything that may write reads it here: the tracks whose sound was replaced leave it (H of
   rules/rules.h), the saved one is brought to that, and only then are their marks taken. A refusal, or a power cut before the take, leaves the marks, so the next
   call does the same again; a second take changes nothing. */
#ifndef DK_SNAPSHOTS_CURRENT_WAY_BACK_H
#define DK_SNAPSHOTS_CURRENT_WAY_BACK_H
#include "../store/snapshot_store.h"

/* The way back of the kit `kit`, clear when there is none; the marks of a kit without one are taken too. 0, or why it is not known or was not saved: then nothing
   may be written. */
int32_t current_way_back_read(const snapshots_calls *calls, uint32_t kit, way_back *back);
/* The same for `back`, the saved way back of `kit` that the caller holds: the one of a running EDIT. `*tracks` gets the tracks that left it. On a refusal `back` is
   as the saved one is. */
int32_t current_way_back_release(const snapshots_calls *calls, uint32_t kit, way_back *back,
                                 uint32_t *tracks);

#endif
