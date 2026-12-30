#ifndef DK_DEBUG_PIT1_H
#define DK_DEBUG_PIT1_H

#include <stdint.h>

/* PIT1 as the timer of the sampler: what a run takes of the chip and gives back (MCF54418 reference manual, chapters 9, 17 and 38). The
 * firmware uses PIT1 only for a polled wait that no path of these devices calls. The caller of each function masks interrupts. */
typedef struct Pit1Port {
    uint32_t (*read)(uint32_t at, uint32_t bytes);
    void (*write)(uint32_t at, uint32_t bytes, uint32_t value);
    void (*log)(const char *message, uint32_t value);
    uint32_t vector;  /* the address of the vector word of PIT1 */
    uint32_t stock;   /* what the firmware holds there */
    uint32_t handler; /* the address of our handler */
} Pit1Port;

/* What a claim found and a release puts back. */
typedef struct Pit1Found {
    uint16_t modulus;
    uint8_t level, clock_off;
} Pit1Found;

/* Point the vector at the handler, start the timer and unmask the source, in this order. 0: the vector is not the firmware's, or the timer
 * runs; nothing changed. */
int pit1_claim(const Pit1Port *port, Pit1Found *found, uint16_t modulus);
/* Whether the timer and its vector are still as the claim set them. */
int pit1_held(const Pit1Port *port);
/* Source masked, timer stopped, flag cleared, then the firmware's vector word, only when the word is ours. The source stays masked. */
void pit1_release(const Pit1Port *port, const Pit1Found *found);

#endif
