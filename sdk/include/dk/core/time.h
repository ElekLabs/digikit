/* <dk/core/time.h>: the block clock (dk_time_blocks). Hand-written.

   dk_time_blocks() counts the DSP's blocks since boot, 1500 a second, and wraps after about 33 days. Subtract two readings as unsigned numbers. It
   reads one word and is callable from any task. It is 0 when the image has no block counter and no core/health. */
#ifndef DK_TIME_H
#define DK_TIME_H
#include <stdint.h>

/* Declared here as <dk/runtime/gen/imports.h> has it: a drawing header includes this file, and must not bring every import with it. */
uint32_t dk_time_blocks(void);

#define DK_BLOCKS_PER_SECOND 1500u
#endif
