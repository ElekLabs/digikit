/* slot_key: see slot_key.h. */
#include "slot_key.h"

#include "edit_view.h"
#include "header_view.h"
#include "page_view.h"
#include "snapshot_words.h"

static const snapshots_calls *device;

void slot_key_init(const snapshots_calls *calls)
{
    device = calls;
}

void slot_key(uint8_t slot)
{
    if (edit_view_on()) {
        edit_view_chord();
        return;
    }
    const snapshots_answer answer = snapshots_press(device, slot);
    if (page_view_show(&answer))
        return;
    header_line line;
    snapshot_words_answer(&answer, &line);
    header_view_note(&line);
}
