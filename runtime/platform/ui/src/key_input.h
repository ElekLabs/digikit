/* core/ui: the seams of core/input as the three functions of `ui_view_fw` (view_pool.h), and the one function that core/input calls back. They reach core/input through its info table
   `input_keys_info` (version 2 or newer) and link to no code of it. A table of an older version, or none, gives the stock behaviour: every press is a new down, nothing is claimed. */
#ifndef DK_UI_KEY_INPUT_H
#define DK_UI_KEY_INPUT_H
#include <stdint.h>

/* The information words of core/input's table, in the order of runtime/platform/input/src/rs/src/keys_info.rs. */
enum {
    KEY_INPUT_W_MAGIC,
    KEY_INPUT_W_VERSION,
    KEY_INPUT_W_NEW_DOWN = 5,
    KEY_INPUT_W_CLAIM,
    KEY_INPUT_W_ROUTE_SET,
    KEY_INPUT_W_UNWIND,
    KEY_INPUT_W_CAPTURE, /* one receiver word per firmware key index: 0 while the key is up */
    KEY_INPUT_W_CAPTURE_LEN,
    KEY_INPUT_WORDS = 11
};

/* The route function core/ui gives core/input (once, with `key_input_start`): `route(cookie, code, flags)`. */
typedef int32_t (*key_input_route)(uint32_t cookie, uint32_t code, uint32_t flags);

/* Gives core/input the route function. Called once, when the first view is opened. */
void key_input_start(key_input_route route);

int32_t key_input_new_down(void *fw, uint32_t code, uint32_t flags);
void key_input_claim(void *fw, uint32_t code, uint32_t cookie);
void key_input_unwind(void *fw, uint32_t cookie, int call);
int32_t key_input_down(void *fw, uint32_t key);

#endif
