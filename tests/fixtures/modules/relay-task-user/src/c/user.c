/* test/relay-task-user: calls one export of the relay task service in `init`; the call makes the hard need, so the card loads the service. */
#include <dk/core/module.h>

uint32_t relay_task_value(void);

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    /* the call is the hard need; the value is not the test's (a call from init can find its service not yet running) */
    volatile uint32_t value = relay_task_value();
    (void)value;
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
