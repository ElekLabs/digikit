/* snapshot_screens: the screens of the module's view, the page of the 16, an opened snapshot and MORPH, without drawing: which one a key goes to, what follows it,
   and where a refusal is said. The view draws, closes itself and starts EDIT as it answers. */
#ifndef DK_SNAPSHOTS_SCREENS_H
#define DK_SNAPSHOTS_SCREENS_H
#include "../keys/clip_keys.h"
#include "../morph/morph_page.h"
#include "../opened/opened_snapshot.h"
#include "snapshot_page.h"

typedef struct snapshot_screens {
    snapshot_page page;
    opened_snapshot opened;       /* its `slot` is 0 while the page shows */
    morph_page morphing;          /* the page of MORPH while it is `open` */
    morph *knob;                  /* what that page moves */
    snapshot_clipboard clipboard; /* lives as long as the module */
    clip_keys chords;
    uint32_t kit, project; /* of the last load */
} snapshot_screens;

typedef enum screens_what {
    SCREENS_PASS,  /* the key is not the module's */
    SCREENS_TAKEN, /* a screen used it */
    SCREENS_CLOSE, /* the view closes */
    SCREENS_EDIT,  /* EDIT of `slot` */
} screens_what;

typedef struct screens_answer {
    screens_what what;
    uint8_t slot;
} screens_answer;

/* A new module: nothing is copied. `knob`: the MORPH of the module. */
void snapshot_screens_init(snapshot_screens *screens, morph *knob);
/* The view opens on the page. */
void snapshot_screens_open(snapshot_screens *screens, const snapshots_calls *calls);
/* The view closed. */
void snapshot_screens_close(snapshot_screens *screens);
/* One event of the view. `view`: for the cursor of an opened snapshot. */
screens_answer snapshot_screens_key(snapshot_screens *screens, const snapshots_calls *calls,
                                    dk_ui_view *view, const dk_input_event *e);
/* Reads again when another pattern or project came, or the opened place holds another thing; the page of MORPH reads at every call. */
void snapshot_screens_follow(snapshot_screens *screens, const snapshots_calls *calls);
/* A snapshot's key (YES + TRIG) did `answer`. */
void snapshot_screens_answered(snapshot_screens *screens, const snapshots_calls *calls,
                               const snapshots_answer *answer);
/* The EDIT that was asked for answered `status`: 1 when the screen says why and stays. */
int snapshot_screens_edit_refused(snapshot_screens *screens, int32_t status);

#endif
