/* Host driver for the screens of the module's view (snapshot_screens.c, clip_keys.c) over a fake runtime. A failed check aborts. */
#undef NDEBUG
#include <assert.h>
#include <dk/shared/keys.h>

#include "fake.h"

#include "../src/c/morph/morph_blend.h"
#include "../src/c/page/snapshot_screens.h"

static morph morphing;
static snapshot_screens screens;

static screens_answer send(uint32_t key, uint32_t flags)
{
    const dk_input_event e = {DK_INPUT_KEY, key, flags, 0, 0};
    return snapshot_screens_key(&screens, &fake_calls, 0, &e);
}

static screens_answer tap(uint32_t key)
{
    send(key, DK_INPUT_FLAG_DOWN);
    return send(key, 0);
}

static void store(uint8_t slot, uint32_t first, uint32_t last)
{
    static knob_list list;
    knob_list_clear(&list);
    for (uint32_t item = first; item <= last; item++)
        assert(knob_list_put(&list, &(knob){{1, item}, 0, (int16_t)(100 * item), 0, 0},
                             KNOB_LIST_MAX) == 0);
    assert(snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static uint32_t mark_of(uint8_t slot)
{
    uint32_t mark;
    assert(snapshot_store_mark(&fake_calls, slot, &mark) == 0);
    return mark;
}

/* FUNC + REC, STOP and PLAY: each event of them is the module's, on every screen; also when FUNC goes up first. */
static void chords_are_taken(void)
{
    static const uint32_t keys[] = {DK_KEY_RECORD, DK_KEY_STOP, DK_KEY_PLAY};
    for (int i = 0; i < 3; i++) {
        assert(send(keys[i], DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC).what == SCREENS_TAKEN);
        assert(send(keys[i], DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_REPEAT).what == SCREENS_TAKEN);
        assert(send(keys[i], 0).what == SCREENS_TAKEN);
        /* without FUNC the key is the firmware's */
        assert(send(keys[i], DK_INPUT_FLAG_DOWN).what == SCREENS_PASS);
        assert(send(keys[i], 0).what == SCREENS_PASS);
    }
}

static void chord(uint32_t key)
{
    send(key, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC);
    send(key, DK_INPUT_FLAG_FUNC);
}

/* SET A and SET B in the menu of the page, then the page of MORPH: a turn moves the parameter, YES puts MORPH off, NO goes back. */
static void morph_from_the_menu(void)
{
    morph_page_words words;
    const dk_input_event turn = {DK_INPUT_ENCODER, 0, 0, 5, 0};
    fake_reset();
    memset(&morphing, 0, sizeof morphing);
    fake.values[3][0] = 10;
    store(1, 3, 3);
    store(2, 4, 4);
    snapshot_screens_init(&screens, &morphing);
    snapshot_screens_open(&screens, &fake_calls);
    /* EDIT, SET A: one row down */
    tap(DK_KEY_RIGHT);
    send(DK_KEY_DOWN, DK_INPUT_FLAG_DOWN);
    tap(DK_KEY_YES);
    assert(screens.page.a == 1 && screens.page.b == 0);
    tap(DK_KEY_TRIG(2));
    tap(DK_KEY_RIGHT);
    send(DK_KEY_DOWN, DK_INPUT_FLAG_DOWN);
    send(DK_KEY_DOWN, DK_INPUT_FLAG_DOWN);
    tap(DK_KEY_YES);
    assert(screens.page.a == 1 && screens.page.b == 2);
    /* MORPH: the fourth row */
    tap(DK_KEY_RIGHT);
    for (int i = 0; i < 3; i++)
        send(DK_KEY_DOWN, DK_INPUT_FLAG_DOWN);
    tap(DK_KEY_YES);
    assert(screens.morphing.open && screens.morphing.knobs_a == 1 && screens.morphing.knobs_b == 1);
    morph_page_say(&screens.morphing, &words);
    assert(words.position == -1 && !strcmp(words.value, "OFF") &&
           !strcmp(words.hint, "TURN ANY KNOB"));
    morph_pass(&morphing, &fake_calls, 0);
    snapshot_screens_key(&screens, &fake_calls, 0, &turn);
    assert(morphing.value == 5 * MORPH_STEP);
    morph_pass(&morphing, &fake_calls, 0);
    snapshot_screens_follow(&screens, &fake_calls);
    morph_page_say(&screens.morphing, &words);
    assert(words.position == 5 && !strcmp(words.value, "5") && !strcmp(words.hint, "YES: OFF"));
    assert(fake.values[3][0] != 10);
    /* copy, paste and clear are not for this page, but stay the module's */
    const uint32_t held = mark_of(1);
    chords_are_taken();
    assert(mark_of(1) == held && screens.morphing.open);
    tap(DK_KEY_YES);
    assert(fake.values[3][0] == 10 && !screens.morphing.on);
    assert(send(DK_KEY_NO, DK_INPUT_FLAG_DOWN).what == SCREENS_TAKEN && !screens.morphing.open);
}

int main(void)
{
    fake_reset();
    store(3, 3, 4);
    snapshot_screens_init(&screens, &morphing);
    snapshot_screens_open(&screens, &fake_calls);
    /* on the page they act on the place: here an empty one */
    tap(DK_KEY_TRIG(9));
    chords_are_taken();
    tap(DK_KEY_TRIG(3));

    /* the opened snapshot and its empty place: the same rule, and nothing is done */
    assert(tap(DK_KEY_YES).what == SCREENS_TAKEN && screens.opened.slot == 3);
    const uint32_t held = mark_of(3);
    chords_are_taken();
    assert(mark_of(3) == held && screens.opened.rows.knobs == 2);

    /* REMOVE: at the release of YES, from the place as shown; a refusal stands in the heading */
    tap(DK_KEY_RIGHT);
    fake.refuse_place = DK_E_SET_FULL;
    tap(DK_KEY_YES);
    assert(!strcmp(screens.opened.said, "PROJECT FULL") && mark_of(3) == held);
    fake.refuse_place = 0;
    tap(DK_KEY_RIGHT);
    tap(DK_KEY_YES);
    assert(!screens.opened.said[0] && screens.opened.rows.knobs == 1);

    /* another thing in the opened place, another project: the screen reads again, and the menu that was open is gone */
    tap(DK_KEY_RIGHT);
    store(3, 5, 7);
    snapshot_screens_follow(&screens, &fake_calls);
    assert(!screens.opened.menu.open && screens.opened.rows.knobs == 3);
    tap(DK_KEY_RIGHT);
    fake.project++;
    snapshot_screens_follow(&screens, &fake_calls);
    assert(!screens.opened.menu.open && screens.opened.seen.project == fake.project);

    /* a write that comes before the screen read again is refused */
    tap(DK_KEY_RIGHT);
    fake.project++;
    const uint32_t three = mark_of(3);
    tap(DK_KEY_YES);
    assert(!strcmp(screens.opened.said, "BUSY, TRY AGAIN") && mark_of(3) == three);

    /* NO goes back to the page, and NO there closes; EDIT of an empty place names its slot */
    assert(send(DK_KEY_NO, DK_INPUT_FLAG_DOWN).what == SCREENS_TAKEN && !screens.opened.slot);
    send(DK_KEY_NO, 0);
    tap(DK_KEY_TRIG(9));
    const screens_answer edit = tap(DK_KEY_YES);
    assert(edit.what == SCREENS_EDIT && edit.slot == 9);
    assert(send(DK_KEY_NO, DK_INPUT_FLAG_DOWN).what == SCREENS_CLOSE);

    /* copy, paste and clear by their chords */
    tap(DK_KEY_TRIG(3));
    chord(DK_KEY_RECORD);
    tap(DK_KEY_TRIG(4));
    chord(DK_KEY_STOP);
    assert(mark_of(4) == mark_of(3));
    chord(DK_KEY_PLAY);
    assert(mark_of(4) == 0);

    /* the place is written and the way back takes no write: the line says what is true */
    send(DK_KEY_NO, DK_INPUT_FLAG_DOWN);
    send(DK_KEY_NO, 0);
    store(3, 3, 4);
    snapshot_screens_follow(&screens, &fake_calls);
    assert(snapshots_press(&fake_calls, 3).said == SNAPSHOTS_ON);
    snapshot_screens_open(&screens, &fake_calls);
    fake.refuse_way_back = DK_E_SET_FULL;
    chord(DK_KEY_PLAY);
    fake.refuse_way_back = 0;
    char line[SNAPSHOT_LINE_BYTES];
    snapshot_page_line(&screens.page, line);
    assert(!strcmp(line, "SNAPSHOT 3 STILL ON"));
    /* the place is empty, no knob moved, and the key of the snapshot gives the user's own values back */
    assert(mark_of(3) == 0 && fake.values[3][0] == 300 && fake.values[4][0] == 400);
    assert(snapshots_press(&fake_calls, 3).said == SNAPSHOTS_OFF);
    assert(!fake.values[3][0] && !fake.values[4][0]);

    /* a snapshot's key on the opened screen: its heading says what it did */
    store(3, 3, 4);
    snapshot_screens_open(&screens, &fake_calls);
    tap(DK_KEY_TRIG(3));
    tap(DK_KEY_YES);
    const snapshots_answer answer = {SNAPSHOTS_ON, 3, 0, 0};
    snapshot_screens_answered(&screens, &fake_calls, &answer);
    assert(!strcmp(screens.opened.said, "SNAPSHOT 3 ON"));

    /* EDIT of a project that was never saved is said on the screen that asked */
    assert(snapshot_screens_edit_refused(&screens, DK_E_SET_OFF));
    assert(!strcmp(screens.opened.said, "SAVE PROJECT FIRST"));
    assert(!snapshot_screens_edit_refused(&screens, 0));
    morph_from_the_menu();
    return 0;
}
