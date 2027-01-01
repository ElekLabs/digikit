/* Host driver for the EDIT of a snapshot (edit.c, own_values.c) and its texts (snapshot_words.c) over a fake runtime. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include "fake.h"

#include "../src/c/edit/edit_session.h"

static edit_session session;
#define e session.edit

static int keys;
static header_line noted;

static int32_t keys_take(void)
{
    keys = 1;
    return 0;
}

static void keys_give(void)
{
    keys = 0;
}

static void note(const header_line *line)
{
    noted = *line;
}

static const edit_session_ports ports = {keys_take, keys_give, note};

#define V(item) fake.values[item][0]

static void keep(uint8_t slot, uint32_t item, int16_t target)
{
    static knob_list list;
    assert(snapshot_store_load(&fake_calls, slot, &list) == 0);
    const knob k = {{1, item}, 0, target, 0, 0};
    assert(knob_list_put(&list, &k, KNOB_LIST_MAX) == 0 &&
           snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static int saved_knobs(uint8_t slot)
{
    static knob_list list;
    assert(snapshot_store_load(&fake_calls, slot, &list) == 0);
    return list.count;
}

static void start(void)
{
    edit_session_drop(&session);
    fake_reset();
    edit_session_init(&session, &fake_calls, &ports);
    V(3) = 10;
    V(4) = 20;
    V(5) = 30;
}

/* The words of the line after `passes` passes of the timer. */
static void the_line_is(int passes, const char *words, const char *right)
{
    header_line line;
    for (int i = 0; i < passes; i++)
        assert(edit_session_pass(&session, &line));
    assert(!strcmp(line.words, words) && !strcmp(line.right, right));
}

static uint8_t on(void)
{
    uint8_t slot, broke;
    assert(snapshots_look(&fake_calls, &slot, &broke) == 0);
    return slot;
}

static uint8_t broke(void)
{
    uint8_t slot, left;
    assert(snapshots_look(&fake_calls, &slot, &left) == 0);
    return left;
}

/* one pass of EDIT after one knob was turned */
static edit_seen turn(uint32_t item, uint32_t track, int16_t value)
{
    fake.values[item][track] = value;
    fake.selected = (int32_t)track;
    return edit_pass(&e, &fake_calls);
}

/* EDIT of an empty place: the kit's own values, also over a snapshot that was on; save keeps the turned knobs and gives the values back */
static void edit_of_an_empty_one(void)
{
    start();
    keep(1, 3, 100);
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON && V(3) == 100);
    assert(edit_session_begin(&session, 2) == 0 && keys && V(3) == 10 && on() == 0);
    the_line_is(1, "EDIT 2: TURN KNOBS", "");
    V(4) = 44;
    V(5) = 55;
    the_line_is(1, "EDIT 2: 2 KNOBS", "YES: SAVE");
    the_line_is(40, "YES: SAVE", "NO: CANCEL");
    /* a turn that no pass saw is saved too */
    fake.values[6][3] = 7;
    edit_session_yes_down(&session);
    assert(edit_session_yes_up(&session) == 0 && !e.slot && !keys && !fake.blocks);
    assert(!strcmp(noted.words, "SNAPSHOT 2 SAVED"));
    assert(V(3) == 10 && V(4) == 20 && V(5) == 30 && fake.values[6][3] == 0);
    assert(saved_knobs(2) == 3 && on() == 0 && !broke());
}

/* EDIT of a saved one sets it; what is turned changes or adds, and NO saves nothing */
static void edit_of_a_saved_one(void)
{
    start();
    keep(1, 3, 100);
    assert(edit_session_begin(&session, 1) == 0 && V(3) == 100 && e.taken.count == 1);
    the_line_is(1, "EDIT 1: 1 KNOB", "YES: SAVE");
    assert(turn(3, 0, 101) == EDIT_SEEN_TURN && turn(4, 0, 44) == EDIT_SEEN_TURN &&
           e.taken.count == 2);
    assert(edit_session_no_up(&session) == 0 && V(3) == 10 && V(4) == 20 && !keys);
    assert(saved_knobs(1) == 1 && !broke());

    assert(edit_session_begin(&session, 1) == 0);
    V(3) = 101;
    assert(edit_save(&e, &fake_calls) == 0 && V(3) == 10);
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON && V(3) == 101);
}

/* a snapshot without knobs is not saved */
static void yes_with_no_turn(void)
{
    start();
    assert(edit_begin(&e, &fake_calls, 2) == 0 && edit_save(&e, &fake_calls) == 0);
    assert(!saved_knobs(2) && !broke() && !fake.blocks);
}

/* however many knobs change at once, they are the snapshot's */
static void a_burst_is_the_snapshots(void)
{
    start();
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    for (uint32_t item = 1; item < 9; item++)
        fake.values[item][0] = (int16_t)(60 + item);
    assert(edit_pass(&e, &fake_calls) == EDIT_SEEN_TURN && e.taken.count == 8);
    assert(edit_cancel(&e, &fake_calls) == 0 && V(3) == 10 && V(4) == 20 && !fake.blocks);
}

/* E: a new sound ends EDIT: the other tracks' turns go back, its track is left alone, nothing is saved */
static void a_new_sound_ends_it(void)
{
    start();
    assert(edit_session_begin(&session, 2) == 0);
    assert(turn(4, 0, 44) == EDIT_SEEN_TURN && turn(4, 1, 45) == EDIT_SEEN_TURN);
    fake.sound[0] = 7;
    V(4) = 90;
    header_line line;
    assert(!edit_session_pass(&session, &line) && !e.slot && !keys && !fake.blocks);
    assert(!strcmp(noted.words, "EDIT ENDED: NEW SOUND"));
    assert(V(4) == 90 && !fake.values[4][1] && !saved_knobs(2) && !on() && !broke());
}

/* E: an EDIT that could not end at the new sound writes nothing by YES or NO, and ends at a later pass */
static void a_new_sound_that_could_not_end_it(void)
{
    start();
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    assert(turn(4, 0, 44) == EDIT_SEEN_TURN);
    fake.sound[0] = 7;
    V(4) = 90;
    fake.refuse = DK_E_BUSY;
    assert(edit_pass(&e, &fake_calls) == EDIT_SEEN_NOTHING && e.slot == 2);
    fake.refuse = 0;
    assert(edit_save(&e, &fake_calls) == DK_E_BUSY && edit_cancel(&e, &fake_calls) == DK_E_BUSY);
    assert(V(4) == 90 && !saved_knobs(2));
    assert(edit_pass(&e, &fake_calls) == EDIT_SEEN_SOUND && !e.slot && V(4) == 90 && !fake.blocks);
}

/* E: a replaced sound ends EDIT also when its mark is the same: YES and NO write nothing over it, and its marks are taken */
static void a_replaced_sound_ends_it(void)
{
    start();
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    assert(turn(4, 0, 44) == EDIT_SEEN_TURN && turn(4, 1, 45) == EDIT_SEEN_TURN);
    fake.replaced[0] = 1;
    fake.refuse = DK_E_BUSY;
    assert(edit_pass(&e, &fake_calls) == EDIT_SEEN_NOTHING && e.slot == 2);
    fake.refuse = 0;
    /* the take passed and the end did not: EDIT knows still that the track is not its own */
    fake.stuck = 1;
    fake.refuse_take = 0;
    assert(edit_pass(&e, &fake_calls) == EDIT_SEEN_SOUND && !e.slot && !fake.replaced[0]);
    fake.stuck = 0;
    snapshots_settle(&fake_calls);
    assert(V(4) == 44 && !fake.values[4][1] && !saved_knobs(2) && !on() && !broke() &&
           !fake.blocks);
}

/* live recording: what is turned is the knob's own, not the snapshot's */
static void recording_during_edit(void)
{
    start();
    assert(edit_session_begin(&session, 2) == 0);
    assert(turn(4, 0, 44) == EDIT_SEEN_TURN);
    fake.step = TURN_RECORDED;
    V(4) = 45;
    V(5) = 55;
    the_line_is(1, "EDIT 2: RECORDING", "");
    assert(edit_session_no_up(&session) == 0 && V(4) == 45 && V(5) == 55);
}

/* a TRIG held: the same, with no word of it */
static void a_held_trig(void)
{
    start();
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    fake.step = TURN_TRIG_HELD;
    assert(turn(4, 0, 44) == EDIT_SEEN_NOTHING && !e.taken.count);
}

/* another pattern: nothing is compared or written, also not by save or cancel */
static void another_pattern(void)
{
    start();
    fake.pattern = 16 * 1 + 4; /* B05 */
    assert(edit_session_begin(&session, 2) == 0);
    assert(turn(4, 0, 44) == EDIT_SEEN_TURN);
    fake.kit = 200;
    fake.sets = 0;
    V(4) = 77;
    the_line_is(1, "EDIT 2: GO TO B05", "");
    assert(edit_session_no_up(&session) == 1 && !fake.sets && V(4) == 77 && e.slot == 2);
    assert(edit_save(&e, &fake_calls) == DK_E_STATE && edit_cancel(&e, &fake_calls) == DK_E_STATE);
    fake.kit = 100;
    V(4) = 44;
    assert(edit_cancel(&e, &fake_calls) == 0 && V(4) == 20);
}

/* a power cut, an unload: the project holds the way back, the page finds it, and putting back gives the kit's own values */
static void a_break_loses_nothing(void)
{
    start();
    keep(1, 3, 100);
    assert(edit_session_begin(&session, 1) == 0);
    assert(turn(4, 0, 44) == EDIT_SEEN_TURN);
    edit_session_drop(&session);
    assert(!keys && !fake.blocks && broke() == 1 && on() == 0);
    snapshots_settle(&fake_calls);
    assert(V(3) == 100 && V(4) == 44);
    assert(snapshots_off(&fake_calls) == 0 && V(3) == 10 && V(4) == 20);
    assert(!broke());

    /* a break with no knob turned leaves nothing to offer */
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    edit_drop(&e, &fake_calls);
    assert(!broke());
    snapshots_settle(&fake_calls);
    assert(fake_load("w100", &(char[64]){0}, 64) == DK_E_SET_NOKEY);
}

/* another project came: EDIT ends and writes nothing, also when another pattern is selected; the keys are free */
static void another_project(void)
{
    header_line line;
    start();
    assert(edit_session_begin(&session, 2) == 0);
    assert(turn(4, 0, 44) == EDIT_SEEN_TURN);
    memset(fake.settings, 0, sizeof fake.settings);
    fake.kit = 200;
    fake.sets = 0;
    assert(!edit_session_pass(&session, &line) && !e.slot && !keys && !fake.sets && !fake.blocks);
}

/* refusals write nothing and leave the keys free */
static void refusals(void)
{
    start();
    keep(1, 3, 100);
    fake.step = TURN_RECORDED;
    assert(edit_session_begin(&session, 1) == DK_E_STATE && V(3) == 10 && !fake.sets && !keys);
    fake.step = 0;
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON);
    V(3) = 99; /* the hand */
    fake.sets = 0;
    fake.no_memory = 1;
    assert(edit_begin(&e, &fake_calls, 2) == DK_E_NOMEM);
    fake.no_memory = 0;
    fake.refuse = DK_E_SET_FULL;
    assert(edit_begin(&e, &fake_calls, 2) == DK_E_SET_FULL);
    fake.refuse = 0;
    fake.unreadable = DK_E_BUSY;
    assert(edit_begin(&e, &fake_calls, 1) == DK_E_BUSY);
    assert(V(3) == 99 && !fake.sets && !fake.blocks && !e.slot);
}

/* the knob after the 48th stays the hand's, and a full project keeps the EDIT */
static void limits(void)
{
    start();
    fake.knobs = 60;
    assert(edit_begin(&e, &fake_calls, 2) == 0);
    for (uint32_t item = 10; item < 58; item++)
        assert(turn(item, 0, 1) == EDIT_SEEN_TURN);
    assert(e.taken.count == 48);
    /* the 49th is refused, the 48th still changes */
    assert(turn(3, 0, 99) == EDIT_SEEN_MAX && V(3) == 99 && e.taken.count == 48);
    assert(turn(10, 0, 2) == EDIT_SEEN_TURN && fake.values[10][0] == 2);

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
    assert(e.own.count[0] == 14 && e.own.count[15] == 14);
    assert(turn(20, 1, 3) == EDIT_SEEN_TURN && e.taken.count == 1);
    assert(edit_cancel(&e, &fake_calls) == 0 && !fake.values[20][1] && !fake.blocks);
}

int main(void)
{
    knobs_of_the_device();
    edit_of_an_empty_one();
    edit_of_a_saved_one();
    yes_with_no_turn();
    a_burst_is_the_snapshots();
    a_new_sound_ends_it();
    a_new_sound_that_could_not_end_it();
    a_replaced_sound_ends_it();
    recording_during_edit();
    a_held_trig();
    another_pattern();
    a_break_loses_nothing();
    another_project();
    refusals();
    limits();
    return 0;
}
