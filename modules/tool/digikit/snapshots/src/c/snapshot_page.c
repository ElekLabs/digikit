/* snapshot_page: see snapshot_page.h. TRIG n puts the cursor on snapshot n, UP and DOWN and a knob step it. */
#include "snapshot_page.h"

#include <dk/shared/keys.h>

void snapshot_page_load(snapshot_page *page, const snapshots_calls *calls)
{
    static knob_list list;
    page->saved = 0;
    page->broken = 0;
    for (uint8_t slot = 1; slot <= SNAPSHOTS; slot++) {
        int broken = 0;
        snapshot_store_load(calls, slot, &list, &broken);
        page->knobs[slot - 1] = list.count;
        if (list.count)
            page->saved |= (uint16_t)(1u << (slot - 1));
        if (broken)
            page->broken |= (uint16_t)(1u << (slot - 1));
    }
    page->on = snapshots_on(calls);
}

void snapshot_page_open(snapshot_page *page, const snapshots_calls *calls)
{
    snapshot_page_load(page, calls);
    page->cursor = page->on ? page->on : 1;
    page->said = 0;
}

static void step(snapshot_page *page, int32_t by)
{
    int32_t at = page->cursor + by;
    page->cursor = (uint8_t)(at < 1 ? 1 : at > SNAPSHOTS ? SNAPSHOTS : at);
}

enum snapshot_page_answer snapshot_page_key(snapshot_page *page, const dk_input_event *e)
{
    if (e->kind == DK_INPUT_ENCODER) {
        page->said = 0;
        step(page, e->delta > 0 ? 1 : -1);
        return SNAPSHOT_PAGE_TAKEN;
    }
    if (e->kind != DK_INPUT_KEY || !(e->flags & DK_INPUT_FLAG_DOWN))
        return SNAPSHOT_PAGE_PASS;
    const uint32_t key = e->control;
    if (key == DK_KEY_NO)
        return SNAPSHOT_PAGE_CLOSE;
    if (key >= DK_KEY_TRIG(1) && key <= DK_KEY_TRIG(SNAPSHOTS))
        page->cursor = (uint8_t)(key - DK_KEY_TRIG(1) + 1);
    else if (key == DK_KEY_UP)
        step(page, -1);
    else if (key == DK_KEY_DOWN)
        step(page, 1);
    else
        return SNAPSHOT_PAGE_PASS;
    page->said = 0;
    return SNAPSHOT_PAGE_TAKEN;
}
