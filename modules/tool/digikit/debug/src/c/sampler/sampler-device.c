/* The device under the sampler: volatile access, the handler and its vector (gen_interrupt.h), the firmware's memory and the runtime's clock
 * and log. */
#include <dk/core/log.h>
#include <dk/core/time.h>
#include <dk/core/mem.h>

#include "../../gen_interrupt.h"
#include "sampler.h"

extern void dk_sampler_interrupt(void); /* sampler-isr.s */
SamplerShared dk_sampler_shared;

static uint32_t read(uint32_t at, uint32_t bytes)
{
    if (bytes == 1u)
        return *(volatile uint8_t *)at;
    if (bytes == 2u)
        return *(volatile uint16_t *)at;
    return *(volatile uint32_t *)at;
}

static void write(uint32_t at, uint32_t bytes, uint32_t value)
{
    if (bytes == 1u)
        *(volatile uint8_t *)at = (uint8_t)value;
    else if (bytes == 2u)
        *(volatile uint16_t *)at = (uint16_t)value;
    else
        *(volatile uint32_t *)at = value;
}

static void log_warning(const char *message, uint32_t value)
{
    dk_log(DK_LOG_WARN, message, value);
}

static SamplerPorts ports = {
    .pit = {.read = read,
            .write = write,
            .log = log_warning,
            .vector = DK_INTERRUPT_VECTOR_WORD,
            .stock = DK_INTERRUPT_STOCK},
    .shared = &dk_sampler_shared,
    .alloc = dk_fw_alloc,
    .free = dk_fw_free,
    .now = dk_time_blocks,
};

void sampler_init(void)
{
    ports.pit.handler = (uint32_t)dk_sampler_interrupt;
    sampler_setup(&ports);
}
