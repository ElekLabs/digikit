/* Host test of pass_preview: the requested passes and their stored steps. */
#undef NDEBUG
#include <assert.h>

#include "fakes/fake-jobs.h"
#include "fakes/fake-log.h"

#include "generator/generators.h"
#include "passes/pass_preview.h"

static pass_preview p;
static const uint8_t played[GENERATOR_MASK_BYTES] = {5};

static pass_inputs inputs_of_length(uint32_t length)
{
    return (pass_inputs){.generator = generators_id(generators_find_name("wander")),
                         .length = length};
}

static void store(const pass_inputs *inputs, uint32_t track, uint32_t pass)
{
    const pass_request made = {.inputs = *inputs, .track = track, .pass = pass};
    pass_preview_store(&p, &made, played);
}

static void the_missing_passes_are_named_in_order_and_at_most_32_are_requested(void)
{
    const pass_inputs inputs = inputs_of_length(16);
    pass_request next;
    uint8_t out[GENERATOR_MASK_BYTES];
    pass_preview_init(&p);
    assert(!pass_preview_next_missing(&p, &next));
    pass_preview_request(&p, 3, &inputs, 10, 100);
    for (uint32_t pass = 10; pass < 10 + PASS_PREVIEW_SIZE; ++pass) {
        assert(pass_preview_next_missing(&p, &next) && next.pass == pass && next.track == 3);
        assert(!pass_preview_find(&p, pass, out));
        store(&inputs, 3, pass);
        assert(pass_preview_find(&p, pass, out) && out[0] == 5);
    }
    assert(!pass_preview_next_missing(&p, &next) && "no more than 32");
}

static void another_track_or_other_inputs_remove_the_stored_steps(void)
{
    const pass_inputs inputs = inputs_of_length(16), other = inputs_of_length(24);
    uint8_t out[GENERATOR_MASK_BYTES];
    pass_preview_init(&p);
    pass_preview_request(&p, 3, &inputs, 0, 4);
    store(&inputs, 3, 0);
    pass_preview_request(&p, 3, &inputs, 0, 4);
    assert(pass_preview_find(&p, 0, out) && "the same request keeps them");
    pass_preview_request(&p, 3, &other, 0, 4);
    assert(!pass_preview_find(&p, 0, out));
    store(&inputs, 3, 0);
    store(&other, 4, 0);
    assert(!pass_preview_find(&p, 0, out) && "steps of other inputs or another track");
}

int main(void)
{
    the_missing_passes_are_named_in_order_and_at_most_32_are_requested();
    another_track_or_other_inputs_remove_the_stored_steps();
    return 0;
}
