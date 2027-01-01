/* Host driver for a sound that is replaced as a whole (H of rules/rules.h: current_way_back.c over snapshots.c and morph.c) over a fake runtime. The new sound has
   the same values as the snapshot unless a case says otherwise: then the value alone could not tell. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include "fake.h"

#include "../src/c/morph/morph.h"
#include "../src/c/morph/morph_blend.h"
#include "../src/c/snapshot/snapshots.h"

static void keep(uint8_t slot, uint32_t item, uint8_t track, int16_t target)
{
    static knob_list list;
    assert(snapshot_store_load(&fake_calls, slot, &list) == 0);
    const knob k = {{1, item}, track, target, 0, 0};
    assert(knob_list_put(&list, &k, SNAPSHOT_KNOBS) == 0 &&
           snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static enum snapshots_said press(uint8_t slot)
{
    return snapshots_press(&fake_calls, slot).said;
}

static uint8_t on(void)
{
    uint8_t slot, broke;
    assert(snapshots_look(&fake_calls, &slot, &broke) == 0);
    return slot;
}

#define V(item, track) fake.values[item][track]
#define TRACK(t) (1u << (t))

/* Snapshot 1: knob 3 of the tracks 1 and 2. The user's values are 10 and 20. */
static void start(void)
{
    fake_reset();
    V(3, 0) = 10;
    V(3, 1) = 20;
    keep(1, 3, 0, 100);
    keep(1, 3, 1, 101);
}

static void off_leaves_a_replaced_track_and_the_next_on_takes_it(void)
{
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.replaced[0] = TRACK(0); /* a sound with the snapshot's value */
    assert(press(1) == SNAPSHOTS_OFF && V(3, 0) == 100 && V(3, 1) == 20 && !fake.replaced[0]);
    assert(press(1) == SNAPSHOTS_ON && V(3, 0) == 100 && V(3, 1) == 101);
    assert(press(1) == SNAPSHOTS_OFF && V(3, 0) == 100 && V(3, 1) == 20);
}

static void on_takes_old_marks_before_its_first_write(void)
{
    start();
    fake.replaced[0] = TRACK(0);
    assert(press(1) == SNAPSHOTS_ON && !fake.replaced[0]);
    assert(press(1) == SNAPSHOTS_OFF && V(3, 0) == 10 && V(3, 1) == 20);
}

static void a_refusal_keeps_the_marks_and_a_repeat_does_the_same(void)
{
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.replaced[0] = TRACK(0);
    const int sets = fake.sets;
    /* the way back is not saved: nothing is taken and no knob moves */
    fake.refuse_way_back = DK_E_BUSY;
    assert(press(1) == SNAPSHOTS_REFUSED && fake.replaced[0] == TRACK(0) && fake.sets == sets);
    fake.refuse_way_back = 0;
    /* saved, and the take is refused, as after a power cut between the two */
    fake.refuse_take = 1;
    assert(press(1) == SNAPSHOTS_REFUSED && fake.replaced[0] == TRACK(0) && fake.sets == sets);
    assert(press(1) == SNAPSHOTS_OFF && V(3, 0) == 100 && V(3, 1) == 20 && !fake.replaced[0]);
}

static void each_kit_has_its_own_marks(void)
{
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.kit = 200;
    fake.replaced[1] = TRACK(0);
    snapshots_settle(&fake_calls);
    assert(!fake.replaced[1] && !fake.replaced[0]);
    /* the kit in the background: its sound is replaced while another one is live */
    fake.replaced[0] = TRACK(1);
    snapshots_settle(&fake_calls);
    assert(fake.replaced[0] == TRACK(1));
    fake.kit = 100;
    V(3, 0) = 100;
    V(3, 1) = 101;
    assert(press(1) == SNAPSHOTS_OFF && V(3, 0) == 10 && V(3, 1) == 101);
}

static void a_kit_with_only_replaced_sounds_has_nothing_on(void)
{
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.replaced[0] = 0xffffu;
    snapshots_settle(&fake_calls);
    assert(on() == 0 && V(3, 0) == 100 && V(3, 1) == 101);
}

static void morph_writes_a_replaced_track_no_more(void)
{
    start();
    keep(2, 3, 0, 50);
    keep(2, 3, 1, 51);
    assert(morph_set_end(&fake_calls, 0, 1) == 0 && morph_set_end(&fake_calls, 1, 2) == 0);
    assert(morph_move(&fake_calls, 0) == 0 && V(3, 0) == 100 && V(3, 1) == 101);
    fake.replaced[0] = TRACK(0);
    assert(morph_move(&fake_calls, MORPH_END) == 0 && V(3, 0) == 100 && V(3, 1) == 51);
    assert(morph_move(&fake_calls, 0) == 0 && V(3, 0) == 100 && V(3, 1) == 101);
    assert(morph_off(&fake_calls) == 0 && V(3, 0) == 100 && V(3, 1) == 20 && on() == 0);
    /* the next on applies to the new sound */
    assert(morph_move(&fake_calls, MORPH_END) == 0 && V(3, 0) == 50);
    assert(morph_off(&fake_calls) == 0 && V(3, 0) == 100);
}

/* The new sound has a knob that the old one did not have: MORPH leaves the track, not only the knobs that it held. */
static void morph_leaves_the_whole_of_a_replaced_track(void)
{
    start();
    keep(2, 3, 1, 51);
    keep(2, 5, 0, 60);
    V(5, 0) = 5;
    fake.gone[5] = 1;
    assert(morph_set_end(&fake_calls, 0, 1) == 0 && morph_set_end(&fake_calls, 1, 2) == 0);
    assert(morph_move(&fake_calls, 0) == 0);
    fake.replaced[0] = TRACK(0);
    fake.gone[5] = 0;
    assert(morph_move(&fake_calls, MORPH_END) == 0 && V(5, 0) == 5 && V(3, 1) == 51);
    assert(on() == WAY_BACK_MORPH);
    /* every track left: MORPH stays on and writes nothing, also after more moves */
    fake.replaced[0] = 0xffffu;
    const int sets = fake.sets;
    assert(morph_move(&fake_calls, 0) == 0 && morph_move(&fake_calls, MORPH_END) == 0);
    assert(fake.sets == sets && on() == WAY_BACK_MORPH);
    /* the next on applies to the new sounds */
    assert(morph_off(&fake_calls) == 0 && fake.sets == sets && on() == 0);
    assert(morph_move(&fake_calls, MORPH_END / 2) == 0 && fake.sets > sets);
}

static void a_snapshot_after_morph_applies_to_the_new_sound(void)
{
    start();
    keep(2, 3, 0, 50);
    assert(morph_set_end(&fake_calls, 0, 1) == 0 && morph_set_end(&fake_calls, 1, 2) == 0);
    assert(morph_move(&fake_calls, MORPH_END) == 0 && V(3, 0) == 50);
    fake.replaced[0] = TRACK(0);
    assert(press(1) == SNAPSHOTS_ON && V(3, 0) == 100);
    assert(press(1) == SNAPSHOTS_OFF && V(3, 0) == 50 && V(3, 1) == 20);
}

/* 88 knobs under MORPH: the ones that off could not write all stay, not only as many as a snapshot holds. */
static void an_off_of_morph_keeps_all_that_it_could_not_give_back(void)
{
    fake_reset();
    fake.knobs = 44;
    for (uint32_t item = 1; item <= 44; item++)
        for (uint8_t track = 0; track < 2; track++) {
            V(item, track) = (int16_t)item;
            keep((uint8_t)(track + 1), item, track, 100);
        }
    assert(morph_set_end(&fake_calls, 0, 1) == 0 && morph_set_end(&fake_calls, 1, 2) == 0);
    /* in the middle each knob is between the end and the user's own value */
    assert(morph_move(&fake_calls, MORPH_END / 2) == 0);
    fake.stuck = 1;
    assert(morph_off(&fake_calls) == 0);
    fake.stuck = 0;
    snapshots_settle(&fake_calls);
    for (uint32_t item = 1; item <= 44; item++)
        assert(V(item, 0) == (int16_t)item && V(item, 1) == (int16_t)item);
}

/* The same when a snapshot takes the place of MORPH: what it could not give back is not cut to the knobs of a snapshot. */
static void a_snapshot_over_morph_keeps_all_that_could_not_go_back(void)
{
    fake_reset();
    fake.knobs = 44;
    for (uint32_t item = 1; item <= 44; item++)
        for (uint8_t track = 0; track < 2; track++) {
            V(item, track) = (int16_t)item;
            keep((uint8_t)(track + 1), item, track, 100);
        }
    keep(3, 1, 0, 70);
    assert(morph_set_end(&fake_calls, 0, 1) == 0 && morph_set_end(&fake_calls, 1, 2) == 0);
    assert(morph_move(&fake_calls, MORPH_END / 2) == 0);
    fake.stuck = 1;
    assert(press(3) == SNAPSHOTS_ON);
    fake.stuck = 0;
    assert(press(3) == SNAPSHOTS_OFF);
    for (uint32_t item = 1; item <= 44; item++)
        assert(V(item, 0) == (int16_t)item && V(item, 1) == (int16_t)item);
}

int main(void)
{
    off_leaves_a_replaced_track_and_the_next_on_takes_it();
    on_takes_old_marks_before_its_first_write();
    a_refusal_keeps_the_marks_and_a_repeat_does_the_same();
    each_kit_has_its_own_marks();
    a_kit_with_only_replaced_sounds_has_nothing_on();
    morph_writes_a_replaced_track_no_more();
    morph_leaves_the_whole_of_a_replaced_track();
    a_snapshot_after_morph_applies_to_the_new_sound();
    an_off_of_morph_keeps_all_that_it_could_not_give_back();
    a_snapshot_over_morph_keeps_all_that_could_not_go_back();
    return 0;
}
