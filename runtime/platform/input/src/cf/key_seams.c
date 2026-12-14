/* core/input: the seams over the one KeyCapture of the image (key_seams.h). */
#include "key_seams.h"

#ifdef __m68k__
#pragma GCC optimize("no-jump-tables")
#endif

/* .bss: all zero is the initial state */
key_capture key_capture_state;

int32_t key_new_down(uint32_t code)
{
    return key_capture_new_down(&key_capture_state, code);
}

void key_claim(uint32_t code, uint32_t cookie)
{
    key_capture_claim_view(&key_capture_state, code, cookie);
}

void key_route_set(key_route_fn route)
{
    key_capture_route_set(&key_capture_state, route);
}

void key_unwind(uint32_t cookie, uint32_t call)
{
    key_capture_unwind(&key_capture_state, cookie, call != 0);
}
