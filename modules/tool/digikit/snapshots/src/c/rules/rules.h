/* rules: the invariants of what the module may write, one predicate for each (docs/design/snapshots.md "Rules"). Pure; the model test (tests/model) checks
   them on a fake device by its own look.
     A  We write a knob back only while it holds the value that we wrote last, or that the hand turned in this EDIT.
     B  A value of the user's own is replaced only by what the user asks for now, never by an older one.
     C  "Not known" (busy, not decodable) is never "nothing": then nothing is written and the user reads why.
     D  After off, and after YES or NO of EDIT, each knob holds what it would hold with no snapshot, unless the hand moved it.
     E  A new sound ends EDIT: its track is not written, the turns of the other tracks go back, nothing is saved.
     F  No key stays taken when EDIT is over.
     G  The saved way back is a whole one. A write that needs more room asks for it before a knob moves, one in two parts has the room of all its later
        writes, and off needs none: in a full project off works, and what is refused changes no knob and says so.
     H  A sound that is replaced as a whole (a load, paste, clear or undo of a sound or a kit) has left what is on: nothing writes its track for it any more,
        and off leaves it alone. The next on applies to the new sound.
   D follows from A, B and C. H is held where a way back is read (snapshot/current_way_back.h) and, for a knob that MORPH has not held yet, by the way back's `let_go` (morph/morph_plan.h). F belongs to the owner of the keys (edit/edit_session.h), G to the store (store/snapshot_store.h). */
#ifndef DK_SNAPSHOTS_RULES_H
#define DK_SNAPSHOTS_RULES_H
#include <dk/core/status.h>

#include "../knob/knob_list.h"

typedef enum rules_knob { RULES_HERE, RULES_MISSING, RULES_UNKNOWN } rules_knob;

/* C: what a read of a knob tells. Only "no such knob" is missing: a module that is not loaded, a machine that is gone. */
static inline rules_knob rules_read(int32_t status)
{
    if (status == 0)
        return RULES_HERE;
    return status == DK_E_NOT_FOUND || status == DK_E_RANGE ? RULES_MISSING : RULES_UNKNOWN;
}

/* A: whether the knob of a way back entry still holds what we wrote. */
static inline int rules_ours(int16_t current, const knob *entry)
{
    return current == entry->target;
}

/* B: the user's value under a knob that we are about to write. `held`: its way back entry, or 0. */
static inline int16_t rules_before(int16_t current, const knob *held)
{
    return held && rules_ours(current, held) ? held->before : current;
}

#endif
