/* snapshot_page: the page of the 16 snapshots without drawing: the cursor, what each place holds, the menu, the line under the title and what a key does. */
#ifndef DK_SNAPSHOTS_PAGE_H
#define DK_SNAPSHOTS_PAGE_H
#include <dk/platform/input_event.h>

#include "../copy/snapshot_clipboard.h"
#include "../edit/yes_key.h"
#include "../menu/panel_menu.h"
#include "../snapshot/saved_place.h"

#define SNAPSHOT_LINE_BYTES 32

typedef struct snapshot_page {
    uint8_t cursor;  /* 1 to 16 */
    uint8_t on;      /* the snapshot that is on in the live kit, WAY_BACK_MORPH, or 0 */
    uint8_t a, b;    /* the ends of MORPH, or 0 */
    uint8_t broke;   /* the snapshot whose EDIT broke off in the live kit, or 0 */
    panel_menu menu; /* its items are enum page_menu_row */
    int32_t unknown; /* 0, or why it is not known what is on */
    uint16_t saved;  /* a bit for each snapshot with knobs */
    uint16_t broken; /* a bit for each snapshot whose bytes cannot be read */
    uint8_t knobs[SNAPSHOTS];
    saved_place_seen seen[SNAPSHOTS]; /* what PASTE and CLEAR saw */
    snapshot_clipboard *clipboard;
    yes_key yes;
    char said
        [SNAPSHOT_LINE_BYTES]; /* words in place of the line, until the next key; empty for none */
} snapshot_page;

enum snapshot_page_answer {
    SNAPSHOT_PAGE_PASS,
    SNAPSHOT_PAGE_TAKEN,
    SNAPSHOT_PAGE_CLOSE,
    SNAPSHOT_PAGE_OPEN, /* show the knobs of the snapshot under the cursor */
    SNAPSHOT_PAGE_EDIT, /* EDIT of the snapshot under the cursor */
    SNAPSHOT_PAGE_COPY,
    SNAPSHOT_PAGE_PASTE,
    SNAPSHOT_PAGE_CLEAR,
    SNAPSHOT_PAGE_PUT_BACK, /* put back what an EDIT that broke off left */
    SNAPSHOT_PAGE_SET_A,    /* the snapshot under the cursor becomes A of MORPH */
    SNAPSHOT_PAGE_SET_B,
    SNAPSHOT_PAGE_MORPH, /* show the page of MORPH */
};

/* A new page: the cursor on the snapshot that is on, else the first. `clipboard`: where COPY keeps and PASTE takes from. */
void snapshot_page_open(snapshot_page *page, const snapshots_calls *calls,
                        snapshot_clipboard *clipboard);
/* Reads the 16 snapshots and which one is on again: after a snapshot or EDIT wrote. */
void snapshot_page_load(snapshot_page *page, const snapshots_calls *calls);
/* One event of the page's keys and turns. */
enum snapshot_page_answer snapshot_page_key(snapshot_page *page, const dk_input_event *e);
/* A snapshot's key (YES + TRIG) came: the cursor goes there, and the YES that is held is no YES of the page. */
void snapshot_page_set_by_trig(snapshot_page *page, uint8_t slot);
/* A chord of COPY, PASTE or CLEAR came: the menu closes, and the words go. */
void snapshot_page_clip_keys(snapshot_page *page);
/* Shows `words` in place of the line until the next key; `words` of 0 clears it. */
void snapshot_page_say(snapshot_page *page, const char *words);
/* A snapshot's key did `answer`: the cursor goes to it and the line says what its place cannot. */
void snapshot_page_answered(snapshot_page *page, const snapshots_calls *calls,
                            const snapshots_answer *answer);
/* The EDIT that the page asked for answered `status`: 1 when the page says why and stays. */
int snapshot_page_edit_refused(snapshot_page *page, int32_t status);
/* The line under the title: `out` holds SNAPSHOT_LINE_BYTES. */
void snapshot_page_line(const snapshot_page *page, char *out);

#endif
