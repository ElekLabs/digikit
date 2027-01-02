/* snapshot_clipboard: the knobs of the snapshot that was copied, until the module is unloaded. */
#ifndef DK_SNAPSHOTS_CLIPBOARD_H
#define DK_SNAPSHOTS_CLIPBOARD_H
#include "../knob/knob_list.h"

typedef struct snapshot_clipboard {
    knob_list knobs; /* none: nothing is copied */
} snapshot_clipboard;

/* Keeps a copy of `knobs`; a list with no knob copies nothing and keeps what was there. 1 when it was taken. */
int snapshot_clipboard_copy(snapshot_clipboard *clipboard, const knob_list *knobs);
/* 1 when there is something to paste. */
int snapshot_clipboard_full(const snapshot_clipboard *clipboard);

#endif
