/* slot_key: the key of a snapshot, YES + TRIG n anywhere and YES on the page: on, or off when it is on. What it did is shown on the page when it is open, else as
   a note over the firmware's page. During an EDIT it does nothing. */
#ifndef DK_SNAPSHOTS_SLOT_KEY_H
#define DK_SNAPSHOTS_SLOT_KEY_H
#include "../edit/edit_session.h"

typedef struct slot_key_ports {
    /* 0 when the page is not open */
    int (*show_on_page)(const snapshots_answer *answer);
    void (*note)(const header_line *line);
} slot_key_ports;

/* The key of snapshot `slot`, 1 to 16. 1 when it did something with the knobs' way back: `answer` then says what. */
int slot_key(edit_session *session, const slot_key_ports *ports, uint8_t slot,
             snapshots_answer *answer);
/* What the timer does between the keys: puts back what waits in the live kit, unless that kit is EDIT's. */
void slot_key_tick(const edit_session *session);

#endif
