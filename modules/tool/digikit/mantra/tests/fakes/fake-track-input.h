/* Track inputs for the page tests: spiral, gravity and a made-up generator with four params. */
#ifndef FAKE_TRACK_INPUT_H
#define FAKE_TRACK_INPUT_H
#include <assert.h>
#include <string.h>

#include "generator/script_store.h"
#include "page/mantra_steps.h"
#include "page/track_input.h"

/* The fake shipped scripts, then a made-up one. */
static mantra_script table[3];
enum { SPIRAL, GRAVITY, QUAD };

static inline void build_table(void)
{
    script_store_init();
    const mantra_script *spiral = script_store_find_name("spiral");
    const mantra_script *gravity = script_store_find_name("gravity");
    assert(spiral && gravity);
    table[SPIRAL] = *spiral;
    table[GRAVITY] = *gravity;
    table[QUAD] = (mantra_script){
        .name = "quad",
        .declared = {.param_count = 4,
                     .params = {{"alpha", "", 0, 0, 9, 1},
                                {"beta", "", 0, -32, 31, 0},
                                {"gamma", "Four on the floor\0Offbeat-led\0Broken", 3, 0, 2, 0},
                                {"delta", "", 0, 0, 64, 4}}},
    };
}

static inline const mantra_script *table_at(uint32_t index)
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
