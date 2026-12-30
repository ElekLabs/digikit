#include "pit1.h"
#include "../../gen_interrupt.h"

#define PCSR 0xfc084000u
#define PMR 0xfc084002u
#define IMRL (DK_INTERRUPT_CONTROLLER + 0x0cu)
#define ICR (DK_INTERRUPT_CONTROLLER + 0x40u + DK_INTERRUPT_SOURCE)
#define SOURCE_BIT (1u << DK_INTERRUPT_SOURCE)
/* Peripheral slot 33 of the power management: a set bit is a stopped clock. */
#define PPMSR0 0xfc04002cu
#define PPMCR0 0xfc04002du
#define PPMHR0 0xfc040030u
#define SLOT 33u
#define SLOT_BIT (1u << (SLOT - 32u))

#define EN 0x01u
#define RLD 0x02u
#define PIF 0x04u
#define PIE 0x08u
#define PRESCALE 0x0500u /* the bus clock of 132 MHz divided by 32 */
#define RUN (PRESCALE | PIE | PIF | RLD | EN)

/* By read and write of the mask register; the caller masks, so nothing changes it between. */
static void source(const Pit1Port *port, int masked)
{
    uint32_t mask = port->read(IMRL, 4);
    port->write(IMRL, 4, masked ? mask | SOURCE_BIT : mask & ~SOURCE_BIT);
}

static void clock_back(const Pit1Port *port, int was_off)
{
    if (was_off)
        port->write(PPMSR0, 1, SLOT);
}

int pit1_claim(const Pit1Port *port, Pit1Found *found, uint16_t modulus)
{
    if (port->read(port->vector, 4) != port->stock)
        return 0;
    found->clock_off = (port->read(PPMHR0, 4) & SLOT_BIT) != 0u;
    if (found->clock_off)
        port->write(PPMCR0, 1, SLOT);
    if (port->read(PCSR, 2) & EN) {
        clock_back(port, found->clock_off);
        return 0;
    }
    found->level = (uint8_t)port->read(ICR, 1);
    found->modulus = (uint16_t)port->read(PMR, 2);
    source(port, 1);
    port->write(port->vector, 4, port->handler);
    port->write(ICR, 1, DK_INTERRUPT_LEVEL);
    port->write(PMR, 2, modulus);
    port->write(PCSR, 2, RUN);
    source(port, 0);
    return 1;
}

int pit1_held(const Pit1Port *port)
{
    return port->read(port->vector, 4) == port->handler && (port->read(PCSR, 2) | PIF) == RUN;
}

void pit1_release(const Pit1Port *port, const Pit1Found *found)
{
    uint32_t word;
    source(port, 1);
    port->write(PCSR, 2, 0u);
    port->write(PCSR, 2, PIF);
    word = port->read(port->vector, 4);
    if (word == port->handler)
        port->write(port->vector, 4, port->stock);
    else
        port->log("sampler: vector taken", word);
    port->write(ICR, 1, found->level);
    port->write(PMR, 2, found->modulus);
    clock_back(port, found->clock_off);
}
