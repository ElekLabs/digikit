/* snapshot_page: see snapshot_page.h. TRIG n puts the cursor on snapshot n, UP and DOWN and a knob step it. YES opens the snapshot under the cursor, or starts EDIT of
   an empty one. RIGHT opens the menu. FUNC + REC, STOP and PLAY copy, paste and clear, as on the pages of the firmware. */
#include "snapshot_page.h"

#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/shared/keys.h>

#include "../line/snapshot_words.h"
#include "../snapshot/work.h"
#include "page_menu.h"

void snapshot_page_load(snapshot_page *page, const snapshots_calls *calls)
{
    page->saved = 0;
    page->broken = 0;
    for (uint8_t slot = 1; slot <= SNAPSHOTS; slot++) {
        const int32_t r = snapshot_store_load(calls, slot, &work.snapshot);
        page->knobs[slot - 1] = work.snapshot.count;
        snapshot_store_mark(calls, slot, &page->mark[slot - 1]);
        if (work.snapshot.count)
            page->saved |= (uint16_t)(1u << (slot - 1));
        if (r != 0)
            page->broken |= (uint16_t)(1u << (slot - 1));
    }
    page->unknown = snapshots_look(calls, &page->on, &page->broke);
}

void snapshot_page_open(snapshot_page *page, const snapshots_calls *calls,
                        snapshot_clipboard *clipboard)
{
    page->clipboard = clipboard;
    snapshot_page_load(page, calls);
    page->cursor = page->on ? page->on : 1;
    panel_menu_clear(&page->menu);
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
    page->menu.open = 0;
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

/* What the place under the cursor has to do. */
static void open_menu(snapshot_page *page)
{
    const uint32_t bit = 1u << (page->cursor - 1);
    panel_menu_clear(&page->menu);
    panel_menu_add(&page->menu, PAGE_MENU_EDIT);
    if (page->saved & bit)
        panel_menu_add(&page->menu, PAGE_MENU_COPY);
    if (snapshot_clipboard_full(page->clipboard))
        panel_menu_add(&page->menu, PAGE_MENU_PASTE);
    if ((page->saved | page->broken) & bit)
        panel_menu_add(&page->menu, PAGE_MENU_CLEAR);
    panel_menu_open(&page->menu, PAGE_MENU_EDIT);
}

/* The menu takes every key. */
static __attribute__((noinline)) enum snapshot_page_answer menu_key(snapshot_page *page,
                                                                    uint32_t key)
{
    static const uint8_t answers[PAGE_MENU_ROWS] = {[PAGE_MENU_EDIT] = SNAPSHOT_PAGE_EDIT,
                                                    [PAGE_MENU_COPY] = SNAPSHOT_PAGE_COPY,
                                                    [PAGE_MENU_PASTE] = SNAPSHOT_PAGE_PASTE,
                                                    [PAGE_MENU_CLEAR] = SNAPSHOT_PAGE_CLEAR};
    const int item = panel_menu_key(&page->menu, key);
    return item < 0 ? SNAPSHOT_PAGE_TAKEN : (enum snapshot_page_answer)answers[item];
}

/* FUNC + REC, STOP or PLAY: copy, paste, clear. The press asks, and the release is taken too, so that the firmware sees neither. */
static __attribute__((noinline)) enum snapshot_page_answer firmware_keys(snapshot_page *page,
                                                                         uint32_t key, int down)
{
    const enum snapshot_page_answer answer = key == DK_KEY_RECORD ? SNAPSHOT_PAGE_COPY
                                             : key == DK_KEY_STOP ? SNAPSHOT_PAGE_PASTE
                                             : key == DK_KEY_PLAY ? SNAPSHOT_PAGE_CLEAR
                                                                  : SNAPSHOT_PAGE_PASS;
    if (answer == SNAPSHOT_PAGE_PASS || !down)
        return answer == SNAPSHOT_PAGE_PASS ? answer : SNAPSHOT_PAGE_TAKEN;
    page->menu.open = 0;
    page->said[0] = 0;
    return answer;
}

/* The release of YES: the offer to put back, else the knobs of a saved place, else EDIT of an empty one. A place that cannot be read does nothing. */
static enum snapshot_page_answer yes_up(snapshot_page *page)
{
    const uint32_t bit = 1u << (page->cursor - 1);
    if (!yes_key_release(&page->yes))
        return SNAPSHOT_PAGE_TAKEN;
    if (page->broke)
        return SNAPSHOT_PAGE_PUT_BACK;
    if (page->broken & bit)
        return SNAPSHOT_PAGE_TAKEN;
    return page->saved & bit ? SNAPSHOT_PAGE_OPEN : SNAPSHOT_PAGE_EDIT;
}

enum snapshot_page_answer snapshot_page_key(snapshot_page *page, const dk_input_event *e)
{
    if (e->kind == DK_INPUT_ENCODER) {
        page->said[0] = 0;
        if (!page->menu.open)
            step(page, e->delta > 0 ? 1 : -1);
        return SNAPSHOT_PAGE_TAKEN;
    }
    if (e->kind != DK_INPUT_KEY)
        return SNAPSHOT_PAGE_PASS;
    const uint32_t key = e->control;
    const int down = (e->flags & DK_INPUT_FLAG_DOWN) != 0;
    if (e->flags & DK_INPUT_FLAG_FUNC) {
        const enum snapshot_page_answer asked = firmware_keys(page, key, down);
        if (asked != SNAPSHOT_PAGE_PASS)
            return asked;
    }
    if (!down)
        return key == DK_KEY_YES ? yes_up(page) : SNAPSHOT_PAGE_PASS;
    if (page->menu.open) {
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
        open_menu(page);
    } else if (!cursor_key(page, key)) {
        return SNAPSHOT_PAGE_PASS;
    }
    page->said[0] = 0;
    return SNAPSHOT_PAGE_TAKEN;
}

void snapshot_page_answered(snapshot_page *page, const snapshots_calls *calls,
                            const snapshots_answer *answer)
{
    snapshot_page_load(page, calls);
    snapshot_page_chord(page, answer->slot);
    /* on and off show in the line of the place; what the line cannot say is said in its place */
    if (answer->missing || answer->said == SNAPSHOTS_EMPTY || answer->said == SNAPSHOTS_BROKEN ||
        answer->said == SNAPSHOTS_REFUSED) {
        header_line line;
        snapshot_words_answer(answer, &line);
        snapshot_page_say(page, line.words);
    }
}

int snapshot_page_edit_refused(snapshot_page *page, int32_t status)
{
    if (status != DK_E_SET_OFF)
        return 0;
    snapshot_page_say(page, snapshot_words_refusal(status));
    return 1;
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
    if (page->unknown) {
        dk_text_copy(out, cap, snapshot_words_refusal(page->unknown));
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
