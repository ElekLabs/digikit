/* <dk/ui/layout/text_fit.h>: fit a text into a width. Layout in the horizontal direction: the room is in pixels, the text is measured with the canvas (`dk_canvas.text_width`). It is
   the one place that copies a text into a bounded buffer and cuts it by whole characters; the components that print a text in a box (parameter cell, side panel, title bar, search bar) call
   it. Stateless plain C; no allocation, no static state, no macro. The buffer `out` holds `cap + 1` characters. */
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
 * Appends the start of `text` to `out`: at most `max_chars` characters, and never past `cap` characters in all. The result is terminated.
 * @param out the buffer, `cap + 1` characters; holds `n` characters now
 * @param n the characters in `out` now
 * @param cap the most characters `out` takes
 * @param text the text; NULL appends nothing
 * @param max_chars the most characters of `text` to take
 * @return the characters in `out` after the append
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
 * The width of `text` in `font` on `c`: by `text_width_in`, or for the small font by `text_width` of a canvas that has no `text_width_in`; 0 when the canvas cannot measure.
 * @param c the canvas that measures
 * @param font the font the text is drawn in
 * @param text the text
 * @return the width in pixels
 */
static inline int32_t dk_text_width_in(const dk_canvas *c, dk_font font, const char *text)
{
    if (c->text_width_in)
        return c->text_width_in(c, font, text);
    return font == DK_FONT_SMALL && c->text_width ? c->text_width(c, text) : 0;
}

/**
 * Cuts `out` by whole characters until it is no wider than `max_px`, measured with the canvas in `font`. A canvas that cannot measure cuts nothing; a room under 1 pixel cuts all.
 * @param c the canvas that measures
 * @param font the font the text is drawn in
 * @param out the text, `n` characters; terminated again after the cut
 * @param n the characters in `out`
 * @param max_px the room in pixels
 * @return the characters left in `out`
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
 * Cuts `out` by whole characters until it is no wider than `max_px`, measured with the canvas in the small font. A canvas without `text_width` cuts nothing; a room under 1 pixel cuts all.
 * @param c the canvas that measures
 * @param out the text, `n` characters; terminated again after the cut
 * @param n the characters in `out`
 * @param max_px the room in pixels
 * @return the characters left in `out`
 */
static inline uint32_t dk_text_fit(const dk_canvas *c, char *out, uint32_t n, int32_t max_px)
{
    return dk_text_fit_in(c, DK_FONT_SMALL, out, n, max_px);
}
#endif
