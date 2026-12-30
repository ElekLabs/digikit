/* capitals.h: the menu shows text in capitals, a module's name among it; the module and the registry keep the declared text. Hand-written. */
#ifndef CAPITALS_H
#define CAPITALS_H
#include <stdint.h>

char upper(char c);
/* The `len` bytes of `text`, or up to its NUL, in capitals: cut to the `room` bytes of `out` and NUL ended. `out` may be `text`. */
void capitals(char *out, uint32_t room, const char *text, uint32_t len);

#endif
