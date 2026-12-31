/* Host driver for the key of a snapshot (snapshots.c, recall.c, snapshot_store.c) over a fake runtime. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include "fake.h"

#include "../src/c/snapshots.h"

static void keep(uint8_t slot, uint32_t item, uint8_t track, int16_t target)
{
    static knob_list list;
    int broken;
    snapshot_store_load(&fake_calls, slot, &list, &broken);
    const knob k = {{1, item}, track, target, 0};
    assert(knob_list_put(&list, &k) == 0 && snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static enum snapshots_said press(uint8_t slot)
{
    return snapshots_press(&fake_calls, slot).said;
}

#define V(item) fake.values[item][0]

static void start(void)
{
    fake_reset();
    V(3) = 10;
    V(4) = 20;
    V(5) = 30;
    keep(1, 3, 0, 100);
    keep(1, 4, 0, 101);
    keep(2, 4, 0, 50);
    keep(2, 5, 0, 51);
}

/* snapshot 1 on in one kit, 2 pressed in another: each kit keeps its own way back */
static void one_way_back_for_each_kit(void)
{
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.kit = 200;
    V(3) = 11;
    V(4) = 21;
    assert(press(2) == SNAPSHOTS_ON && snapshots_on(&fake_calls) == 2);
    fake.kit = 100;
    V(3) = 100;
    V(4) = 101;
    assert(snapshots_on(&fake_calls) == 1 && press(1) == SNAPSHOTS_OFF && V(3) == 10 && V(4) == 20);
    fake.kit = 200;
    V(4) = 50;
    assert(snapshots_on(&fake_calls) == 2);
}

/* a knob that cannot be read at off keeps its way back, and goes back when it is there again */
static void a_missing_knob_keeps_its_way_back(void)
{
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.gone[3] = 1;
    assert(press(1) == SNAPSHOTS_OFF && V(4) == 20 && snapshots_on(&fake_calls) == 0);
    fake.gone[3] = 0;
    snapshots_settle(&fake_calls);
    assert(V(3) == 10);
}

/* the same for a knob of both snapshots whose read fails while one takes over from the other */
static void a_missing_shared_knob_keeps_its_way_back(void)
{
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.gone[4] = 1;
    assert(press(2) == SNAPSHOTS_ON);
    assert(press(2) == SNAPSHOTS_OFF && V(3) == 10 && V(5) == 30);
    fake.gone[4] = 0;
    snapshots_settle(&fake_calls);
    assert(V(4) == 20);
}

/* a busy service is no missing knob: the whole press is refused and nothing changes */
static void a_busy_knob_refuses_the_press(void)
{
    start();
    fake.busy[4] = 1;
    const snapshots_answer a = snapshots_press(&fake_calls, 1);
    assert(a.said == SNAPSHOTS_REFUSED && a.status == DK_E_BUSY && V(3) == 10 && fake.sets == 0);
    fake.busy[4] = 0;
    assert(press(1) == SNAPSHOTS_ON);
    fake.busy[4] = 1;
    fake.sets = 0;
    assert(press(1) == SNAPSHOTS_REFUSED && fake.sets == 0 && snapshots_on(&fake_calls) == 1);
}

/* a full project: refused before a knob is moved */
static void no_room_refuses_before_a_knob_moves(void)
{
    start();
    fake.refuse = DK_E_SET_FULL;
    fake.sets = 0;
    const snapshots_answer a = snapshots_press(&fake_calls, 1);
    assert(a.said == SNAPSHOTS_REFUSED && a.status == DK_E_SET_FULL && V(3) == 10 &&
           fake.sets == 0);
}

/* The example of the design, in its numbers: item 3 is the cutoff, a pattern has a kit (A 100, B 200) with its own value. A project save and load keeps the settings
   and the kits' values, and nothing else. */
static void a_snapshot_on_in_two_patterns(int reload)
{
    int16_t a, b;
    fake_reset();
    keep(1, 3, 0, 100);
    keep(2, 3, 0, 20);
    V(3) = 40;
    assert(press(1) == SNAPSHOTS_ON && V(3) == 100);
    a = V(3);
    fake.kit = 200;
    V(3) = 70;
    assert(snapshots_on(&fake_calls) == 0 && press(2) == SNAPSHOTS_ON && V(3) == 20);
    b = V(3);
    if (reload) {
        static uint8_t saved[sizeof fake.settings];
        memcpy(saved, fake.settings, sizeof fake.settings);
        fake_reset();
        memcpy(fake.settings, saved, sizeof fake.settings);
    }
    fake.kit = 100;
    V(3) = a;
    assert(snapshots_on(&fake_calls) == 1 && press(1) == SNAPSHOTS_OFF && V(3) == 40);
    fake.kit = 200;
    V(3) = b;
    assert(snapshots_on(&fake_calls) == 2 && press(2) == SNAPSHOTS_OFF && V(3) == 70);
}

int main(void)
{
    a_snapshot_on_in_two_patterns(0);
    a_snapshot_on_in_two_patterns(1);
    one_way_back_for_each_kit();
    a_missing_knob_keeps_its_way_back();
    a_missing_shared_knob_keeps_its_way_back();
    a_busy_knob_refuses_the_press();
    no_room_refuses_before_a_knob_moves();
    start();
    assert(press(7) == SNAPSHOTS_EMPTY && fake.sets == 0);
    assert(press(1) == SNAPSHOTS_ON && V(3) == 100 && V(4) == 101 &&
           snapshots_on(&fake_calls) == 1);
    assert(press(1) == SNAPSHOTS_OFF && V(3) == 10 && V(4) == 20 && snapshots_on(&fake_calls) == 0);

    /* a knob that the hand turned stays */
    assert(press(1) == SNAPSHOTS_ON);
    V(3) = 77;
    assert(press(1) == SNAPSHOTS_OFF && V(3) == 77 && V(4) == 20);

    /* one snapshot after the other: the shared knob is written once, and off gives the values from before both */
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.sets = 0;
    assert(press(2) == SNAPSHOTS_ON && V(3) == 10 && V(4) == 50 && V(5) == 51 && fake.sets == 3);
    assert(press(2) == SNAPSHOTS_OFF && V(3) == 10 && V(4) == 20 && V(5) == 30);

    /* a knob that is not there is skipped and counted */
    start();
    fake.gone[3] = 1;
    const snapshots_answer a = snapshots_press(&fake_calls, 1);
    assert(a.said == SNAPSHOTS_ON && a.missing == 1 && V(4) == 101);

    return 0;
}
