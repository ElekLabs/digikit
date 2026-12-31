/* slot_key: see slot_key.h. */
#include "slot_key.h"

#include "../line/snapshot_words.h"

int slot_key(edit_session *session, watch *seen, const slot_key_ports *ports, uint8_t slot,
             snapshots_answer *answer)
{
    if (edit_session_on(session)) {
        edit_session_chord(session);
        return 0;
    }
    /* what came since the last pass is not written over (E) */
    watch_catch_up(seen, session->calls);
    *answer = snapshots_press(session->calls, slot);
    if (ports->show_on_page(answer))
        return 1;
    header_line line;
    snapshot_words_answer(answer, &line);
    ports->note(&line);
    return 1;
}
