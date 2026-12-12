/* message_text.h: the width of the stock Message window's text and the cut of a line to its box.
   The window draws in its own font, wider than the list font of <dk/platform/ui_text.h>. Advances in pixels, measured on rendered frames of both SHARC devices (OS versions per AGENTS.md): a space 3, '.' 2,
   'I' 2 and '1' 4, 'L' and 'T' 4, 'M' and 'X' 6, every other glyph 5. A glyph not measured yet (W, Y, Z, K, Q, V, B, G, P, the other digits) takes the widest, 6, so a cut errs short.
   The box is 111 pixels wide outside, its border at x 9 and 119, so 109 inside; a line gets 104 pixels, 2 or 3 pixels of margin on each side. */
#ifndef UI_MESSAGE_TEXT_H
#define UI_MESSAGE_TEXT_H
#include <stdint.h>

#define UI_MESSAGE_PX 104

static inline int ui_message_adv(char c)
{
    switch (c) {
    case ' ':
        return 3;
    case '.':
    case 'I':
        return 2;
    case '1':
    case 'L':
    case 'T':
        return 4;
    case 'M':
    case 'X':
        return 6;
    case 'A':
    case 'C':
    case 'D':
    case 'E':
    case 'F':
    case 'H':
    case 'N':
    case 'O':
    case 'R':
    case 'S':
    case 'U':
    case '2':
    case '3':
        return 5;
    default:
        return 6;
    }
}

/* The width of `s` in pixels. */
static inline int ui_message_px(const char *s)
{
    int w = 0;
    for (; *s; s++)
        w += ui_message_adv(*s);
    return w;
}

/* Copies whole glyphs of `text` into `buf` (`size` bytes) while the line stays within UI_MESSAGE_PX. */
static inline void ui_message_cut(char *buf, uint32_t size, const char *text)
{
    uint32_t n = 0;
    int w = 0;
    while (text && text[n] && n + 1 < size) {
        w += ui_message_adv(text[n]);
        if (w > UI_MESSAGE_PX)
            break;
        buf[n] = text[n];
        n++;
    }
    buf[n] = 0;
}

#endif
