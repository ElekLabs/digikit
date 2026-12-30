/* key_text: the text of the keys of a binding, for example FUNC+LEFT and TRK+TRIG 1-16. */
#ifndef SHORTCUT_KEY_TEXT_H
#define SHORTCUT_KEY_TEXT_H
#include <dk/core/line_text.h>

/* The longest text of a pair and its NUL: PAGE_TRIG+LEVEL_PUSH and a group of the same length. */
#define KEY_TEXT_BYTES 24

/* Adds to `t` the hold key, `+`, the press key or the range of `count` keys from `press`. No hold key (0) shows the press alone; no keys (a count of 0) show nothing. The names are those of the panel of
 * `device` (dk_module_ctx_device). */
void key_text_add(dk_line_text *t, uint32_t device, uint32_t hold, uint32_t press, uint32_t count);

#endif
