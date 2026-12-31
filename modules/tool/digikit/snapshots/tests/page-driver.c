/* Host driver for the page of the 16 snapshots (snapshot_page.c) over a fake runtime. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <dk/shared/keys.h>

#include "fake.h"

#include "../src/c/snapshot_page.h"

static void keep(uint8_t slot, uint32_t item)
{
    static knob_list list;
    int broken;
    snapshot_store_load(&fake_calls, slot, &list, &broken);
    const knob k = {{1, item}, 0, 100, 0};
    assert(knob_list_put(&list, &k) == 0 && snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static enum snapshot_page_answer tap(snapshot_page *page, uint32_t key)
{
    const dk_input_event e = {DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN, 0, 0};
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

    /* a setting that is no snapshot */
    assert(fake_save("s7", "x", 1) == 0);
    snapshot_page_load(&page, &fake_calls);
    tap(&page, DK_KEY_TRIG(7));
    line_is(&page, "7: CANNOT READ");
    return 0;
}
