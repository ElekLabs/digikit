/* <dk/ui/layout/text_fit.h>: fit a text into a width. Layout in the horizontal direction: the room is in pixels, the text is measured with the canvas (`dk_canvas.text_width`). It is
   the one place that copies a text into a bounded buffer and cuts it by whole characters; the components that print a text in a box (parameter cell, side panel, title bar, search bar) call
   it. Stateless plain C; no allocation, no static state, no macro. The buffer `out` holds `cap + 1` characters. */
#ifndef DK_UI_LAYOUT_TEXT_FIT_H
#define DK_UI_LAYOUT_TEXT_FIT_H
#include <stdint.h>
#include <dk/platform/canvas.h>

/**
 * Appends the start of `text` to `out`: at most `max_chars` characters, and never past `cap` characters in all. The result is terminated.
 * @param out the buffer, `cap + 1` characters; holds `n` characters now
 * @param n the characters in `out` now
 * @param cap the most characters `out` takes
 * @param text the text; NULL appends nothing
 * @param max_chars the most characters of `text` to take
 * @return the characters in `out` after the append
 */
static inline uint32_t dk_text_append(char *out, uint32_t n, uint32_t cap, const char *text,
                                      uint32_t max_chars)
{
    for (const char *p = text; p && *p && max_chars && n < cap; p++, max_chars--)
        out[n++] = *p;
    out[n] = 0;
    return n;
}

/**
 * Cuts `out` by whole characters until it is no wider than `max_px`, measured with the canvas. A canvas without `text_width` cuts nothing; a room under 1 pixel cuts all.
 * @param c the canvas that measures
 * @param out the text, `n` characters; terminated again after the cut
 * @param n the characters in `out`
 * @param max_px the room in pixels
 * @return the characters left in `out`
 */
static inline uint32_t dk_text_fit(const dk_canvas *c, char *out, uint32_t n, int32_t max_px)
{
    if (max_px < 1)
        n = 0;
    out[n] = 0;
    while (n && c->text_width && c->text_width(c, out) > max_px)
        out[--n] = 0;
    return n;
}
#endif
