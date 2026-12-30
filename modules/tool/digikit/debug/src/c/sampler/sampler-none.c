/* The sampler of a build that must not have one (Syntakt: PIT1 configures its FPGA): every operation answers "not available". */
#include "sampler.h"

void sampler_init(void)
{
}
void sampler_tick(void)
{
}
void sampler_stop(void)
{
}

int32_t sampler_command(const uint8_t *body, uint32_t len, uint8_t *out)
{
    int32_t bad = sampler_check(body, len);
    if (bad)
        return bad;
    return sampler_put_state(out, SAMPLER_UNAVAILABLE, 0u, 0u);
}

int32_t sampler_read(const uint8_t *body, uint8_t *out)
{
    SampleWindow none;
    none.taken = none.idle = none.handler = none.outside = none.dropped = none.rows = 0;
    sampler_put_state(out, SAMPLER_UNAVAILABLE, 0u, 0u);
    sampler_put_counts(out, &none, ((uint32_t)body[4] << 8) | body[5]);
    return SAMPLER_PAGE_HEADER;
}
