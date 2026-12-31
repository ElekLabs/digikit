/* snapshot_page: the page of the 16 snapshots without drawing: the cursor, what each place holds, the line under the title and what a key does. */
#ifndef DK_SNAPSHOTS_PAGE_H
#define DK_SNAPSHOTS_PAGE_H
#include <dk/platform/input_event.h>

#include "snapshots.h"

#define SNAPSHOT_LINE_BYTES 24

typedef struct snapshot_page {
    uint8_t cursor;  /* 1 to 16 */
    uint8_t on;      /* the snapshot that is on in the live kit, or 0 */
    uint16_t saved;  /* a bit for each snapshot with knobs */
    uint16_t broken; /* a bit for each snapshot whose bytes cannot be read */
    uint8_t knobs[SNAPSHOTS];
    const char *said; /* a refusal in place of the line, until the next key; or 0 */
} snapshot_page;

enum snapshot_page_answer {
    SNAPSHOT_PAGE_PASS,
    SNAPSHOT_PAGE_TAKEN,
    SNAPSHOT_PAGE_CLOSE,
};

/* A new page: the cursor on the snapshot that is on, else the first. */
void snapshot_page_open(snapshot_page *page, const snapshots_calls *calls);
/* Reads the 16 snapshots and which one is on again: after a snapshot or EDIT wrote. */
void snapshot_page_load(snapshot_page *page, const snapshots_calls *calls);
/* One event of the page's keys and turns. */
enum snapshot_page_answer snapshot_page_key(snapshot_page *page, const dk_input_event *e);
/* The line under the title: `out` holds SNAPSHOT_LINE_BYTES. */
void snapshot_page_line(const snapshot_page *page, char *out);

#endif
