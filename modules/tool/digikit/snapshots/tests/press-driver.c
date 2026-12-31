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

int main(void)
{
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

    /* another kit: its knobs are not those, and the way back now names it */
    start();
    assert(press(1) == SNAPSHOTS_ON);
    fake.kit = 200;
    assert(snapshots_on(&fake_calls) == 0);
    V(3) = 11;
    assert(press(1) == SNAPSHOTS_ON && press(1) == SNAPSHOTS_OFF && V(3) == 11);

    /* a knob that is not there is skipped and counted */
    start();
    fake.gone[3] = 1;
    const snapshots_answer a = snapshots_press(&fake_calls, 1);
    assert(a.said == SNAPSHOTS_ON && a.missing == 1 && V(4) == 101);

    /* a project that takes no write: nothing is turned */
    start();
    fake.refuse = DK_E_SET_OFF;
    const snapshots_answer no = snapshots_press(&fake_calls, 1);
    assert(no.said == SNAPSHOTS_REFUSED && no.status == DK_E_SET_OFF && V(3) == 10 &&
           fake.sets == 0);

    /* the room of the way back is kept with the snapshot, so a full project still sets it */
    start();
    assert(press(1) == SNAPSHOTS_ON && press(1) == SNAPSHOTS_OFF);
    return 0;
}
