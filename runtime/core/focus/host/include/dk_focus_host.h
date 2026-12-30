/* dk_focus_host.h: what the static library of dkrt-focus-host adds to <dk/ui/controls/focus.h>: the block clock of a hosted test. */
#ifndef DK_FOCUS_HOST_H
#define DK_FOCUS_HOST_H
#include <stdint.h>

/* The block clock reading (1500 a second) the focus sees from now on; 0 at the start. */
void dk_focus_host_set_now(uint32_t blocks);

#endif
