/* Host driver for the generators of the mantra module: spiral, gravity and their table. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <stdint.h>
#include <string.h>

#include "../src/c/generators/generators.h"
#include "../src/c/generators/gravity.h"

typedef uint8_t mask_t[GENERATOR_MASK_BYTES];

static int step_set(const mask_t m, uint32_t step)
{
    return (m[step >> 3] >> (step & 7)) & 1;
}

/* The steps of the track (below `length`) a mask plays. */
static uint32_t hits(const mask_t m, uint32_t length)
{
    uint32_t n = 0;
    for (uint32_t s = 0; s < length; ++s)
        n += (uint32_t)step_set(m, s);
    return n;
}

static void make(const generator *g, uint32_t density, uint32_t variant, uint32_t pass,
                 uint32_t length, mask_t out)
{
    const generator_params p = {density, variant};
    generators_mask(g, &p, pass, length, out);
}

static void spiral_plays_density_hits_in_every_pass_and_so_density_times_passes_over_many(void)
{
    const generator *g = generators_find(GENERATOR_SPIRAL);
    const uint32_t lengths[] = {16, 32, 64};
    for (uint32_t li = 0; li < 3; ++li) {
        for (uint32_t density = 0; density <= 12; ++density) {
            uint32_t total = 0;
            for (uint32_t pass = 0; pass < 200; ++pass) {
                mask_t m;
                make(g, density, 0, pass, lengths[li], m);
                total += hits(m, lengths[li]);
            }
            assert(total + 1 >= density * 200 && total <= density * 200 + 1);
        }
    }
}

static void spiral_never_repeats_within_64_passes(void)
{
    const generator *g = generators_find(GENERATOR_SPIRAL);
    const uint32_t lengths[] = {16, 32};
    for (uint32_t li = 0; li < 2; ++li) {
        for (uint32_t density = 1; density < lengths[li]; ++density) {
            for (uint32_t offset = 0; offset < 3; ++offset) {
                for (uint32_t period = 1; period <= 64; ++period) {
                    int differs = 0;
                    for (uint32_t pass = 0; pass < 256 && !differs; ++pass) {
                        mask_t a, b;
                        make(g, density, offset, pass, lengths[li], a);
                        make(g, density, offset, pass + period, lengths[li], b);
                        differs = memcmp(a, b, sizeof a) != 0;
                    }
                    assert(differs); /* the passes are not a loop of `period` passes */
                }
            }
        }
    }
}

static void spiral_changes_little_from_one_pass_to_the_next(void)
{
    /* the plan's picture: a pass is a near-copy of the last with one hit displaced */
    const generator *g = generators_find(GENERATOR_SPIRAL);
    for (uint32_t density = 1; density <= 8; ++density) {
        for (uint32_t pass = 0; pass < 100; ++pass) {
            mask_t a, b;
            make(g, density, 0, pass, 32, a);
            make(g, density, 0, pass + 1, 32, b);
            uint32_t changed = 0;
            for (uint32_t s = 0; s < 32; ++s)
                changed += (uint32_t)(step_set(a, s) != step_set(b, s));
            assert(changed <= 4); /* at most two hits move */
        }
    }
}

static void spiral_takes_the_offset_and_a_density_above_the_length_fills_the_track(void)
{
    const generator *g = generators_find(GENERATOR_SPIRAL);
    mask_t a, b;
    make(g, 1, 0, 0, 16, a);
    make(g, 1, 5, 0, 16, b);
    assert(memcmp(a, b, sizeof a) != 0);
    make(g, 99, 0, 3, 16, a);
    assert(hits(a, 16) == 16);
}

static void spiral_of_a_track_of_no_steps_sets_every_step(void)
{
    mask_t m;
    memset(m, 0, sizeof m);
    make(generators_find(GENERATOR_SPIRAL), 4, 7, 3, 0, m);
    for (uint32_t s = 0; s < GENERATOR_MAX_STEPS; ++s)
        assert(step_set(m, s));
}

static void gravity_of_a_track_of_no_steps_sets_every_step(void)
{
    mask_t m;
    memset(m, 0, sizeof m);
    make(generators_find(GENERATOR_GRAVITY), 4, 1, 3, 0, m);
    for (uint32_t s = 0; s < GENERATOR_MAX_STEPS; ++s)
        assert(step_set(m, s));
}

static void gravity_adds_steps_in_the_order_of_the_map_as_density_rises(void)
{
    const generator *g = generators_find(GENERATOR_GRAVITY);
    const uint32_t lengths[] = {16, 32, 48};
    for (uint32_t map = 0; map < GRAVITY_MAPS; ++map) {
        for (uint32_t li = 0; li < 3; ++li) {
            mask_t previous;
            make(g, 0, map, 0, lengths[li], previous);
            assert(hits(previous, lengths[li]) == 0);
            for (uint32_t density = 1; density <= lengths[li]; ++density) {
                mask_t m;
                make(g, density, map, 0, lengths[li], m);
                assert(hits(m, lengths[li]) == density);
                uint32_t added = 0;
                for (uint32_t s = 0; s < lengths[li]; ++s) {
                    if (step_set(previous, s))
                        assert(step_set(m, s)); /* a mask holds the one before it */
                    else if (step_set(m, s))
                        added = s;
                }
                if (lengths[li] == 16)
                    assert(added ==
                           gravity_order(map)[density - 1]); /* the next place of the map */
                memcpy(previous, m, sizeof m);
            }
        }
    }
}

static void gravity_of_four_in_the_floor_map_is_the_quarters(void)
{
    const generator *g = generators_find(GENERATOR_GRAVITY);
    mask_t m;
    make(g, 4, GRAVITY_FLOOR, 7, 16, m);
    for (uint32_t s = 0; s < 16; ++s)
        assert(step_set(m, s) == (s % 4 == 0));
    make(g, 4, GRAVITY_OFFBEAT, 7, 16, m);
    for (uint32_t s = 0; s < 16; ++s)
        assert(step_set(m, s) == (s % 4 == 2));
}

static void a_heavier_place_of_every_bar_comes_before_a_lighter_one_of_any(void)
{
    const generator *g = generators_find(GENERATOR_GRAVITY);
    mask_t m;
    make(g, 2, GRAVITY_FLOOR, 0, 32, m);
    assert(step_set(m, 0) && step_set(m, 16) && hits(m, 32) == 2);
}

static void every_map_is_a_permutation_of_the_places_of_a_bar(void)
{
    for (uint32_t map = 0; map < GRAVITY_MAPS; ++map) {
        uint32_t seen = 0;
        for (uint32_t i = 0; i < 16; ++i)
            seen |= 1u << gravity_order(map)[i];
        assert(seen == 0xffffu);
    }
    assert(gravity_order(99) == gravity_order(GRAVITY_MAPS - 1));
}

static void the_steps_past_the_track_are_left_to_the_pattern(void)
{
    mask_t m;
    for (uint32_t id = 0; id < generators_count(); ++id) {
        make(generators_find(id), 3, 0, 5, 20, m);
        for (uint32_t s = 20; s < GENERATOR_MAX_STEPS; ++s)
            assert(step_set(m, s));
    }
}

static void the_table_has_every_generator_once(void)
{
    assert(generators_count() == GENERATORS_COUNT);
    for (uint32_t id = 0; id < generators_count(); ++id) {
        assert(generators_find(id) != 0 && generators_find(id)->mask != 0);
        for (uint32_t other = 0; other < id; ++other)
            assert(strcmp(generators_find(id)->name, generators_find(other)->name) != 0);
    }
    assert(generators_find(generators_count()) == 0);
}

int main(void)
{
    spiral_plays_density_hits_in_every_pass_and_so_density_times_passes_over_many();
    spiral_never_repeats_within_64_passes();
    spiral_changes_little_from_one_pass_to_the_next();
    spiral_takes_the_offset_and_a_density_above_the_length_fills_the_track();
    spiral_of_a_track_of_no_steps_sets_every_step();
    gravity_of_a_track_of_no_steps_sets_every_step();
    gravity_adds_steps_in_the_order_of_the_map_as_density_rises();
    gravity_of_four_in_the_floor_map_is_the_quarters();
    a_heavier_place_of_every_bar_comes_before_a_lighter_one_of_any();
    every_map_is_a_permutation_of_the_places_of_a_bar();
    the_steps_past_the_track_are_left_to_the_pattern();
    the_table_has_every_generator_once();
    return 0;
}
