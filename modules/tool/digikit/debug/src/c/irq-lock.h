#ifndef DK_DEBUG_IRQ_LOCK_H
#define DK_DEBUG_IRQ_LOCK_H

#include <stdint.h>

/* Mask every interrupt, and put back what was there. A host build has no interrupts. */
static inline uint16_t irq_lock(void)
{
#ifdef __m68k__
    uint16_t sr;
    __asm__ volatile("move.w %%sr,%0\n\tmove.w #0x2700,%%sr" : "=d"(sr) : : "memory", "cc");
    return sr;
#else
    return 0;
#endif
}

static inline void irq_unlock(uint16_t sr)
{
#ifdef __m68k__
    __asm__ volatile("move.w %0,%%sr" : : "d"(sr) : "memory", "cc");
#else
    (void)sr;
#endif
}

#endif
