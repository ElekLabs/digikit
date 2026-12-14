/* core/input: the seams that core/ui calls through `input_keys_info` (keys_info.h), over the one KeyCapture of the image, and the address of its tables. */
#ifndef KEY_SEAMS_H
#define KEY_SEAMS_H

#include <stdint.h>
#include "key_capture.h"

/* The one KeyCapture of the image: key_walk.c and the seams below use it; key-walk.s adds to its first counter. */
extern key_capture key_capture_state;

int32_t key_new_down(uint32_t code);
void key_claim(uint32_t code, uint32_t cookie);
void key_route_set(key_route_fn route);
void key_unwind(uint32_t cookie, uint32_t call);

#endif
