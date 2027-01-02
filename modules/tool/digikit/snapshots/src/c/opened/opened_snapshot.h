/* opened_snapshot: the state of one opened snapshot without drawing: its knobs, the cursor, the track that the filter keeps, the open panel, the words of the
   heading, and what a key does. */
#ifndef DK_SNAPSHOTS_OPENED_H
#define DK_SNAPSHOTS_OPENED_H
#include <dk/ui/components/browser_list.h>
#include <dk/ui/controls/focus.h>

#include "../edit/yes_key.h"
#include "../snapshot/saved_place.h"
#include "../menu/panel_menu.h"
#include "../page/snapshot_page.h"
#include "knob_rows.h"

enum opened_menu_row { OPENED_MENU_REMOVE };

typedef enum opened_answer {
    OPENED_PASS,
    OPENED_TAKEN,
    OPENED_BACK,   /* to the page */
    OPENED_EDIT,   /* EDIT of the empty snapshot */
    OPENED_REMOVE, /* take the knob `target` out */
} opened_answer;

typedef struct opened_snapshot {
    uint8_t slot; /* 0: none is opened */
    uint8_t only; /* the track that the filter keeps, + 1; 0 for all */
    knob_list knobs;
    saved_place_seen seen; /* of the place whose knobs these are */
    knob_rows rows;
    dk_focus focus; /* the cursor of the rows */
    dk_component list;
    panel_menu menu;
    panel_menu filter; /* its items: 0 for ALL, else the track + 1 */
    knob target; /* the knob that REMOVE means: the one under the cursor when the menu opened */
    yes_key yes;
    int32_t broken;                 /* 0, or why the knobs were not read */
    char said[SNAPSHOT_LINE_BYTES]; /* words in place of the heading, until the next key */
} opened_snapshot;

/* Opens snapshot `slot` on its first knob. */
void opened_snapshot_open(opened_snapshot *opened, const snapshots_calls *calls, dk_ui_view *view,
                          uint8_t slot);
void opened_snapshot_close(opened_snapshot *opened);
/* Reads the knobs again. The cursor stays on its knob, or on the nearest row when that is gone; a kept track with no knob left shows all. */
void opened_snapshot_load(opened_snapshot *opened, const snapshots_calls *calls);
/* One event of the keys and turns. */
opened_answer opened_snapshot_key(opened_snapshot *opened, const dk_input_event *e);
/* A snapshot's key (YES + TRIG) came: the YES that is held is no YES of this screen. */
void opened_snapshot_set_by_trig(opened_snapshot *opened);
/* Shows `words` in place of the heading until the next key; 0 clears it. */
void opened_snapshot_say(opened_snapshot *opened, const char *words);
/* The row of the cursor. */
uint32_t opened_snapshot_row(opened_snapshot *opened);
/* The rows as the focus reads them. */
dk_browser_view opened_snapshot_browser(opened_snapshot *opened);
/* The track whose rows the filter's cursor asks for, + 1, or 0; the kept one while the filter is closed. */
uint32_t opened_snapshot_shown_track(const opened_snapshot *opened);

#endif
