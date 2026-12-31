/* Track inputs for the page tests: spiral, gravity and a made-up generator with four params. */
#ifndef FAKE_TRACK_INPUT_H
#define FAKE_TRACK_INPUT_H
#include <assert.h>
#include <string.h>

#include "generator/generators.h"
#include "page/mantra_steps.h"
#include "page/track_input.h"

static const char *const maps[] = {"Four on the floor", "Offbeat-led", "Broken"};
static const dk_generator_param four_params[4] = {
    {"a", "Alpha", DK_GENERATOR_VALUE, 0, 9, 1, 0, 0},
    {"b", "Beta", DK_GENERATOR_VALUE, -32, 31, 0, 0, 0},
    {"c", "Gamma", DK_GENERATOR_CHOICE, 0, 2, 0, 3, maps},
    {"d", "Delta", DK_GENERATOR_VALUE, 0, 64, 4, 0, 0},
};
/* The module's generators, then the made-up one. */
static dk_generator_info table[3];
enum { SPIRAL, GRAVITY, QUAD };

static inline void build_table(void)
{
    const dk_generator_info *real_spiral = generators_find_name("spiral");
    const dk_generator_info *real_gravity = generators_find_name("gravity");
    assert(real_spiral && real_gravity);
    table[SPIRAL] = *real_spiral;
    table[GRAVITY] = *real_gravity;
    table[QUAD] = (dk_generator_info){"quad", "Quad", "", 4, four_params, 0, 0};
}

static inline const dk_generator_info *table_at(uint32_t index)
{
    return &table[index];
}

static inline track_setting setting_of(uint32_t index, uint32_t on, int32_t a, int32_t b, int32_t c,
                                       int32_t d)
{
    track_setting s = {.on = on, .generator = &table[index], .values = {a, b, c, d}};
    return s;
}

static inline track_input input_for(const track_setting *s, uint32_t length)
{
    return (track_input){.generator_at = table_at,
                         .generator_count = 3,
                         .track = 2,
                         .setting = s,
                         .length = length,
                         .position = PAGE_NO_PLAYHEAD};
}

static inline int same(const char *a, const char *b)
{
    return strcmp(a, b) == 0;
}

#endif
