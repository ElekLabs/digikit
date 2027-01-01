/* Host driver for the opened snapshot (opened_snapshot.c, knob_rows.c, knob_text.c) and for what changes a saved place (saved_place.c) over a fake runtime. A
   failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <dk/shared/keys.h>

#include "fake.h"

#include "../src/c/opened/knob_text.h"
#include "../src/c/opened/opened_snapshot.h"
#include "../src/c/snapshot/saved_place.h"

static opened_snapshot opened;

static knob at(uint32_t item, uint8_t track, int16_t target)
{
    return (knob){{1, item}, track, target, 0, 0};
}

static void store(uint8_t slot, const knob *knobs, int count)
{
    static knob_list list;
    knob_list_clear(&list);
    for (int i = 0; i < count; i++)
        assert(knob_list_put(&list, &knobs[i], KNOB_LIST_MAX) == 0);
    assert(snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static int held(uint8_t slot, uint32_t item, uint32_t track)
{
    static knob_list list;
    snapshot_store_load(&fake_calls, slot, &list);
    return knob_list_find(&list, (dk_param_id){1, item}, (uint8_t)track) >= 0;
}

static opened_answer send(uint32_t key, uint32_t flags)
{
    const dk_input_event e = {DK_INPUT_KEY, key, flags, 0, 0};
    return opened_snapshot_key(&opened, &e);
}

static opened_answer press(uint32_t key)
{
    return send(key, DK_INPUT_FLAG_DOWN);
}

static opened_answer release(uint32_t key)
{
    return send(key, 0);
}

/* The knob under the cursor is `item` of `track`. */
static void cursor_is(uint32_t item, uint32_t track)
{
    const int i = knob_rows_knob(&opened.rows, opened_snapshot_row(&opened));
    assert(i >= 0 && opened.knobs.knobs[i].id.item == item && opened.knobs.knobs[i].track == track);
}

static saved_place_seen see(uint8_t slot)
{
    saved_place_seen seen;
    assert(saved_place_see(&fake_calls, slot, &seen) == 0);
    return seen;
}

/* REMOVE of `gone` by who sees the place as it is now. */
static int32_t remove_now(uint8_t slot, const knob *gone)
{
    const saved_place_seen seen = see(slot);
    return saved_place_remove(&fake_calls, slot, &seen, gone);
}

static void open(uint8_t slot)
{
    opened_snapshot_open(&opened, &fake_calls, 0, slot);
}

static void list_by_track(void)
{
    /* saved in this order: track 5, track 1, track 2 */
    const knob knobs[] = {at(7, 4, 0x4000), at(3, 0, 0x2400), at(4, 0, 0x5a00), at(5, 1, -0x1800)};
    fake_reset();
    store(3, knobs, 4);
    open(3);
    /* by track, with a heading before each next one and none before the first */
    assert(opened.rows.count == 6 && opened.rows.knobs == 4);
    assert(knob_rows_heading(&opened.rows, 2) == 1 && knob_rows_heading(&opened.rows, 4) == 4);
    cursor_is(3, 0);
    press(DK_KEY_DOWN);
    cursor_is(4, 0);
    press(DK_KEY_DOWN);
    cursor_is(5, 1);
    assert(knob_rows_position(&opened.rows, opened_snapshot_row(&opened)) == 2);
    press(DK_KEY_UP);
    cursor_is(4, 0);
    assert(press(DK_KEY_TRIG(3)) == OPENED_PASS);
    assert(press(DK_KEY_NO) == OPENED_BACK);

    /* LEFT narrows to one track: NO leaves all, YES and RIGHT take the entry under the cursor */
    press(DK_KEY_LEFT);
    assert(opened.filter.open && opened.filter.count == 4 && opened.filter.row == 0);
    press(DK_KEY_DOWN);
    press(DK_KEY_DOWN);
    assert(opened_snapshot_shown_track(&opened) == 2);
    press(DK_KEY_NO);
    assert(!opened.filter.open && !opened.only && opened.rows.knobs == 4);
    press(DK_KEY_LEFT);
    press(DK_KEY_DOWN);
    press(DK_KEY_DOWN);
    press(DK_KEY_RIGHT);
    assert(opened.only == 2 && opened.rows.knobs == 1);
    cursor_is(5, 1);
    /* the kept track that loses its last knob shows all again */
    store(3, knobs, 3);
    opened_snapshot_load(&opened, &fake_calls);
    assert(!opened.only && opened.rows.knobs == 3);

    /* one track has nothing to narrow */
    store(4, knobs, 1);
    open(4);
    press(DK_KEY_LEFT);
    assert(!opened.filter.open);
}

static void knob_texts(void)
{
    knob_text text;
    fake_reset();
    knob_text_of(&fake_calls, &(knob){{1, 3}, 0, 0x2400, 0, 0}, &text);
    assert(!strcmp(text.name, "KNOB 3") && !strcmp(text.value, "36") && !text.state);
    knob_text_of(&fake_calls, &(knob){{1, 3}, 0, -0x1800, 0, 0}, &text);
    assert(!strcmp(text.value, "-24"));
    knob_text_of(&fake_calls, &(knob){{1, 3}, 0, -1, 0, 0}, &text);
    assert(!strcmp(text.value, "0"));
    fake.gone[3] = 1;
    knob_text_of(&fake_calls, &(knob){{1, 3}, 0, 0, 0, 0}, &text);
    assert(!strcmp(text.name, "UNKNOWN KNOB") && !strcmp(text.state, "MODULE NOT LOADED"));
    fake.other[3] = 1;
    knob_text_of(&fake_calls, &(knob){{1, 3}, 0, 0, 0, 0}, &text);
    assert(!strcmp(text.name, "KNOB 3") && !strcmp(text.state, "OTHER MACHINE"));
    fake.gone[3] = 0;
    fake.busy[3] = 1;
    knob_text_of(&fake_calls, &(knob){{1, 3}, 0, 0, 0, 0}, &text);
    assert(!strcmp(text.state, "CANNOT READ"));
}

/* REMOVE takes the knob under the cursor at the time the menu opened. */
static void menu_and_empty(void)
{
    const knob knobs[] = {at(3, 0, 100), at(4, 0, 200)};
    fake_reset();
    store(3, knobs, 2);
    open(3);
    press(DK_KEY_DOWN);
    press(DK_KEY_RIGHT);
    assert(opened.menu.open && opened.target.id.item == 4);
    press(DK_KEY_LEFT);
    assert(!opened.menu.open);
    press(DK_KEY_RIGHT);
    assert(press(DK_KEY_YES) == OPENED_TAKEN && opened.menu.open);
    assert(release(DK_KEY_YES) == OPENED_REMOVE && !opened.menu.open);
    /* a snapshot's key while YES is held in the menu: nothing is removed */
    press(DK_KEY_RIGHT);
    press(DK_KEY_YES);
    opened_snapshot_set_by_trig(&opened);
    assert(release(DK_KEY_YES) == OPENED_TAKEN);
    assert(saved_place_remove(&fake_calls, 3, &opened.seen, &opened.target) == 0);
    /* done: the place is not the one that was seen, so a repeat changes nothing */
    assert(saved_place_remove(&fake_calls, 3, &opened.seen, &opened.target) == DK_E_BUSY);
    opened_snapshot_load(&opened, &fake_calls);
    assert(held(3, 3, 0) && !held(3, 4, 0));
    cursor_is(3, 0);

    /* a place that holds another knob now, the one to remove unchanged; and the same knobs in another project */
    const saved_place_seen old = see(3);
    const knob other[] = {knobs[0], at(5, 0, 300)};
    store(3, other, 2);
    assert(saved_place_remove(&fake_calls, 3, &old, &knobs[0]) == DK_E_BUSY && held(3, 3, 0));
    const saved_place_seen here = see(3);
    fake.project++;
    assert(saved_place_remove(&fake_calls, 3, &here, &knobs[0]) == DK_E_BUSY && held(3, 3, 0));
    assert(saved_place_clear(&fake_calls, 3, &here) == DK_E_BUSY && held(3, 3, 0));
    assert(saved_place_replace(&fake_calls, 3, &here, &opened.knobs) == DK_E_BUSY && held(3, 5, 0));
    store(3, knobs, 1);

    /* the last knob leaves the place empty: YES at its release and RIGHT start EDIT, NO goes back */
    assert(remove_now(3, &knobs[0]) == 0);
    opened_snapshot_load(&opened, &fake_calls);
    uint32_t mark;
    assert(snapshot_store_mark(&fake_calls, 3, &mark) == 0 && mark == 0 && !opened.rows.count);
    assert(press(DK_KEY_RIGHT) == OPENED_EDIT);
    assert(press(DK_KEY_YES) == OPENED_TAKEN);
    assert(release(DK_KEY_YES) == OPENED_EDIT);
    press(DK_KEY_YES);
    opened_snapshot_set_by_trig(&opened);
    assert(release(DK_KEY_YES) == OPENED_TAKEN);
    assert(press(DK_KEY_NO) == OPENED_BACK);
}

/* A snapshot that is on: what leaves it goes back to the user's own value first. */
static void changes_while_on(void)
{
    const knob knobs[] = {at(3, 0, 100), at(4, 0, 200), at(5, 0, 300)};
    fake_reset();
    fake.values[3][0] = 1;
    fake.values[4][0] = 2;
    fake.values[5][0] = 3;
    store(3, knobs, 3);
    assert(snapshots_press(&fake_calls, 3).said == SNAPSHOTS_ON);

    /* a place or a way back that takes no write refuses the key: the places and the knobs stay as they were */
    saved_place_seen seen = see(3);
    fake.refuse_place = DK_E_BUSY;
    assert(saved_place_remove(&fake_calls, 3, &seen, &knobs[1]) == DK_E_BUSY);
    assert(saved_place_clear(&fake_calls, 3, &seen) == DK_E_BUSY);
    assert(fake.values[3][0] == 100 && fake.values[4][0] == 200 && held(3, 4, 0));
    fake.refuse_place = 0;

    /* a knob that the hand turned keeps the hand's value */
    fake.values[5][0] = 7;
    assert(remove_now(3, &knobs[2]) == 0);
    assert(fake.values[5][0] == 7 && fake.values[3][0] == 100 && !held(3, 5, 0));
    assert(remove_now(3, &knobs[1]) == 0);
    assert(fake.values[4][0] == 2 && fake.values[3][0] == 100);
    uint8_t on, broke;
    assert(snapshots_look(&fake_calls, &on, &broke) == 0 && on == 3);
    /* the last one: the snapshot is off and the place empty */
    assert(remove_now(3, &knobs[0]) == 0);
    assert(fake.values[3][0] == 1);
    assert(snapshots_look(&fake_calls, &on, &broke) == 0 && on == 0);

    /* CLEAR and PASTE put a snapshot that is on off; a project that takes no write leaves all as it is */
    store(3, knobs, 2);
    store(4, &knobs[2], 1);
    static knob_list other;
    assert(snapshot_store_load(&fake_calls, 4, &other) == 0);
    for (int paste = 0; paste < 2; paste++) {
        assert(snapshots_press(&fake_calls, 3).said == SNAPSHOTS_ON && fake.values[3][0] == 100);
        seen = see(3);
        fake.refuse = DK_E_SET_FULL;
        assert(saved_place_clear(&fake_calls, 3, &seen) == DK_E_SET_FULL);
        assert(fake.values[3][0] == 100 && held(3, 3, 0));
        fake.refuse = 0;
        assert((paste ? saved_place_replace(&fake_calls, 3, &seen, &other)
                      : saved_place_clear(&fake_calls, 3, &seen)) == 0);
        assert(fake.values[3][0] == 1 && fake.values[4][0] == 2);
        assert(snapshots_look(&fake_calls, &on, &broke) == 0 && on == 0);
        assert(!held(3, 3, 0) && held(3, 5, 0) == paste);
        store(3, knobs, 2);
    }

    /* C: what is on is not known: nothing changes */
    seen = see(3);
    fake.kit = 0;
    assert(saved_place_clear(&fake_calls, 3, &seen) == DK_E_BUSY && held(3, 3, 0));
}

int main(void)
{
    list_by_track();
    knob_texts();
    menu_and_empty();
    changes_while_on();
    return 0;
}
