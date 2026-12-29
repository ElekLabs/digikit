/**
 * @file dk/ui/layout/text_fit.h
 * The text fit functions cut a text by whole characters so that it fits a width in pixels.
 *
 * Use them before you draw a text in a small box. Copy the text with `dk_text_fit_append`, cut it with `dk_text_fit`, then draw the result. Your buffer must hold one character more than the limit that you give.
 */
#ifndef DK_UI_LAYOUT_TEXT_FIT_H
#define DK_UI_LAYOUT_TEXT_FIT_H
#include <stdint.h>
#include <dk/platform/canvas.h>

#ifdef DK_TEXT_CUT_COUNTED
/* The host story runner's count of the characters the components leave out (sdk/stories/run.c). */
void dk_text_cut_note(uint32_t chars);
#endif

/**
 * A component says that it draws only the first `kept` characters of `text` and that the rest cannot be reached (nothing scrolls to it). A story that does not declare a cut then fails.
 * The count is made in a host story build only; anywhere else this does nothing.
 * @param text the whole text; NULL leaves nothing out
 * @param kept the characters drawn
 */
static inline void dk_text_left_out(const char *text, uint32_t kept)
{
#ifdef DK_TEXT_CUT_COUNTED
    uint32_t n = 0;
    while (text && text[n])
        n++;
    if (n > kept)
        dk_text_cut_note(n - kept);
#else
    (void)text;
    (void)kept;
#endif
}

/**
 * Adds the start of `text` to `out`, and ends `out` with NUL.
 * @param out the buffer, `cap + 1` characters, with `n` characters now
 * @param n the number of characters in `out`
 * @param cap the most characters that `out` can hold
 * @param text the text; NULL adds nothing
 * @param max_chars the most characters to take from `text`
 * @return the number of characters in `out`
 */
static inline uint32_t dk_text_fit_append(char *out, uint32_t n, uint32_t cap, const char *text,
                                          uint32_t max_chars)
{
    for (const char *p = text; p && *p && max_chars && n < cap; p++, max_chars--)
        out[n++] = *p;
    out[n] = 0;
    return n;
}

/**
 * Returns the width of `text` in `font`.
 * @param c the canvas that measures; not NULL
 * @param font the font
 * @param text the text
 * @return the width in pixels; 0 when the canvas cannot measure
 */
static inline int32_t dk_text_width_in(const dk_canvas *c, dk_font font, const char *text)
{
    if (c->text_width_in)
        return c->text_width_in(c, font, text);
    return font == DK_FONT_SMALL && c->text_width ? c->text_width(c, text) : 0;
}

/**
 * Cuts `out` by whole characters until it is not wider than `max_px` in `font`.
 * @param c the canvas that measures; a canvas that cannot measure cuts nothing
 * @param font the font
 * @param out the text, `n` characters
 * @param n the number of characters in `out`
 * @param max_px the width in pixels; below 1 cuts all
 * @return the number of characters left
 */
static inline uint32_t dk_text_fit_in(const dk_canvas *c, dk_font font, char *out, uint32_t n,
                                      int32_t max_px)
{
    if (max_px < 1)
        n = 0;
    out[n] = 0;
    while (n && dk_text_width_in(c, font, out) > max_px)
        out[--n] = 0;
    return n;
}

/**
 * Does the same as `dk_text_fit_in`, in the small font.
 * @param c the canvas that measures; a canvas that cannot measure cuts nothing
 * @param out the text, `n` characters
 * @param n the number of characters in `out`
 * @param max_px the width in pixels; below 1 cuts all
 * @return the number of characters left
 */
static inline uint32_t dk_text_fit(const dk_canvas *c, char *out, uint32_t n, int32_t max_px)
{
    return dk_text_fit_in(c, DK_FONT_SMALL, out, n, max_px);
}
#endif
