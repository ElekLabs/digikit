/* line_text: a line of the page in upper case, built from parts and cut to fit; it stays ended by NUL. */
#ifndef SHORTCUT_LINE_TEXT_H
#define SHORTCUT_LINE_TEXT_H
#include <stdint.h>

typedef struct line_text {
    char *out;
    uint32_t cap, len;
} line_text;

/* An empty line in the `cap` bytes at `out` (`cap` above 0). */
static inline line_text line_text_make(char *out, uint32_t cap)
{
    line_text t;
    t.out = out;
    t.cap = cap;
    t.len = 0;
    out[0] = 0;
    return t;
}

static inline void line_text_add(line_text *t, const char *part)
{
    for (; *part && t->len + 1 < t->cap; part++) {
        const char c = *part;
        t->out[t->len++] = (char)(c >= 'a' && c <= 'z' ? c - 'a' + 'A' : c);
    }
    t->out[t->len] = 0;
}

static inline void line_text_number(line_text *t, uint32_t n)
{
    char digits[11];
    uint32_t at = sizeof digits - 1;
    digits[at] = 0;
    do {
        digits[--at] = (char)('0' + n % 10u);
        n /= 10u;
    } while (n);
    line_text_add(t, digits + at);
}

#endif
