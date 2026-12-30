/* test/relay-chain-user: calls one export of each relay chain service in `init`; the calls make the hard needs, so the card loads both services. */
#include <dk/core/module.h>

uint32_t relay_chain_first_value(void);
uint32_t relay_chain_second_value(void);

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    /* the calls are the hard needs; the values are not the test's (a call from init can find its service not yet running) */
    volatile uint32_t sum = relay_chain_first_value() + relay_chain_second_value();
    (void)sum;
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
