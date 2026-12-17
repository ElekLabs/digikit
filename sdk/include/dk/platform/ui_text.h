/* ui_text.h: pixel widths and pixel padding of list text, shared by core/ui and the menu of the system package.
   The list font is not monospace: each character takes its glyph width plus one pixel (a letter or digit 4, a space 3, '.' 2, '~' 5), from the
   width table of <dk/ui/metrics/font_metrics.h> (generated from sdk/design, the one source of the stock widths; measured on the firmware list font).
   A character outside 0x20 to 0x7e, such as 0x01, draws nothing and takes 4 pixels, so it pads a column the width of one letter. */
#ifndef DK_UI_TEXT_H
#define DK_UI_TEXT_H
#include <stdint.h>
#include <dk/ui/metrics/font_metrics.h>

#define DK_UI_PAD '\x01'

/* The width of `s` in pixels. */
static inline int dk_ui_px_of(const char *s)
{
    int w = 0;
    for (; *s; s++) {
        int cw = dk_font_char_width(0, (unsigned char)*s);
        w += cw ? cw + DK_FONT_SMALL_SPACING : 4;
    }
    return w;
}

/* Appends spaces (3 pixels) and PAD (4 pixels) to the NUL terminated text `buf` of `len` characters until it is `px` pixels wide or the next step
   would pass it; never past `size - 1` characters. Returns the new length. */
static inline int dk_ui_pad_px(char *buf, int len, int size, int px)
{
    int rest = px - dk_ui_px_of(buf);
    while (rest >= 3 && rest % 4 && len < size - 1) {
        buf[len++] = ' ';
        rest -= 3;
    }
    for (; rest >= 4 && len < size - 1; rest -= 4)
        buf[len++] = DK_UI_PAD;
    buf[len] = 0;
    return len;
}

/* As dk_ui_pad_px, with spaces only, to the nearest 3 pixels: for text in a font that draws PAD (the choice popup shows a box for 0x01; the list does not). */
static inline int dk_ui_pad_spaces(char *buf, int len, int size, int px)
{
    for (int rest = px - dk_ui_px_of(buf); rest >= 2 && len < size - 1; rest -= 3)
        buf[len++] = ' ';
    buf[len] = 0;
    return len;
}

#endif
