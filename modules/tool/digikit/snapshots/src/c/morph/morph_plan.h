/* morph_plan: what a position of MORPH writes, and the way back that is left. A decision only, as recall.h. A knob of A or B moves between the two; one that only one
   of them holds moves between that value and the user's own. A knob that the hand turned under MORPH stays in the way back, marked as left, and is written no
   more until MORPH is put off. On a track that
   MORPH has left nothing is written (H). */
#ifndef DK_SNAPSHOTS_MORPH_PLAN_H
#define DK_SNAPSHOTS_MORPH_PLAN_H
#include "../way_back/recall.h"

/* `now`: the way back of the live kit, of MORPH, of a snapshot that MORPH replaces, or clear. `position`: 0 (A) to MORPH_END (B). The three lists are in the order
   of `knob_order`: they are walked once, together. */
void morph_plan(const way_back *now, const knob_list *a, const knob_list *b, int32_t position,
                const snapshots_calls *calls, recall *out);

#endif
