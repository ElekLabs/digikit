/* core/ui-components: the scrolling text (<dk/ui/components/scroll_text.h>). The one source: part of the unit of the system package (part.c), and linked into a module that calls it (sdk/src/ui). */
#include <dk/ui/components/scroll_text.h>

DK_SCROLL_TEXT_API void dk_scroll_text_reset(dk_scroll_text *s)
{
    if (s) {
        s->offset = 0;
        s->forward = 0;
        s->pause = 0;
        s->carry = 0;
        s->started = 0;
    }
}

DK_SCROLL_TEXT_API uint32_t dk_scroll_text_identity(const char *text, uint32_t *len)
{
    uint32_t h = 2166136261u, n = 0;
    while (text && text[n]) {
        h = (h ^ (uint8_t)text[n]) * 16777619u;
        n++;
    }
    *len = n;
    return h;
}

DK_SCROLL_TEXT_API uint32_t dk_scroll_text_follow(dk_scroll_text *s, const char *text)
{
    uint32_t len, hash = dk_scroll_text_identity(text, &len);
    if (!s->has_text || s->text_len != len || s->text_hash != hash) {
        if (s->has_text)
            dk_scroll_text_reset(
                s); /* another text; a state that knew none keeps the time that was added to it */
        s->has_text = 1;
        s->text_len = len;
        s->text_hash = hash;
    }
    return len;
}

DK_SCROLL_TEXT_API void dk_scroll_text_wind(dk_scroll_text *s, int32_t ms)
{
    if (s && ms > 0)
        s->carry += (int32_t)((uint32_t)ms * DK_BLOCKS_PER_SECOND / 1000u);
}

DK_SCROLL_TEXT_API uint32_t dk_scroll_text_fit_in(const dk_canvas *c, dk_font font,
                                                  const char *text, int32_t room)
{
    char line[DK_CANVAS_TEXT_MAX + 1];
    uint32_t n = dk_text_fit_append(line, 0, DK_CANVAS_TEXT_MAX, text, DK_CANVAS_TEXT_MAX);
    return c ? dk_text_fit_in(c, font, line, n, room) : n;
}

DK_SCROLL_TEXT_API uint32_t dk_scroll_text_fit(const dk_canvas *c, const char *text, int32_t room)
{
    return dk_scroll_text_fit_in(c, DK_FONT_SMALL, text, room);
}

DK_SCROLL_TEXT_API void dk_scroll_text_step(dk_scroll_text *s, int32_t len, int32_t fit,
                                            int32_t pause_steps)
{
    if (!s)
        return;
    if (len <= fit) {
        s->offset = 0;
        return;
    }
    if (s->pause > 0) {
        s->pause++;
        if (s->pause > pause_steps) {
            s->pause = 0;
            s->forward = !s->forward;
        }
    } else if (!s->forward) {
        if (s->offset <= 1) {
            s->offset = 0;
            s->pause = 1;
        } else {
            s->offset--;
        }
    } else {
        s->offset++;
        if (len - s->offset <= fit)
            s->pause = 1;
    }
    if (s->offset > len - 1)
        s->offset = len - 1;
    if (s->offset < 0)
        s->offset = 0;
}

DK_SCROLL_TEXT_API void dk_scroll_text_advance_in(const dk_canvas *c, dk_font font,
                                                  const char *text, dk_scroll_text *s,
                                                  const dk_scroll_text_style *style)
{
    enum {
        MAX_ELAPSED = 1 << 16
    }; /* blocks: a longer time (or a clock that wrapped) counts as this */
    dk_scroll_text_style fallback;
    int32_t len, fit, step_blocks;
    uint32_t now, elapsed;
    if (!c || !s)
        return;
    if (!style) {
        fallback = dk_scroll_text_style_default();
        style = &fallback;
    }
    step_blocks = (int32_t)((uint32_t)style->step_ms * DK_BLOCKS_PER_SECOND / 1000u);
    if (style->step_ms < 1 || step_blocks < 1)
        return;
    len = (int32_t)dk_scroll_text_follow(s, text);
    fit = (int32_t)dk_scroll_text_fit_in(c, font, text, (int32_t)c->width);
    now = dk_time_blocks();
    elapsed = s->started ? now - s->clock : 0;
    s->started = 1;
    s->clock = now;
    s->carry += (int32_t)(elapsed > MAX_ELAPSED ? MAX_ELAPSED : elapsed);
    while (s->carry >= step_blocks) {
        s->carry -= step_blocks;
        dk_scroll_text_step(s, len, fit, style->pause_steps);
    }
}

DK_SCROLL_TEXT_API void dk_scroll_text_advance(const dk_canvas *c, const char *text,
                                               dk_scroll_text *s, const dk_scroll_text_style *style)
{
    dk_scroll_text_advance_in(c, DK_FONT_SMALL, text, s, style);
}

DK_SCROLL_TEXT_API uint32_t dk_scroll_text_offset(const dk_scroll_text *s, const char *text)
{
    uint32_t len, hash;
    if (!s || s->offset <= 0)
        return 0;
    hash = dk_scroll_text_identity(text, &len);
    return s->has_text && s->text_len == len && s->text_hash == hash ? (uint32_t)s->offset : 0;
}

DK_SCROLL_TEXT_API void dk_scroll_text_draw_in(const dk_canvas *c, dk_font font, const char *text,
                                               const dk_scroll_text *s)
{
    char line[DK_CANVAS_TEXT_MAX + 1];
    uint32_t n, skip = dk_scroll_text_offset(s, text);
    if (!c || !c->text_in || !text)
        return;
    while (skip && *text) {
        text++;
        skip--;
    }
    n = dk_text_fit_append(line, 0, DK_CANVAS_TEXT_MAX, text, DK_CANVAS_TEXT_MAX);
    n = dk_text_fit_in(c, font, line, n, (int32_t)c->width);
    if (!s)
        dk_text_left_out(text, n);
    c->text_in(c, 0, 0, font, line);
}

DK_SCROLL_TEXT_API void dk_scroll_text_draw(const dk_canvas *c, const char *text,
                                            const dk_scroll_text *s)
{
    char line[DK_CANVAS_TEXT_MAX + 1];
    uint32_t n, skip = dk_scroll_text_offset(s, text);
    if (!c || !c->text || !text)
        return;
    while (skip && *text) {
        text++;
        skip--;
    }
    n = dk_text_fit_append(line, 0, DK_CANVAS_TEXT_MAX, text, DK_CANVAS_TEXT_MAX);
    n = dk_text_fit(c, line, n, (int32_t)c->width);
    if (!s)
        dk_text_left_out(text, n);
    c->text(c, 0, 0, line);
}
