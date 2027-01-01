/* Host driver for the way back in the store: one part and two, each write refused or cut off by a power loss in turn, and a full project. MORPH and off on a way
   back of two parts in a full project. A failed check aborts. */
#undef NDEBUG
#include <assert.h>

#include "fake.h"

#include "../src/c/morph/morph.h"
#include "../src/c/morph/morph_blend.h"
#include "../src/c/store/snapshot_store.h"
#include "../src/c/way_back/way_back_code.h"

#define PART 1024u
#define SPARE 434u
#define KIT 100u

/* A way back of MORPH of `count` knobs, told apart by `from`, each knob in a group of its own with the longest item number. 60 take one setting, 80 and 96 two;
   96 are the longest way back there is. */
static const way_back *a_way_back(way_back *back, uint32_t count, int16_t from)
{
    way_back_clear(back);
    back->slot = WAY_BACK_MORPH;
    for (uint32_t i = 0; i < count; i++) {
        const knob k = {{0x10000000u + i, 0x80000000u + i},
                        (uint8_t)(i % 16u),
                        (int16_t)(from + (int16_t)i),
                        (int16_t)-i,
                        (uint8_t)(i % 7u == 0)};
        assert(knob_list_put(&back->knobs, &k, KNOB_LIST_MAX) == 0);
    }
    return back;
}

static const uint32_t sizes[] = {0, 2, 60, 80, KNOB_LIST_MAX};
#define SIZES 5
#define TWO(count) ((count) >= 80u)

static uint32_t saved_stamp(void)
{
    static way_back read;
    assert(snapshot_store_way_back(&fake_calls, KIT, &read) == 0);
    return snapshot_store_stamp(&read);
}

/* The second parts are there, both of one size, when the way back is in two parts, and gone otherwise. */
static void check_seconds(int two)
{
    const int x = find("x100"), y = find("y100");
    assert(two ? x >= 0 && y >= 0 : x < 0 && y < 0);
    assert(!two || (fake.settings[x].len == SPARE && fake.settings[y].len == SPARE));
}

static void the_longest_way_back_fills_what_the_check_says(void)
{
    static way_back back, read;
    static uint8_t out[WAY_BACK_MAX];
    fake_reset();
    assert(way_back_put(a_way_back(&back, KNOB_LIST_MAX, 10), out) == WAY_BACK_MAX);
    assert(snapshot_store_keep_way_back(&fake_calls, KIT, &back) == 0);
    assert(snapshot_store_way_back(&fake_calls, KIT, &read) == 0);
    assert(snapshot_store_stamp(&read) == snapshot_store_stamp(&back));
    for (uint32_t i = 0; i < KNOB_LIST_MAX; i++)
        assert(read.knobs.knobs[i].left == back.knobs.knobs[i].left);
    check_seconds(1);
}

/* From each way back to each, in a project with room and in a full one, with each single save and removal refused, or the power gone at it: the saved way back
   is the old one whole or the new one whole. From two parts to two, a full project takes it. A later write of the kit removes what stayed. */
static void every_write_leaves_a_whole_way_back(void)
{
    static way_back old, now;
    long refused = 0, taken_full = 0;
    for (int full = 0; full < 2; full++)
        for (int from = 0; from < SIZES; from++)
            for (int to = 0; to < SIZES; to++)
                for (int saves = 1; saves <= 2; saves++) /* the old second part in either key */
                    for (int at = 0; at <= 6; at++)
                        for (int cut = 0; cut < 2; cut++) {
                            fake_reset();
                            a_way_back(&old, sizes[from], 10);
                            a_way_back(&now, sizes[to], 500);
                            for (int i = 0; i < saves; i++)
                                assert(snapshot_store_keep_way_back(&fake_calls, KIT, &old) == 0);
                            fake.full = full;
                            *(cut ? &fake.cut_in : &fake.refuse_in) = at;
                            const int32_t r = snapshot_store_keep_way_back(&fake_calls, KIT, &now);
                            assert(saved_stamp() == snapshot_store_stamp(r == 0 ? &now : &old));
                            if (full && !at && TWO(sizes[from]) && TWO(sizes[to])) {
                                assert(r == 0);
                                taken_full++;
                            }
                            refused += r != 0;
                            fake.refuse_in = fake.cut_in = fake.cut = fake.full = 0;
                            assert(snapshot_store_keep_way_back(&fake_calls, KIT, &now) == 0);
                            assert(saved_stamp() == snapshot_store_stamp(&now));
                            check_seconds(TWO(sizes[to]));
                        }
    assert(refused && taken_full);
}

/* A full project refuses a way back that needs its second part, and keeps nothing of the attempt. */
static void a_full_project_takes_no_second_part(void)
{
    static way_back old, now;
    fake_reset();
    assert(snapshot_store_keep_way_back(&fake_calls, KIT, a_way_back(&old, 60, 10)) == 0);
    fake.full = 1;
    assert(snapshot_store_keep_way_back(&fake_calls, KIT, a_way_back(&now, 96, 500)) ==
           DK_E_SET_FULL);
    assert(saved_stamp() == snapshot_store_stamp(&old));
    check_seconds(0);
}

#define V(i) fake.values[1 + (i) % 48][(i) / 48 * 8 + (i) % 8]

/* A and B of 48 knobs each, none shared, each knob a group: their way back takes two parts. */
static void ends_of_96_knobs(void)
{
    static knob_list a, b;
    fake_reset();
    knob_list_clear(&a);
    knob_list_clear(&b);
    for (int i = 0; i < KNOB_LIST_MAX; i++) {
        const knob k = {{0x10000000u + (uint32_t)i, 1u + (uint32_t)i % 48u},
                        (uint8_t)(i / 48 * 8 + i % 8),
                        100,
                        0,
                        0};
        assert(knob_list_put(i < 48 ? &a : &b, &k, SNAPSHOT_KNOBS) == 0);
        V(i) = 10;
    }
    assert(snapshot_store_keep(&fake_calls, 1, &a) == 0);
    assert(snapshot_store_keep(&fake_calls, 2, &b) == 0);
    assert(morph_set_end(&fake_calls, 0, 1) == 0 && morph_set_end(&fake_calls, 1, 2) == 0);
}

static void morph_in_a_full_project_moves_and_goes_off(void)
{
    static way_back read;
    ends_of_96_knobs();
    assert(morph_move(&fake_calls, 0) == 0 && V(0) == 100);
    check_seconds(1);
    fake.full = 1;
    assert(morph_move(&fake_calls, MORPH_END) == 0 && V(0) == 10 && V(48) == 100);
    /* a knob that takes no write: the saved way back says what it holds */
    fake.fail_set = 1;
    assert(morph_move(&fake_calls, 0) == 0);
    assert(snapshot_store_way_back(&fake_calls, KIT, &read) == 0);
    for (int i = 0; i < read.knobs.count; i++) {
        const knob *k = &read.knobs.knobs[i];
        assert(fake.values[k->id.item][k->track] == k->target);
    }
    assert(morph_off(&fake_calls) == 0);
    for (int i = 0; i < KNOB_LIST_MAX; i++)
        assert(V(i) == 10);
    check_seconds(0);
}

static void morph_that_cannot_have_its_room_moves_no_knob(void)
{
    ends_of_96_knobs();
    fake.full = 1;
    assert(morph_move(&fake_calls, 0) == DK_E_SET_FULL && fake.sets == 0);
    assert(find("w100") < 0);
    check_seconds(0);
}

int main(void)
{
    the_longest_way_back_fills_what_the_check_says();
    every_write_leaves_a_whole_way_back();
    a_full_project_takes_no_second_part();
    morph_in_a_full_project_moves_and_goes_off();
    morph_that_cannot_have_its_room_moves_no_knob();
    return 0;
}
