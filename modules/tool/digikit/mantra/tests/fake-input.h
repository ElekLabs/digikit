/* The one place the host drivers of digikit/mantra build a `dk_input_event`: the shortcuts session changes the event, and only this file follows. A driver sends a key press or release or an
 * encoder turn to the view's input function and gets its answer. Included once by a driver. */
#ifndef FAKE_INPUT_H
#define FAKE_INPUT_H
#include <stdint.h>

#include <dk/platform/ui.h>

typedef int32_t fake_input_fn(void *arg, const dk_input_event *event);

static int32_t fake_input_key(fake_input_fn *input, void *arg, uint32_t code, uint32_t pressed)
{
    const dk_input_event e = {
        .kind = DK_INPUT_KEY, .control = code, .flags = pressed ? DK_INPUT_FLAG_DOWN : 0u};
    return input(arg, &e);
}

static int32_t fake_input_turn(fake_input_fn *input, void *arg, uint32_t encoder, int32_t delta,
                               uint32_t coarse)
{
    const dk_input_event e = {
        .kind = DK_INPUT_ENCODER, .control = encoder, .delta = delta, .coarse = coarse};
    return input(arg, &e);
}

/* The same turn with FUNC held. */
static int32_t fake_input_turn_func(fake_input_fn *input, void *arg, uint32_t encoder,
                                    int32_t delta, uint32_t coarse)
{
    const dk_input_event e = {.kind = DK_INPUT_ENCODER,
                              .control = encoder,
                              .delta = delta,
                              .coarse = coarse,
                              .flags = DK_INPUT_FLAG_FUNC};
    return input(arg, &e);
}

#endif
