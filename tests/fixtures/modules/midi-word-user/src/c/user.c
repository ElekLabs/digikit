/* test/midi-word-user: the call of one export in `init` makes the hard need, so the card loads the service. */
#include <dk/core/module.h>

uint32_t midi_word_value(void);

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    volatile uint32_t value = midi_word_value();
    (void)value;
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
