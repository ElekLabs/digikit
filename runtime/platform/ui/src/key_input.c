/* core/ui: the seams of core/input (key_input.h). */
#include "key_input.h"
#include "view_pool.h"

#ifdef __m68k__
#pragma GCC optimize("no-jump-tables")
#endif

/* the info table of core/input, found by name when the image is linked: data, no code of core/input */
extern const uintptr_t input_keys_info[];

#define KEYS_MAGIC 0x4b455953u /* 'KEYS' */
#define KEYS_NEEDED_VERSION 2u

static int have_seams(void)
{
    return input_keys_info[KEY_INPUT_W_MAGIC] == KEYS_MAGIC &&
           input_keys_info[KEY_INPUT_W_VERSION] >= KEYS_NEEDED_VERSION;
}

void key_input_start(key_input_route route)
{
    if (have_seams())
        ((void (*)(key_input_route))input_keys_info[KEY_INPUT_W_ROUTE_SET])(route);
}

int32_t key_input_new_down(void *fw, uint32_t code, uint32_t flags)
{
    (void)fw;
    if (!have_seams())
        return (flags & DK_UI_KEY_DOWN) != 0;
    return ((int32_t (*)(uint32_t))input_keys_info[KEY_INPUT_W_NEW_DOWN])(code);
}

void key_input_claim(void *fw, uint32_t code, uint32_t cookie)
{
    (void)fw;
    if (have_seams())
        ((void (*)(uint32_t, uint32_t))input_keys_info[KEY_INPUT_W_CLAIM])(code, cookie);
}

void key_input_unwind(void *fw, uint32_t cookie, int call)
{
    (void)fw;
    if (have_seams())
        ((void (*)(uint32_t, uint32_t))input_keys_info[KEY_INPUT_W_UNWIND])(cookie, (uint32_t)call);
}
