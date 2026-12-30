/* key_text: see key_text.h. */
#include "key_text.h"

#include <dk/core/key_names.h>

void key_text_add(dk_line_text *t, uint32_t device, uint32_t hold, uint32_t press, uint32_t count)
{
    char keys[DK_KEY_NAMES_PRESS_BYTES];
    if (hold) {
        dk_line_text_add(t, dk_key_name(device, hold));
        dk_line_text_add(t, "+");
    }
    /* a binding with no keys still shows the name of `press` (none: an empty name) */
    dk_key_names_press(keys, device, press, count ? count : 1);
    dk_line_text_add(t, keys);
}
