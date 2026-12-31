/* snapshot_page: see snapshot_page.h. TRIG n puts the cursor on snapshot n, UP and DOWN and a knob step it. */
#include "snapshot_page.h"

#include <dk/core/text.h>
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

void snapshot_page_line(const snapshot_page *page, char *out)
{
    const uint32_t cap = SNAPSHOT_LINE_BYTES;
    const uint32_t bit = 1u << (page->cursor - 1);
    char number[12];
    if (page->said) {
        dk_text_copy(out, cap, page->said);
        return;
    }
    if (!page->saved && !page->broken) {
        dk_text_copy(out, cap, "NO SNAPSHOTS");
        return;
    }
    dk_text_utoa(number, page->cursor);
    uint32_t n = dk_text_append(out, cap, 0, number);
    n = dk_text_append(out, cap, n, ": ");
    if (page->broken & bit) {
        dk_text_append(out, cap, n, "CANNOT READ");
        return;
    }
    if (!(page->saved & bit)) {
        dk_text_append(out, cap, n, "EMPTY");
        return;
    }
    const uint32_t knobs = page->knobs[page->cursor - 1];
    dk_text_utoa(number, knobs);
    n = dk_text_append(out, cap, n, number);
    n = dk_text_append(out, cap, n, knobs == 1 ? " KNOB" : " KNOBS");
    if (page->on == page->cursor)
        dk_text_append(out, cap, n, ", ON");
}
