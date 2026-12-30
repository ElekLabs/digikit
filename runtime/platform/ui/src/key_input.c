/* core/ui: the seams of core/input (key_input.h). */
#include "key_input.h"
#include "view_pool.h"
#include "screen_event.h"
#include <dk/shared/log_kinds.h>

#ifdef __m68k__
#pragma GCC optimize("no-jump-tables")
#endif

/* the info table of core/input, found by name when the image is linked: data, no code of core/input */
extern const uintptr_t input_keys_info[];

#define KEYS_MAGIC 0x4b455953u /* 'KEYS' */
#define KEYS_NEEDED_VERSION 2u

#define KEY_CAPTURE_READER_UI 1u /* `reader` of DK_LOG_KEY_CAPTURE_ABSENT */

static uint32_t g_absent_logged;

/* The table is there and new enough. When it is not, core/ui answers as if no key were down (and every press is a new down), and says so once: the FUNC bit of an encoder turn is lost. */
static int have_seams(void)
{
    uint32_t magic_ok = input_keys_info[KEY_INPUT_W_MAGIC] == KEYS_MAGIC;
    uint32_t version = magic_ok ? (uint32_t)input_keys_info[KEY_INPUT_W_VERSION] : 0;
    if (version >= KEYS_NEEDED_VERSION)
        return 1;
    if (!g_absent_logged) {
        g_absent_logged = 1;
        uint32_t args[5] = {KEY_CAPTURE_READER_UI, version, 0, 0, 0};
        dk_log_event(DK_LOG_KEY_CAPTURE_ABSENT, DK_LOG_F_KEEP, args);
    }
    return 0;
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

int32_t key_input_down(void *fw, uint32_t key)
{
    (void)fw;
    if (!have_seams())
        return 0;
    uint32_t code = ui_code_of_key((dk_key)key);
    const uint32_t *table = (const uint32_t *)input_keys_info[KEY_INPUT_W_CAPTURE];
    return code != 0 && code < input_keys_info[KEY_INPUT_W_CAPTURE_LEN] && table[code] != 0;
}
