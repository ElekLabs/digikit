/* snapshot_page: see snapshot_page.h. TRIG n puts the cursor on snapshot n, UP and DOWN and a knob step it. YES sets the snapshot under the cursor, RIGHT opens the
   menu, which has EDIT. */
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
    page->broke = snapshots_broke(calls);
}

void snapshot_page_open(snapshot_page *page, const snapshots_calls *calls)
{
    snapshot_page_load(page, calls);
    page->cursor = page->on ? page->on : 1;
    page->menu = 0;
    page->yes = (yes_key){0, 0};
    page->said[0] = 0;
}

void snapshot_page_say(snapshot_page *page, const char *words)
{
    dk_text_copy(page->said, sizeof page->said, words ? words : "");
}

void snapshot_page_chord(snapshot_page *page, uint8_t slot)
{
    yes_key_used(&page->yes);
    page->cursor = slot;
    page->menu = 0;
    page->said[0] = 0;
}

static void step(snapshot_page *page, int32_t by)
{
    int32_t at = page->cursor + by;
    page->cursor = (uint8_t)(at < 1 ? 1 : at > SNAPSHOTS ? SNAPSHOTS : at);
}

/* TRIG, UP and DOWN. A function of its own: with all keys in one chain the compiler builds a jump table, which a module may not hold. */
static __attribute__((noinline)) int cursor_key(snapshot_page *page, uint32_t key)
{
    if (key >= DK_KEY_TRIG(1) && key <= DK_KEY_TRIG(SNAPSHOTS))
        page->cursor = (uint8_t)(key - DK_KEY_TRIG(1) + 1);
    else if (key == DK_KEY_UP)
        step(page, -1);
    else if (key == DK_KEY_DOWN)
        step(page, 1);
    else
        return 0;
    return 1;
}

/* The menu takes every key: YES picks its one row, NO and LEFT close it. */
static enum snapshot_page_answer menu_key(snapshot_page *page, uint32_t key)
{
    if (key == DK_KEY_YES) {
        page->menu = 0;
        return SNAPSHOT_PAGE_EDIT;
    }
    if (key == DK_KEY_NO || key == DK_KEY_LEFT)
        page->menu = 0;
    return SNAPSHOT_PAGE_TAKEN;
}

enum snapshot_page_answer snapshot_page_key(snapshot_page *page, const dk_input_event *e)
{
    if (e->kind == DK_INPUT_ENCODER) {
        page->said[0] = 0;
        if (!page->menu)
            step(page, e->delta > 0 ? 1 : -1);
        return SNAPSHOT_PAGE_TAKEN;
    }
    if (e->kind != DK_INPUT_KEY)
        return SNAPSHOT_PAGE_PASS;
    const uint32_t key = e->control;
    if (!(e->flags & DK_INPUT_FLAG_DOWN)) {
        if (key != DK_KEY_YES)
            return SNAPSHOT_PAGE_PASS;
        if (!yes_key_release(&page->yes))
            return SNAPSHOT_PAGE_TAKEN;
        return page->broke ? SNAPSHOT_PAGE_PUT_BACK : SNAPSHOT_PAGE_SET;
    }
    if (page->menu) {
        page->said[0] = 0;
        return menu_key(page, key);
    }
    if (key == DK_KEY_NO)
        return SNAPSHOT_PAGE_CLOSE;
    if (key == DK_KEY_YES) {
        /* a repeat of a held YES is no new press */
        if (!page->yes.down)
            yes_key_press(&page->yes);
    } else if (key == DK_KEY_RIGHT) {
        page->menu = 1;
    } else if (!cursor_key(page, key)) {
        return SNAPSHOT_PAGE_PASS;
    }
    page->said[0] = 0;
    return SNAPSHOT_PAGE_TAKEN;
}

void snapshot_page_line(const snapshot_page *page, char *out)
{
    const uint32_t cap = SNAPSHOT_LINE_BYTES;
    const uint32_t bit = 1u << (page->cursor - 1);
    char number[12];
    if (page->said[0]) {
        dk_text_copy(out, cap, page->said);
        return;
    }
    if (page->broke) {
        dk_text_utoa(number, page->broke);
        const uint32_t n = dk_text_append(out, cap, 0, "YES: PUT BACK EDIT ");
        dk_text_append(out, cap, n, number);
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
