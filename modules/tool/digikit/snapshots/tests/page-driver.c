/* Host driver for the page of the 16 snapshots (snapshot_page.c) over a fake runtime. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <dk/shared/keys.h>

#include "fake.h"

#include "../src/c/page/snapshot_page.h"

static void keep(uint8_t slot, uint32_t item)
{
    static knob_list list;
    assert(snapshot_store_load(&fake_calls, slot, &list) == 0);
    const knob k = {{1, item}, 0, 100, 0};
    assert(knob_list_put(&list, &k) == 0 && snapshot_store_keep(&fake_calls, slot, &list) == 0);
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
    snapshot_page_open(&page, &fake_calls);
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
    snapshot_page_open(&page, &fake_calls);
    assert(page.on == 3 && page.cursor == 3);
    line_is(&page, "3: 2 KNOBS, ON");
    fake.kit = 200;
    snapshot_page_load(&page, &fake_calls);
    assert(page.on == 0);
    line_is(&page, "3: 2 KNOBS");

    /* YES sets at its release, and not when a snapshot's key came while it was held */
    assert(tap(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_SET);
    tap(&page, DK_KEY_YES);
    snapshot_page_chord(&page, 5);
    assert(page.cursor == 5 && lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);
    /* a release with no press: the key that opened the page */
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);

    /* RIGHT opens the menu: NO and LEFT close it, YES is EDIT, and no key moves the cursor under it */
    tap(&page, DK_KEY_RIGHT);
    assert(page.menu);
    tap(&page, DK_KEY_TRIG(9));
    assert(page.cursor == 5 && tap(&page, DK_KEY_NO) == SNAPSHOT_PAGE_TAKEN && !page.menu);
    tap(&page, DK_KEY_RIGHT);
    assert(tap(&page, DK_KEY_YES) == SNAPSHOT_PAGE_EDIT && !page.menu);
    assert(lift(&page, DK_KEY_YES) == SNAPSHOT_PAGE_TAKEN);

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
    snapshot_page_open(&page, &fake_calls);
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
    return 0;
}
