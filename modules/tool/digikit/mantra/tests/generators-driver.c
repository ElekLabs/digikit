/* Host driver for the generators of the mantra module: spiral and gravity, as the table of patchkit's generated wrappers calls them, and mantra's use of the table. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <stdint.h>
#include <string.h>

#include "../src/c/generators.h"
#include "gravity_params.h"
#include "../src/c/name_hash.h"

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

/* The mask of the generator `g` with its first two parameters (density, and the offset of spiral or the map of gravity) on track 0. */
static void make(const dk_generator_info *g, uint32_t density, uint32_t variant, uint32_t pass,
                 uint32_t length, mask_t out)
{
    const int32_t values[4] = {(int32_t)density, (int32_t)variant, 0, 0};
    generators_mask(g, values, pass, length, 0, out);
}

static void spiral_plays_density_hits_in_every_pass_and_so_density_times_passes_over_many(void)
{
    const dk_generator_info *g = generators_find_name("spiral");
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
    const dk_generator_info *g = generators_find_name("spiral");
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
    const dk_generator_info *g = generators_find_name("spiral");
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
    const dk_generator_info *g = generators_find_name("spiral");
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
    make(generators_find_name("spiral"), 4, 7, 3, 0, m);
    for (uint32_t s = 0; s < GENERATOR_MAX_STEPS; ++s)
        assert(step_set(m, s));
}

static void gravity_of_a_track_of_no_steps_sets_every_step(void)
{
    mask_t m;
    memset(m, 0, sizeof m);
    make(generators_find_name("gravity"), 4, 1, 3, 0, m);
    for (uint32_t s = 0; s < GENERATOR_MAX_STEPS; ++s)
        assert(step_set(m, s));
}

/* The place of the bar (0 to 15) that gravity adds when density rises from `density` - 1 to `density`, for `map`. */
static uint32_t place_added(uint32_t map, uint32_t density)
{
    mask_t before, after;
    make(generators_find_name("gravity"), density - 1u, map, 0, 16, before);
    make(generators_find_name("gravity"), density, map, 0, 16, after);
    uint32_t added = 99, count = 0;
    for (uint32_t s = 0; s < 16; ++s) {
        assert(!step_set(before, s) || step_set(after, s)); /* a mask holds the one before it */
        if (!step_set(before, s) && step_set(after, s)) {
            added = s;
            ++count;
        }
    }
    assert(count == 1);
    return added;
}

static void gravity_adds_steps_in_the_order_of_the_map_as_density_rises(void)
{
    const dk_generator_info *g = generators_find_name("gravity");
    const uint32_t lengths[] = {16, 32, 48};
    for (uint32_t map = 0; map < 3; ++map) {
        for (uint32_t li = 0; li < 3; ++li) {
            mask_t previous;
            make(g, 0, map, 0, lengths[li], previous);
            assert(hits(previous, lengths[li]) == 0);
            for (uint32_t density = 1; density <= lengths[li]; ++density) {
                mask_t m;
                make(g, density, map, 0, lengths[li], m);
                assert(hits(m, lengths[li]) == density);
                for (uint32_t s = 0; s < lengths[li]; ++s) {
                    if (step_set(previous, s))
                        assert(step_set(m, s)); /* a mask holds the one before it */
                }
                memcpy(previous, m, sizeof m);
            }
        }
    }
}

static void gravity_of_four_in_the_floor_map_is_the_quarters(void)
{
    const dk_generator_info *g = generators_find_name("gravity");
    mask_t m;
    make(g, 4, GRAVITY_MAP_FOUR_ON_THE_FLOOR, 7, 16, m);
    for (uint32_t s = 0; s < 16; ++s)
        assert(step_set(m, s) == (s % 4 == 0));
    make(g, 4, GRAVITY_MAP_OFFBEAT_LED, 7, 16, m);
    for (uint32_t s = 0; s < 16; ++s)
        assert(step_set(m, s) == (s % 4 == 2));
}

static void a_heavier_place_of_every_bar_comes_before_a_lighter_one_of_any(void)
{
    const dk_generator_info *g = generators_find_name("gravity");
    mask_t m;
    make(g, 2, GRAVITY_MAP_FOUR_ON_THE_FLOOR, 0, 32, m);
    assert(step_set(m, 0) && step_set(m, 16) && hits(m, 32) == 2);
}

static void every_map_is_a_permutation_of_the_places_of_a_bar(void)
{
    for (uint32_t map = 0; map < 3; ++map) {
        uint32_t seen = 0;
        for (uint32_t density = 1; density <= 16; ++density)
            seen |= 1u << place_added(map, density);
        assert(seen == 0xffffu);
    }
}

static void a_value_outside_its_declared_range_is_held_to_it(void)
{
    const dk_generator_info *g = generators_find_name("gravity");
    mask_t out_of_range, last;
    /* the map past the last one is the last one, and a density past its maximum is the maximum */
    make(g, 4, 99, 0, 16, out_of_range);
    make(g, 4, GRAVITY_MAP_BROKEN, 0, 16, last);
    assert(memcmp(out_of_range, last, sizeof last) == 0);
    make(g, 100000, 0, 0, 16, out_of_range);
    make(g, 128, 0, 0, 16, last);
    assert(memcmp(out_of_range, last, sizeof last) == 0);
    /* a negative value is the minimum */
    const int32_t negative[4] = {-5, -1, 0, 0};
    const int32_t minimum[4] = {0, 0, 0, 0};
    generators_mask(g, negative, 0, 16, 0, out_of_range);
    generators_mask(g, minimum, 0, 16, 0, last);
    assert(memcmp(out_of_range, last, sizeof last) == 0);
}

static void the_inputs_reach_the_generator(void)
{
    /* spiral's pattern follows the pass, and the same track and length give the same mask again */
    const dk_generator_info *g = generators_find_name("spiral");
    mask_t a, b, c;
    make(g, 3, 0, 4, 32, a);
    make(g, 3, 0, 4, 32, b);
    make(g, 3, 0, 5, 32, c);
    assert(memcmp(a, b, sizeof a) == 0 && memcmp(a, c, sizeof a) != 0);
    make(g, 3, 0, 4, 31, c);
    assert(memcmp(a, c, sizeof a) != 0);
}

static void the_steps_past_the_track_are_left_to_the_pattern(void)
{
    mask_t m;
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        make(&dk_generators[i], 3, 0, 5, 20, m);
        for (uint32_t s = 20; s < GENERATOR_MAX_STEPS; ++s)
            assert(step_set(m, s));
    }
}

static void a_generator_and_a_parameter_are_found_by_name_and_by_the_hash_of_the_name(void)
{
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        const dk_generator_info *g = &dk_generators[i];
        assert(generators_find_name(g->name) == g);
        assert(generators_find_hash(name_hash(g->name)) == g);
        for (uint32_t p = 0; p < g->param_count; ++p)
            assert(generators_param_hash(g, p) == name_hash(g->params[p].name));
    }
    assert(generators_find_name("spiral") != generators_find_name("gravity"));
    assert(generators_find_name("zebra") == 0 && generators_find_name("") == 0);
    assert(generators_find_hash(name_hash("zebra")) == 0);
}

/* Stored values name a generator and a parameter by the hash of the name: two names that meet would read each other's values. */
static void
the_hashes_of_the_generator_names_differ_and_so_do_those_of_each_generators_parameters(void)
{
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        for (uint32_t j = i + 1; j < dk_generators_count; ++j)
            assert(name_hash(dk_generators[i].name) != name_hash(dk_generators[j].name));
        const dk_generator_info *g = &dk_generators[i];
        for (uint32_t p = 0; p < g->param_count; ++p) {
            for (uint32_t q = p + 1; q < g->param_count; ++q)
                assert(generators_param_hash(g, p) != generators_param_hash(g, q));
        }
    }
}

/* The density of both generators follows the track's length: asked for more than the track has, every step plays, however long the track. */
static void the_density_of_a_generator_follows_the_length_of_the_track(void)
{
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        const dk_generator_info *g = &dk_generators[i];
        assert(g->params[0].kind == DK_GENERATOR_LENGTH_VALUE && g->params[0].max == 128);
        const uint32_t lengths[3] = {5, 16, 100};
        for (uint32_t l = 0; l < 3; ++l) {
            mask_t m;
            make(g, 128, 0, 0, lengths[l], m);
            assert(hits(m, lengths[l]) == lengths[l]);
        }
    }
}

static void a_parameter_value_is_held_to_its_declared_range(void)
{
    const dk_generator_info *g = generators_find_name("gravity");
    assert(generators_param_clamp(g, 0, 100000) == 128 && generators_param_clamp(g, 0, -3) == 0);
    assert(generators_param_clamp(g, 1, 99) == 2 && generators_param_clamp(g, 1, -1) == 0);
    assert(generators_param_clamp(g, 1, 1) == 1);
}

static void the_table_describes_each_generator_for_a_page(void)
{
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        const dk_generator_info *g = &dk_generators[i];
        assert(g->run != 0 && g->name[0] && g->label[0] && g->description[0]);
        assert(g->param_count <= 4);
        for (uint32_t p = 0; p < g->param_count; ++p) {
            const dk_generator_param *param = &g->params[p];
            assert(param->min <= param->default_value && param->default_value <= param->max);
            assert(param->kind != DK_GENERATOR_CHOICE ||
                   (param->min == 0 && param->max == (int32_t)param->choice_count - 1));
        }
    }
    const dk_generator_info *gravity = generators_find_name("gravity");
    assert(gravity->param_count == 2 && strcmp(gravity->params[0].name, "density") == 0);
    assert(gravity->params[1].kind == DK_GENERATOR_CHOICE && gravity->params[1].choice_count == 3);
    assert(strcmp(gravity->params[1].choices[2], "Broken") == 0);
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
    a_value_outside_its_declared_range_is_held_to_it();
    the_inputs_reach_the_generator();
    a_generator_and_a_parameter_are_found_by_name_and_by_the_hash_of_the_name();
    the_hashes_of_the_generator_names_differ_and_so_do_those_of_each_generators_parameters();
    the_density_of_a_generator_follows_the_length_of_the_track();
    a_parameter_value_is_held_to_its_declared_range();
    the_table_describes_each_generator_for_a_page();
    return 0;
}
