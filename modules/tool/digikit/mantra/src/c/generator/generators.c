/* generators: see generators.h. */
#include "generators.h"

#include "name_hash.h"
#include "script_name.h"
#include "script_store.h"

uint32_t generators_count(void)
{
    return dk_generators_count + script_store_count();
}

const dk_generator_info *generators_at(uint32_t index)
{
    return index < dk_generators_count ? &dk_generators[index]
                                       : script_store_at(index - dk_generators_count);
}

int generators_is_built_in(const char *name)
{
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        if (script_name_clashes(dk_generators[i].name, name))
            return 1;
    }
    return 0;
}

uint32_t generators_id(const dk_generator_info *g)
{
    const uint32_t content = script_store_content(g);
    return content ? content : name_hash(g->name);
}

const dk_generator_info *generators_find_id(uint32_t id)
{
    for (uint32_t i = 0; i < generators_count(); ++i) {
        const dk_generator_info *g = generators_at(i);
        if (generators_id(g) == id)
            return g;
    }
    return 0;
}

const dk_generator_info *generators_find_name(const char *name)
{
    for (uint32_t i = 0; i < generators_count(); ++i) {
        const dk_generator_info *g = generators_at(i);
        if (script_name_order(g->name, name) == 0)
            return g;
    }
    return 0;
}

const dk_generator_info *generators_find_hash(uint32_t hash)
{
    for (uint32_t i = 0; i < generators_count(); ++i) {
        const dk_generator_info *g = generators_at(i);
        if (name_hash(g->name) == hash)
            return g;
    }
    return 0;
}

uint32_t generators_param_hash(const dk_generator_info *g, uint32_t index)
{
    return name_hash(g->params[index].name);
}

int32_t generators_param_clamp(const dk_generator_info *g, uint32_t index, int32_t value)
{
    const dk_generator_param *p = &g->params[index];
    return dk_generator_clamp(value, p->min, p->max);
}

void generators_make_steps(const dk_generator_info *g, const int32_t values[GENERATOR_MAX_PARAMS],
                           uint32_t pass, uint32_t length, uint32_t track,
                           uint8_t out[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        out[b] = 0;
    if (length > GENERATOR_MAX_STEPS)
        length = GENERATOR_MAX_STEPS;
    if (length > 0) {
        const dk_generator_inputs in = {pass, length, track, 0};
        g->run(values, &in, out);
    }
    generators_play_past_length(length, out);
}

int generators_reads_trigs(const dk_generator_info *g)
{
    return g->script && g->script->reads_trigs;
}

void generators_play_past_length(uint32_t length, uint8_t mask[GENERATOR_MASK_BYTES])
{
    for (uint32_t s = length; s < GENERATOR_MAX_STEPS; ++s)
        mask[s >> 3] = (uint8_t)(mask[s >> 3] | (1u << (s & 7)));
}

void generators_all_steps(uint8_t out[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        out[b] = 0xff;
}

void generators_copy_mask(uint8_t to[GENERATOR_MASK_BYTES],
                          const uint8_t from[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        to[b] = from[b];
}
