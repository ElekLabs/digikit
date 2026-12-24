/**
 * @file dk/platform/ui_text.h
 *
 * These functions measure and pad the text of a list in pixels.
 *
 * Use them to line up columns in a list. The list font has a different width for each character: most letters and all digits take 4 pixels. "f", "j" and "t" take 3. "i", "l" and "." take 2. A space takes 3 and "~" takes 5.
 * A character outside 0x20 to 0x7e draws nothing and takes 4 pixels. DK_UI_PAD is such a character. */
#ifndef DK_UI_TEXT_H
#define DK_UI_TEXT_H
/* For maintainers: shared by core/ui and the menu of the system package. The widths come from <dk/ui/metrics/font_metrics.h> (generated from sdk/design, measured on the firmware list font). */
#include <stdint.h>
#include <dk/ui/metrics/font_metrics.h>

#define DK_UI_PAD '\x01'

/** Returns the width of the text `s` in pixels.
    @param s the text, ended by NUL */
static inline int dk_ui_px_of(const char *s)
{
    int w = 0;
    for (; *s; s++) {
        int cw = dk_font_char_width(0, (unsigned char)*s);
        w += cw ? cw + DK_FONT_SMALL_SPACING : 4;
    }
    return w;
}

/** Adds spaces and DK_UI_PAD to `buf` until the text is `px` pixels wide, or the next one would make it wider.
    @param buf the text, ended by NUL
    @param len the number of characters in `buf`
    @param size the size of `buf`
    @param px the width to reach, in pixels
    @return the new number of characters */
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

/** Adds spaces to `buf` until the text is about `px` pixels wide, to the nearest 3 pixels. Use it for the choice popup, which draws a box for DK_UI_PAD.
    @param buf the text, ended by NUL
    @param len the number of characters in `buf`
    @param size the size of `buf`
    @param px the width to reach, in pixels
    @return the new number of characters */
static inline int dk_ui_pad_spaces(char *buf, int len, int size, int px)
{
    for (int rest = px - dk_ui_px_of(buf); rest >= 2 && len < size - 1; rest -= 3)
        buf[len++] = ' ';
    buf[len] = 0;
    return len;
}

#endif
