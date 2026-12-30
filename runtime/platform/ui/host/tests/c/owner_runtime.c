/* The runtime's owner call (dkrt_owner_enter and dkrt_owner_leave of runtime/core/abi.toml) as the host tests see it: the running source, the record index plus one, 0 for the runtime. The
   tests of the callbacks of core/ui link the real src/owner_call.c over it and read `rt_source` from inside a callback. */
#include <stdint.h>

static uint32_t source;

uint32_t dkrt_owner_enter(uint32_t owner)
{
    uint32_t prev = source;
    source = owner + 1;
    return prev;
}

void dkrt_owner_leave(uint32_t prev)
{
    source = prev;
}

/* The running source now. */
uint32_t rt_source(void)
{
    return source;
}

/* Another module's code is running (or the runtime's, 0). */
void rt_set_source(uint32_t s)
{
    source = s;
}
