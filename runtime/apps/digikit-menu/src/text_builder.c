/* The text builder of the menu: a small fixed buffer that texts and numbers are appended to, cut when full (text_builder.h). */
#include <stdint.h>
#include "dkrt.h"
#include "text_builder.h"

void t_init(txt *t)
{
    t->n = 0;
    t->b[0] = 0;
}

txt *t_c(txt *t, char c)
{
    if (c && t->n < (int)sizeof t->b - 1) {
        t->b[t->n++] = c;
        t->b[t->n] = 0;
    }
    return t;
}

txt *t_s(txt *t, const char *s)
{
    while (*s)
        t_c(t, *s++);
    return t;
}

txt *t_b(txt *t, const uint8_t *s, int max)
{
    for (int i = 0; i < max && s[i]; i++)
        t_c(t, (char)s[i]);
    return t;
}

/* The name of a missing module as the runtime keeps it (usb-bulk), in upper case. */
txt *t_needs(txt *t, const uint8_t *s)
{
    for (int i = 0; i < DKRT_NEEDS_LEN && s[i]; i++)
        t_c(t, (char)(s[i] >= 'a' && s[i] <= 'z' ? s[i] - 32 : s[i]));
    return t;
}

txt *t_num(txt *t, uint32_t v)
{
    char tmp[10];
    int k = 0;
    do {
        tmp[k++] = (char)('0' + v % 10);
        v /= 10;
    } while (v);
    while (k)
        t_c(t, tmp[--k]);
    return t;
}

txt *t_int(txt *t, int32_t v)
{
    if (v < 0) {
        t_c(t, '-');
        return t_num(t, (uint32_t)(-v));
    }
    return t_num(t, (uint32_t)v);
}

char upper(char c)
{
    return c >= 'a' && c <= 'z' ? (char)(c - 32) : c;
}

void copy_text(uint8_t *dst, int max, const char *s)
{
    int n = 0;
    while (n < max - 1 && s[n]) {
        dst[n] = (uint8_t)s[n];
        n++;
    }
    while (n < max)
        dst[n++] = 0;
}
