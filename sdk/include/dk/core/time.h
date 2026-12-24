/**
 * @file dk/core/time.h
 *
 * The block clock counts the DSP blocks since the device started, 1500 in a second.
 *
 * Use `dk_time_blocks()` to measure time. Subtract two values as unsigned numbers: the count wraps after about 33 days.
 * You can call it from any task. It returns 0 when the device has no block counter.
 */
#ifndef DK_TIME_H
#define DK_TIME_H
#include <stdint.h>

/* Declared here as <dk/runtime/gen/imports.h> has it: a drawing header includes this file, and must not bring every import with it. */
/** Returns the number of DSP blocks since the device started. It wraps. 0 when the device has no counter. */
uint32_t dk_time_blocks(void);

#define DK_BLOCKS_PER_SECOND 1500u
#endif
