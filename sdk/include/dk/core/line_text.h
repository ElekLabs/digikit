/**
 * @file dk/core/line_text.h
 * A line text is a line of a screen in capital letters, built from parts and cut to fit its buffer. It always ends with NUL.
 *
 * Use it for the text of a row that you build from words, names and numbers.
 * Start with `line_text_make`, then add the parts with `line_text_add` and `line_text_number`.
 */
#ifndef DK_CORE_LINE_TEXT_H
#define DK_CORE_LINE_TEXT_H
#include <stdint.h>

/** A line being built. */
typedef struct line_text {
    char *out;    /**< your buffer */
    uint32_t cap; /**< the size of the buffer in bytes */
    uint32_t len; /**< the length of the text */
} line_text;

/**
 * Makes an empty line in your buffer.
 * @param out the buffer
 * @param cap the size of the buffer in bytes, above 0
 * @return the line
 */
static inline line_text line_text_make(char *out, uint32_t cap)
{
    line_text t;
    t.out = out;
    t.cap = cap;
    t.len = 0;
    out[0] = 0;
    return t;
}

/**
 * Adds a text in capital letters, cut to fit.
 * @param t the line
 * @param part the text, ended by NUL
 */
static inline void line_text_add(line_text *t, const char *part)
{
    for (; *part && t->len + 1 < t->cap; part++) {
        const char c = *part;
        t->out[t->len++] = (char)(c >= 'a' && c <= 'z' ? c - 'a' + 'A' : c);
    }
    t->out[t->len] = 0;
}

/**
 * Adds a number in decimal, cut to fit.
 * @param t the line
 * @param n the number
 */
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
