/* The menu's capitals (capitals.h). */
#include "capitals.h"

char upper(char c)
{
    return c >= 'a' && c <= 'z' ? (char)(c - 'a' + 'A') : c;
}

void capitals(char *out, uint32_t room, const char *text, uint32_t len)
{
    uint32_t n = 0;
    for (; n < len && n + 1 < room && text[n]; n++)
        out[n] = upper(text[n]);
    out[n] = 0;
}
