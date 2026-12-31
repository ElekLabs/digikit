/* Host driver for the page of the 16 snapshots (snapshot_page.c) over a fake runtime. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <dk/shared/keys.h>

#include "fake.h"

#include "../src/c/page/page_changes.h"
#include "../src/c/page/page_menu.h"

static void keep(uint8_t slot, uint32_t item)
{
    static knob_list list;
    assert(snapshot_store_load(&fake_calls, slot, &list) == 0);
    const knob k = {{1, item}, 0, 100, 0};
    assert(knob_list_put(&list, &k) == 0 && snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static snapshot_clipboard clipboard;

/* A press with FUNC held. */
static enum snapshot_page_answer func(snapshot_page *page, uint32_t key)
{
    const dk_input_event e = {DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC, 0, 0};
    return snapshot_page_key(page, &e);
}

/* The items of the open menu are `want`. */
static void menu_is(const snapshot_page *page, const char *want)
{
    char all[64] = "";
    assert(page->menu.open);
    for (int i = 0; i < page->menu.count; i++)
        strcat(strcat(all, i ? " " : ""), page_menu_labels[page->menu.item[i]]);
    assert(!strcmp(all, want));
}

static uint32_t mark_of(uint8_t slot)
{
    uint32_t mark;
    assert(snapshot_store_mark(&fake_calls, slot, &mark) == 0);
    return mark;
}

static enum snapshot_page_answer tap(snapshot_page *page, uint32_t key)
{
    const dk_input_event e = {DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN, 0, 0};
    return snapshot_page_key(page, &e);
}

static enum snapshot_page_answer lift(snapshot_page *page, uint32_t key)
{
    const dk_input_event e = {DK_INPUT_KEY, key, 0, 0, 0};
    return snapshot_page_key(page, &e);
}

static void line_is(const snapshot_page *page, const char *want)
{
    char line[SNAPSHOT_LINE_BYTES];
    snapshot_page_line(page, line);
    assert(!strcmp(line, want));
}

int main(void)
{
    static snapshot_page page;

    fake_reset();
    snapshot_page_open(&page, &fake_calls, &clipboard);
    assert(page.cursor == 1 && !page.saved && !page.on);
    line_is(&page, "NO SNAPSHOTS");

    keep(3, 3);
    keep(3, 4);
    keep(5, 3);
    snapshot_page_load(&page, &fake_calls);
    assert(page.saved == ((1u << 2) | (1u << 4)));
    line_is(&page, "1: EMPTY");
    assert(tap(&page, DK_KEY_TRIG(3)) == SNAPSHOT_PAGE_TAKEN);
    line_is(&page, "3: 2 KNOBS");
    tap(&page, DK_KEY_DOWN);
    tap(&page, DK_KEY_DOWN);
    line_is(&page, "5: 1 KNOB");

    /* the cursor stays on the grid */
    tap(&page, DK_KEY_TRIG(16));
    tap(&page, DK_KEY_DOWN);
    assert(page.cursor == 16);
    tap(&page, DK_KEY_TRIG(1));
    tap(&page, DK_KEY_UP);
    assert(page.cursor == 1);
    assert(tap(&page, DK_KEY_NO) == SNAPSHOT_PAGE_CLOSE);
    assert(tap(&page, DK_KEY_FUNC) == SNAPSHOT_PAGE_PASS);

    /* on: the page opens on it, and another pattern's kit shows none on */
    assert(snapshots_press(&fake_calls, 3).said == SNAPSHOTS_ON);
    snapshot_page_open(&page, &fake_calls, &clipboard);
    assert(page.on == 3 && page.cursor == 3);
    line_is(&page, "3: 2 KNOBS, ON");
    fake.kit = 200;
    snapshot_page_load(&page, &fake_calls);
    assert(page.on == 0);
    line_is(&page, "3: 2 KNOBS");

    /* YES opens a saved place and starts EDIT of an empty one, at its release, and neither when a snapshot's key came while it was held */
    tap(&page, DK_KEY_TRIG(3));
    assert(tap(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_OPEN);
    tap(&page, DK_KEY_TRIG(4));
    tap(&page, DK_KEY_YES);
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_EDIT);
    tap(&page, DK_KEY_YES);
    snapshot_page_chord(&page, 5);
    assert(page.cursor == 5 && lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);
    /* a release with no press: the key that opened the page */
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);

    /* the menu has what the place can do: NO and LEFT close it, and no key moves the cursor under it */
    tap(&page, DK_KEY_RIGHT);
    menu_is(&page, "EDIT COPY CLEAR");
    tap(&page, DK_KEY_TRIG(9));
    assert(page.cursor == 5 && tap(&page, DK_KEY_NO) == SNAPSHOT_PAGE_TAKEN && !page.menu.open);
    tap(&page, DK_KEY_RIGHT);
    assert(tap(&page, DK_KEY_YES) == SNAPSHOT_PAGE_EDIT && !page.menu.open);
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);
    tap(&page, DK_KEY_TRIG(4));
    tap(&page, DK_KEY_RIGHT);
    menu_is(&page, "EDIT");
    tap(&page, DK_KEY_LEFT);

    /* FUNC + REC, STOP and PLAY copy, paste and clear; the release too is kept from the firmware; without FUNC the keys are the firmware's */
    assert(tap(&page, DK_KEY_PLAY) == SNAPSHOT_PAGE_PASS);
    assert(func(&page, DK_KEY_RECORD) == SNAPSHOT_PAGE_COPY);
    assert(func(&page, DK_KEY_STOP) == SNAPSHOT_PAGE_PASTE);
    assert(func(&page, DK_KEY_PLAY) == SNAPSHOT_PAGE_CLEAR);
    const dk_input_event up = {DK_INPUT_KEY, DK_KEY_PLAY, DK_INPUT_FLAG_FUNC, 0, 0};
    assert(snapshot_page_key(&page, &up) == SNAPSHOT_PAGE_TAKEN);

    /* nothing copied: PASTE says so and writes nothing; an empty place has nothing to copy or clear */
    snapshot_page_paste(&page, &fake_calls);
    line_is(&page, "NOTHING TO PASTE");
    snapshot_page_copy(&page, &fake_calls);
    snapshot_page_clear(&page, &fake_calls);
    assert(!snapshot_clipboard_full(&clipboard) && mark_of(4) == 0);

    /* COPY of 3, PASTE on the empty 4 and on the saved 5, CLEAR of 4 */
    tap(&page, DK_KEY_TRIG(3));
    snapshot_page_copy(&page, &fake_calls);
    line_is(&page, "COPY SNAPSHOT 3");
    tap(&page, DK_KEY_TRIG(4));
    tap(&page, DK_KEY_RIGHT);
    menu_is(&page, "EDIT PASTE");
    tap(&page, DK_KEY_DOWN);
    assert(tap(&page, DK_KEY_YES) == SNAPSHOT_PAGE_PASTE);
    snapshot_page_paste(&page, &fake_calls);
    line_is(&page, "PASTE SNAPSHOT 4");
    assert(mark_of(4) == mark_of(3) && page.knobs[3] == 2);
    tap(&page, DK_KEY_TRIG(5));
    tap(&page, DK_KEY_RIGHT);
    menu_is(&page, "EDIT COPY PASTE CLEAR");
    tap(&page, DK_KEY_NO);
    snapshot_page_paste(&page, &fake_calls);
    assert(mark_of(5) == mark_of(3));
    tap(&page, DK_KEY_TRIG(4));
    snapshot_page_clear(&page, &fake_calls);
    line_is(&page, "CLEAR SNAPSHOT 4");
    assert(mark_of(4) == 0 && !(page.saved & (1u << 3)));
    snapshot_page_clear(&page, &fake_calls);
    assert(mark_of(4) == 0);

    /* a write names what the page showed: a place that holds another thing now is left as it is */
    tap(&page, DK_KEY_TRIG(5));
    keep(5, 8);
    const uint32_t held = mark_of(5);
    snapshot_page_clear(&page, &fake_calls);
    line_is(&page, "BUSY, TRY AGAIN");
    assert(mark_of(5) == held);

    /* a refused write says why, and the place stays */
    fake.refuse = DK_E_SET_FULL;
    tap(&page, DK_KEY_TRIG(5));
    snapshot_page_paste(&page, &fake_calls);
    line_is(&page, "PROJECT FULL");
    assert(mark_of(5) == held);
    fake.refuse = 0;

    /* words stand in place of the line until the next key */
    snapshot_page_say(&page, "SAVE PROJECT FIRST");
    line_is(&page, "SAVE PROJECT FIRST");
    tap(&page, DK_KEY_TRIG(1));
    line_is(&page, "1: EMPTY");

    /* an EDIT that broke off: the page offers to put it back, and YES takes the offer */
    way_back back;
    way_back_clear(&back);
    back.slot = 3;
    back.edit = 1;
    assert(knob_list_put(&back.knobs, &(knob){{1, 9}, 0, 5, 1}) == 0);
    assert(snapshot_store_keep_way_back(&fake_calls, fake.kit, &back) == 0);
    snapshot_page_open(&page, &fake_calls, &clipboard);
    assert(page.broke == 3 && !page.on);
    line_is(&page, "YES: PUT BACK EDIT 3");
    tap(&page, DK_KEY_YES);
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_PUT_BACK);
    snapshot_page_put_back(&page, &fake_calls);
    assert(!page.broke && !page.said[0]);

    /* C: what is on is not known: the line says why, and so does a put back */
    fake.unreadable = DK_E_BUSY;
    snapshot_page_load(&page, &fake_calls);
    line_is(&page, "BUSY, TRY AGAIN");
    snapshot_page_put_back(&page, &fake_calls);
    line_is(&page, "BUSY, TRY AGAIN");
    fake.unreadable = 0;

    /* a snapshot's key on the open page: the cursor goes there; the line says what the place cannot */
    const snapshots_answer answer = {SNAPSHOTS_REFUSED, 5, 0, DK_E_SET_FULL};
    snapshot_page_answered(&page, &fake_calls, &answer);
    assert(page.cursor == 5);
    line_is(&page, "PROJECT FULL");

    /* EDIT of a project that was never saved says so on the page; other answers leave it */
    assert(snapshot_page_edit_refused(&page, DK_E_SET_OFF));
    line_is(&page, "SAVE PROJECT FIRST");
    assert(!snapshot_page_edit_refused(&page, 0) && !snapshot_page_edit_refused(&page, DK_E_BUSY));

    /* a setting that is no snapshot */
    assert(fake_save("s7", "x", 1) == 0);
    snapshot_page_load(&page, &fake_calls);
    tap(&page, DK_KEY_TRIG(7));
    line_is(&page, "7: CANNOT READ");
    /* YES does nothing on it; CLEAR frees the place */
    tap(&page, DK_KEY_YES);
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);
    tap(&page, DK_KEY_RIGHT);
    menu_is(&page, "EDIT PASTE CLEAR");
    tap(&page, DK_KEY_NO);
    snapshot_page_clear(&page, &fake_calls);
    assert(mark_of(7) == 0 && !page.broken);
    return 0;
}
