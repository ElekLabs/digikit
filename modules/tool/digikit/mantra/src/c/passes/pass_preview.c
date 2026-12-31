/* pass_preview: see pass_preview.h. */
#include "pass_preview.h"

#include "../generator/generators.h"

/* Passes that follow each other use different slots. */
static uint32_t slot_of(uint32_t pass)
{
    return pass % PASS_PREVIEW_SIZE;
}

static int is_requested_for(const pass_preview *p, uint32_t track, const pass_inputs *inputs)
{
    return p->track == track && p->inputs.length && pass_inputs_equal(&p->inputs, inputs);
}

static int has_pass(const pass_preview *p, uint32_t pass)
{
    const uint32_t i = slot_of(pass);
    return (p->stored >> i & 1u) && p->pass[i] == pass;
}

void pass_preview_init(pass_preview *p)
{
    p->track = 0;
    p->inputs.length = 0; /* no request: a track has 1 step or more */
    p->first = 0;
    p->end = 0;
    p->stored = 0;
}

void pass_preview_request(pass_preview *p, uint32_t track, const pass_inputs *inputs,
                          uint32_t first, uint32_t end)
{
    if (!is_requested_for(p, track, inputs)) {
        p->stored = 0;
        p->track = track;
        p->inputs = *inputs;
    }
    p->first = first;
    p->end = end - first > PASS_PREVIEW_SIZE ? first + PASS_PREVIEW_SIZE : end;
}

int pass_preview_find(const pass_preview *p, uint32_t pass, uint8_t out[GENERATOR_MASK_BYTES])
{
    if (!has_pass(p, pass))
        return 0;
    generators_copy_mask(out, p->steps[slot_of(pass)]);
    return 1;
}

int pass_preview_next_missing(const pass_preview *p, pass_request *out)
{
    for (uint32_t n = p->first; n < p->end; ++n) {
        if (!has_pass(p, n)) {
            *out = (pass_request){.inputs = p->inputs, .track = p->track, .pass = n};
            return 1;
        }
    }
    return 0;
}

void pass_preview_store(pass_preview *p, const pass_request *made,
                        const uint8_t steps[GENERATOR_MASK_BYTES])
{
    if (!is_requested_for(p, made->track, &made->inputs))
        return;
    const uint32_t i = slot_of(made->pass);
    p->pass[i] = made->pass;
    p->stored |= 1u << i;
    generators_copy_mask(p->steps[i], steps);
}
