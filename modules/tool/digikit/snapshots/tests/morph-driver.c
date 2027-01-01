/* Host driver for MORPH: the blend and the dead zone of a choice, the ends in the project, a move, its off, a turned knob, the parameter's pass and a way back that
   needs two settings. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include "fake.h"

#include "../src/c/morph/morph.h"
#include "../src/c/morph/morph_blend.h"
#include "../src/c/store/snapshot_store.h"

#define STEP(n) ((n) * MORPH_STEP)
#define V(item) fake.values[item][0]

static void a_number_moves_in_a_line(void)
{
    assert(morph_number(100, 200, 0) == 100 && morph_number(100, 200, MORPH_END) == 200);
    assert(morph_number(0, 127, STEP(64)) == 64 && morph_number(127, 0, STEP(64)) == 63);
    assert(morph_number(-16384, 16384, MORPH_END) == 16384);
    assert(morph_number(-32000, 32000, 0) == -32000);
}

static void a_choice_switches_once_at_the_middle(void)
{
    const struct {
        int32_t position;
        int was_b, is_b;
    } table[] = {
        {STEP(63), -1, 0}, {STEP(64), -1, 1}, {STEP(63), 0, 0},  {STEP(64), 0, 0}, {STEP(65), 0, 0},
        {STEP(66), 0, 1},  {STEP(65), 1, 1},  {STEP(64), 1, 1},  {STEP(63), 1, 1}, {STEP(62), 1, 1},
        {STEP(61), 1, 0},  {0, 1, 0},         {MORPH_END, 0, 1},
    };
    for (unsigned i = 0; i < sizeof table / sizeof table[0]; i++)
        assert(morph_choice_is_b(table[i].position, table[i].was_b) == table[i].is_b);
    /* a controller that trembles by one step around the middle switches it once */
    int side = 0, switches = 0;
    for (int i = 0; i < 40; i++) {
        const int now = morph_choice_is_b(STEP(i < 20 ? 63 + (i % 3) : 66 - (i % 3)), side);
        switches += now != side;
        side = now;
    }
    assert(switches == 1);
}

static void keep(uint8_t slot, uint32_t module, uint32_t item, uint8_t track, int16_t target)
{
    static knob_list list;
    assert(snapshot_store_load(&fake_calls, slot, &list) == 0);
    const knob k = {{module, item}, track, target, 0, 0};
    assert(knob_list_put(&list, &k, SNAPSHOT_KNOBS) == 0 &&
           snapshot_store_keep(&fake_calls, slot, &list) == 0);
}

static uint8_t on(void)
{
    uint8_t slot, broke;
    assert(snapshots_look(&fake_calls, &slot, &broke) == 0);
    return slot;
}

/* A holds 3 and 4, B holds 4 and 5; the user's values are 10, 20 and 30. */
static void start(void)
{
    fake_reset();
    V(3) = 10;
    V(4) = 20;
    V(5) = 30;
    keep(1, 1, 3, 0, 100);
    keep(1, 1, 4, 0, 0);
    keep(2, 1, 4, 0, 127);
    keep(2, 1, 5, 0, 90);
    assert(morph_set_end(&fake_calls, 0, 1) == 0 && morph_set_end(&fake_calls, 1, 2) == 0);
}

static void a_move_a_turned_knob_and_off(void)
{
    start();
    assert(morph_move(&fake_calls, 0) == 0 && on() == WAY_BACK_MORPH);
    assert(V(3) == 100 && V(4) == 0 && V(5) == 30);
    assert(morph_move(&fake_calls, MORPH_END) == 0);
    assert(V(3) == 10 && V(4) == 127 && V(5) == 90);
    V(4) = 55; /* the hand */
    const int sets = fake.sets;
    assert(morph_move(&fake_calls, 0) == 0 && V(4) == 55 && fake.sets == sets + 2);
    /* the same position writes nothing */
    assert(morph_move(&fake_calls, 0) == 0 && fake.sets == sets + 2);
    assert(morph_off(&fake_calls) == 0 && on() == 0);
    assert(V(3) == 10 && V(4) == 55 && V(5) == 30);
}

static void one_thing_is_on_and_an_end_that_changes_puts_morph_off(void)
{
    start();
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON);
    assert(morph_move(&fake_calls, MORPH_END) == 0 && on() == WAY_BACK_MORPH);
    assert(V(3) == 10 && V(4) == 127 && V(5) == 90);
    assert(snapshots_press(&fake_calls, 1).said == SNAPSHOTS_ON && on() == 1 && V(5) == 30);
    assert(morph_move(&fake_calls, 0) == 0);
    assert(morph_set_end(&fake_calls, 1, 1) == 0 && on() == 0 && V(3) == 10 && V(4) == 20);
    snapshot_ends ends;
    assert(snapshot_store_ends(&fake_calls, &ends) == 0 && ends.a == 0 && ends.b == 1);
    assert(morph_move(&fake_calls, 0) == DK_E_STATE);
}

static void the_pass_acts_once_and_only_on_a_new_position(void)
{
    start();
    morph m = {0, 0, 0};
    morph_pass(&m, &fake_calls, 0);
    morph_ask(&m, STEP(500));
    assert(m.value == MORPH_END);
    morph_ask(&m, -1);
    assert(m.value == 0);
    morph_ask(&m, STEP(127));
    morph_pass(&m, &fake_calls, 0);
    assert(V(5) == 90 && m.status == 0);
    const int sets = fake.sets;
    morph_pass(&m, &fake_calls, 0);
    assert(fake.sets == sets);
    /* busy: tried again at the next pass */
    m.value = 0;
    fake.unreadable = DK_E_BUSY;
    morph_pass(&m, &fake_calls, 0);
    assert(m.status == DK_E_BUSY && m.value == 0);
    fake.unreadable = 0;
    morph_pass(&m, &fake_calls, 0);
    assert(m.status == 0 && V(3) == 100);
    /* during EDIT the knobs are EDIT's */
    m.value = STEP(30);
    morph_pass(&m, &fake_calls, 1);
    assert(m.value == 0 && V(3) == 100);
    /* a project that came shows its own position */
    const snapshot_ends other = {1, 2, STEP(5)};
    assert(snapshot_store_keep_ends(&fake_calls, &other) == 0);
    morph_pass(&m, &fake_calls, 0);
    assert(m.value == STEP(5) && V(3) == 100);
}

/* A way back of `count` knobs, told apart by `from`. 96 knobs take two settings, 2 take one, 0 is none. */
static const way_back *a_way_back(way_back *back, uint32_t count, int16_t from)
{
    way_back_clear(back);
    back->slot = WAY_BACK_MORPH;
    for (uint32_t i = 0; i < count; i++) {
        const knob k = {{0x10000000u + i / 3u, 0x80000000u + i},
                        (uint8_t)(i % 16u),
                        (int16_t)(from + (int16_t)i),
                        (int16_t)-i,
                        0};
        assert(knob_list_put(&back->knobs, &k, KNOB_LIST_MAX) == 0);
    }
    return back;
}

/* Each write of a new way back refused in turn: the saved one is the old one whole, or the new one whole. */
static void a_refused_write_leaves_a_whole_way_back(void)
{
    static const uint32_t sizes[] = {0, 2, KNOB_LIST_MAX};
    static way_back old, now, read;
    for (int from = 0; from < 3; from++)
        for (int to = 0; to < 3; to++)
            for (int saves = 1; saves <= 2; saves++) /* the old second part in either key */
                for (int at = 1; at <= 4; at++) {
                    fake_reset();
                    for (int i = 0; i < saves; i++)
                        assert(snapshot_store_keep_way_back(
                                   &fake_calls, 100, a_way_back(&old, sizes[from], 10)) == 0);
                    a_way_back(&now, sizes[to], 500);
                    fake.refuse_in = at;
                    const int32_t r = snapshot_store_keep_way_back(&fake_calls, 100, &now);
                    assert(snapshot_store_way_back(&fake_calls, 100, &read) == 0);
                    assert(snapshot_store_stamp(&read) ==
                           snapshot_store_stamp(r == 0 ? &now : &old));
                    /* and the next write takes */
                    fake.refuse_in = 0;
                    assert(snapshot_store_keep_way_back(&fake_calls, 100, &now) == 0);
                    assert(snapshot_store_way_back(&fake_calls, 100, &read) == 0);
                    assert(snapshot_store_stamp(&read) == snapshot_store_stamp(&now));
                }
}

/* 96 knobs of many modules and tracks: the way back takes two settings */
static void a_long_way_back_takes_two_settings(void)
{
    static way_back back, read;
    fake_reset();
    way_back_clear(&back);
    back.slot = WAY_BACK_MORPH;
    for (uint32_t i = 0; i < KNOB_LIST_MAX; i++) {
        const knob k = {{0x10000000u + i / 3u, 0x80000000u + i},
                        (uint8_t)(i % 16u),
                        (int16_t)i,
                        (int16_t)-i,
                        (uint8_t)(i % 7u == 0)};
        assert(knob_list_put(&back.knobs, &k, KNOB_LIST_MAX) == 0);
    }
    assert(snapshot_store_keep_way_back(&fake_calls, 100, &back) == 0);
    assert(find("w100") >= 0 && find("x100") >= 0);
    assert(snapshot_store_way_back(&fake_calls, 100, &read) == 0 && read.knobs.count == 96);
    assert(snapshot_store_stamp(&read) == snapshot_store_stamp(&back));
    for (uint32_t i = 0; i < KNOB_LIST_MAX; i++)
        assert(read.knobs.knobs[i].left == back.knobs.knobs[i].left);
    way_back_clear(&back);
    assert(snapshot_store_keep_way_back(&fake_calls, 100, &back) == 0);
    assert(find("w100") < 0 && find("x100") < 0 && find("y100") < 0);
}

int main(void)
{
    a_number_moves_in_a_line();
    a_choice_switches_once_at_the_middle();
    a_move_a_turned_knob_and_off();
    one_thing_is_on_and_an_end_that_changes_puts_morph_off();
    the_pass_acts_once_and_only_on_a_new_position();
    a_long_way_back_takes_two_settings();
    a_refused_write_leaves_a_whole_way_back();
    return 0;
}
