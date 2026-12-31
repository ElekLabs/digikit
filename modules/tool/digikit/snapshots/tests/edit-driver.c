/* Host driver for the EDIT of a snapshot (edit.c, own_values.c) and its texts (snapshot_words.c) over a fake runtime. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include "fake.h"

#include "../src/c/snapshot_words.h"

static edit e;

#define V(item) fake.values[item][0]

static void keep(uint8_t slot, uint32_t item, int16_t target)
{
    static knob_list list;
    int broken;
    snapshot_store_load(&fake_calls, slot, &list, &broken);
    const knob k = {{1, item}, 0, target, 0};
    assert(knob_list_put(&list, &k) == 0 && snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static int saved_knobs(uint8_t slot)
{
    static knob_list list;
    int broken;
    snapshot_store_load(&fake_calls, slot, &list, &broken);
    return list.count;
}

static void start(void)
{
    edit_drop(&e, &fake_calls);
    fake_reset();
    V(3) = 10;
    V(4) = 20;
    V(5) = 30;
}

static void the_line_is(int quiet, int away, const char *words, const char *right)
{
    header_line line;
    snapshot_words_edit(&e, quiet, away, &line);
    assert(!strcmp(line.words, words) && !strcmp(line.right, right));
}

/* EDIT of an empty place: the kit's own values, also over a snapshot that was on; save keeps the turned knobs and gives the values back */
static void edit_of_an_empty_one(void)
{
    start();
    keep(1, 3, 100);
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON && V(3) == 100);
    assert(edit_begin(&e, &fake_calls, 2) == 0 && V(3) == 10 && snapshots_on(&fake_calls) == 0);
    the_line_is(0, 0, "EDIT 2: TURN KNOBS", "");
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_NOTHING);
    V(4) = 44;
    V(5) = 55;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_TURN);
    the_line_is(0, 0, "EDIT 2: 2 KNOBS", "YES: SAVE");
    the_line_is(1, 0, "YES: SAVE", "NO: CANCEL");
    /* a turn that no pass saw is saved too */
    fake.values[6][3] = 7;
    assert(edit_save(&e, &fake_calls) == 0 && !e.slot && !fake.blocks);
    assert(V(3) == 10 && V(4) == 20 && V(5) == 30 && fake.values[6][3] == 0);
    assert(saved_knobs(2) == 3 && snapshots_on(&fake_calls) == 0 && !snapshots_broke(&fake_calls));
}

/* EDIT of a saved one sets it; what is turned changes or adds, and cancel saves nothing */
static void edit_of_a_saved_one(void)
{
    start();
    keep(1, 3, 100);
    assert(edit_begin(&e, &fake_calls, 1) == 0 && V(3) == 100 && e.taken.count == 1);
    the_line_is(0, 0, "EDIT 1: 1 KNOB", "YES: SAVE");
    V(3) = 101;
    V(4) = 44;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_TURN && e.taken.count == 2);
    assert(edit_cancel(&e, &fake_calls) == 0 && V(3) == 10 && V(4) == 20);
    assert(saved_knobs(1) == 1 && !snapshots_broke(&fake_calls));

    assert(edit_begin(&e, &fake_calls, 1) == 0);
    V(3) = 101;
    assert(edit_save(&e, &fake_calls) == 0 && V(3) == 10);
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON && V(3) == 101);
}

/* a snapshot without knobs is not saved */
static void yes_with_no_turn(void)
{
    start();
    assert(edit_begin(&e, &fake_calls, 2) == 0 && edit_save(&e, &fake_calls) == 0);
    assert(!saved_knobs(2) && !snapshots_broke(&fake_calls) && !fake.blocks);
}

/* another pattern: nothing is compared or written, also not by save or cancel */
static void another_pattern(void)
{
    start();
    fake.pattern = 16 * 1 + 4; /* B05 */
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    V(4) = 44;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_TURN);
    fake.kit = 200;
    fake.sets = 0;
    V(4) = 77;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_AWAY);
    the_line_is(0, 1, "EDIT 2: GO TO B05", "");
    assert(edit_save(&e, &fake_calls) == DK_E_STATE && edit_cancel(&e, &fake_calls) == DK_E_STATE);
    assert(!fake.sets && V(4) == 77 && e.slot == 2);
    fake.kit = 100;
    V(4) = 44;
    assert(edit_cancel(&e, &fake_calls) == 0 && V(4) == 20);
}

/* a power cut, an unload: the project holds the way back, the page finds it, and putting back gives the kit's own values */
static void a_break_loses_nothing(void)
{
    start();
    keep(1, 3, 100);
    assert(edit_begin(&e, &fake_calls, 1) == 0);
    V(4) = 44;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_TURN);
    edit_drop(&e, &fake_calls);
    assert(!fake.blocks && snapshots_broke(&fake_calls) == 1 && snapshots_on(&fake_calls) == 0);
    snapshots_settle(&fake_calls);
    assert(V(3) == 100 && V(4) == 44);
    assert(snapshots_off(&fake_calls) == 0 && V(3) == 10 && V(4) == 20);
    assert(!snapshots_broke(&fake_calls));

    /* a break with no knob turned leaves nothing to offer */
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    edit_drop(&e, &fake_calls);
    assert(!snapshots_broke(&fake_calls));
    snapshots_settle(&fake_calls);
    assert(fake_load("w100", &(char[64]){0}, 64) == DK_E_SET_NOKEY);
}

/* another project came: EDIT ends and writes nothing */
static void another_project(void)
{
    start();
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    V(4) = 44;
    edit_watch(&e, &fake_calls);
    memset(fake.settings, 0, sizeof fake.settings);
    fake.sets = 0;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_GONE && !e.slot && !fake.sets && !fake.blocks);
}

/* refusals leave the knobs and the snapshot that is on as they were */
static void refusals(void)
{
    start();
    keep(1, 3, 100);
    fake.recording = 1;
    assert(edit_begin(&e, &fake_calls, 1) == DK_E_STATE && V(3) == 10 && !fake.sets);
    fake.recording = 0;
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON);
    fake.no_memory = 1;
    assert(edit_begin(&e, &fake_calls, 2) == DK_E_NOMEM);
    assert(V(3) == 100 && snapshots_on(&fake_calls) == 1 && !e.slot);
    start();
    fake.refuse = DK_E_SET_OFF;
    assert(edit_begin(&e, &fake_calls, 2) == DK_E_SET_OFF && !fake.blocks && !e.slot);
}

/* the knob after the 48th goes back at once, and a full project keeps the EDIT */
static void limits(void)
{
    start();
    fake.knobs = 60;
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    for (uint32_t item = 10; item < 58; item++)
        fake.values[item][0] = 1;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_TURN && e.taken.count == 48);
    /* the selected track is compared in every pass: the 49th is refused, the 48th still changes */
    V(3) = 99;
    fake.values[10][0] = 2;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_MAX);
    assert(V(3) == 10 && e.taken.count == 48 && fake.values[10][0] == 2);

    fake.refuse = DK_E_SET_FULL;
    assert(edit_save(&e, &fake_calls) == DK_E_SET_FULL && e.slot == 2);
    fake.refuse = 0;
    assert(edit_save(&e, &fake_calls) == 0 && saved_knobs(2) == 48 && fake.values[10][0] == 0);
}

/* the device's knobs are listed once, also the one that only a later track starts with */
static void knobs_of_the_device(void)
{
    start();
    fake.device = 1;
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    /* the items 1 to 8 of the module and 20 to 25 of the device, on each of the 16 tracks */
    assert(e.own.first[1] == 14 && e.own.first[16] == 16 * 14);
    fake.values[20][1] = 3;
    fake.selected = 1;
    assert(edit_watch(&e, &fake_calls) == EDIT_SEEN_TURN && e.taken.count == 1);
    assert(edit_cancel(&e, &fake_calls) == 0 && !fake.values[20][1] && !fake.blocks);
}

int main(void)
{
    knobs_of_the_device();
    edit_of_an_empty_one();
    edit_of_a_saved_one();
    yes_with_no_turn();
    another_pattern();
    a_break_loses_nothing();
    another_project();
    refusals();
    limits();
    return 0;
}
