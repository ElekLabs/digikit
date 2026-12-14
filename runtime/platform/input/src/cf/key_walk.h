/* core/input: the key walk, entered by key-walk.s. */
#ifndef KEY_WALK_H
#define KEY_WALK_H

#include <stdint.h>
#include "key_capture.h"

/* The walk over `c`: every subscriber is offered the event, then `c` decides. 1 when the event is consumed (the hook returns 1 to the walker's caller), 0 when the stock walker runs. */
uint32_t key_walk_with(key_capture *c, void *vc, void *ev);

/* The walk of the image: key_walk_with over the one KeyCapture. Called by key-walk.s. */
uint32_t key_walk(void *vc, void *ev);

#endif
