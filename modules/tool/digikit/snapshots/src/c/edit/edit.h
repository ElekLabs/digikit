/* edit: the EDIT of one snapshot, without keys and drawing. From its begin the way back of the kit holds what EDIT changed (marked as EDIT's), so that a project save,
   an unload or a power cut with a saved project loses nothing. A knob that is turned joins the snapshot. Save keeps the snapshot; save and cancel both give the
   kit's own values back and leave nothing on. All zero is no EDIT. */
#ifndef DK_SNAPSHOTS_EDIT_H
#define DK_SNAPSHOTS_EDIT_H
#include "../snapshot/snapshots.h"
#include "../values/knob_values.h"

typedef struct edit {
    uint8_t slot;       /* 1 to 16; 0: no EDIT */
    uint8_t pattern;    /* the pattern of EDIT, 0 to 127 */
    uint8_t next_track; /* the track of the next pass */
    uint16_t relist;    /* a bit for each track whose knobs are still to be read anew */
    uint32_t kit;       /* its kit: nothing is compared or written while another one is live */
    knob_values own;    /* the kit's own values */
    knob_list taken;    /* the snapshot as it will be saved */
    way_back back;
} edit;

/* What one pass saw, the worst last. */
typedef enum edit_seen {
    EDIT_SEEN_NOTHING,
    EDIT_SEEN_TURN,      /* a knob joined the snapshot or changed in it */
    EDIT_SEEN_NEW,       /* new content of a track: its knobs have left the snapshot */
    EDIT_SEEN_MAX,       /* a knob more than a snapshot holds: it went back */
    EDIT_SEEN_NO_ROOM,   /* the project takes no more: the knob went back */
    EDIT_SEEN_RECORDING, /* live recording: what is turned is not the snapshot's */
    EDIT_SEEN_AWAY,      /* another pattern: nothing is compared */
    EDIT_SEEN_GONE,      /* the project is another one: EDIT has ended and nothing was written */
} edit_seen;

/* Begins the EDIT of snapshot `slot` (1 to 16): what is on is put off and this one set, in one write of the way back. 0, or why not with nothing written:
   DK_E_STATE (live recording), DK_E_SET_OFF (no saved project), DK_E_SET_FULL, DK_E_SET_VALUE, DK_E_DECL_FULL, DK_E_NOMEM, DK_E_BUSY. */
int32_t edit_begin(edit *e, const snapshots_calls *calls, uint8_t slot);
/* One pass: the selected track and the next one in turn. */
edit_seen edit_watch(edit *e, const snapshots_calls *calls);
/* Keeps the snapshot and ends EDIT. A snapshot without knobs is not kept. 0, or why EDIT stays: DK_E_SET_FULL, DK_E_BUSY, DK_E_STATE (another pattern). */
int32_t edit_save(edit *e, const snapshots_calls *calls);
/* Ends EDIT, nothing saved. 0, or why EDIT stays: DK_E_BUSY, DK_E_STATE (another pattern). */
int32_t edit_cancel(edit *e, const snapshots_calls *calls);
/* Frees the memory and ends EDIT without a write: the way back in the project stays. */
void edit_drop(edit *e, const snapshots_calls *calls);

#endif
