/**
 * @file dk/ui/components/scroll_text.h
 * A scrolling text is a text that is wider than its box and moves so that the user can read all of it.
 *
 * Use it for the name in the selected row of a list. Keep one `dk_scroll_text` state, call `dk_scroll_text_advance` and then `dk_scroll_text_draw` on each draw. The text moves one character at a time to its end, waits, moves back and waits again.
 *
 * Limits: the box shows at most 32 characters at one time. The full text can be longer.
 */
#ifndef DK_UI_COMPONENTS_SCROLL_TEXT_H
#define DK_UI_COMPONENTS_SCROLL_TEXT_H
/* For maintainers: the rule is read from the stock code of the compact menus (finding 209) and not yet seen on screen, so it is the default of digikit. The component has no allocation
   and no static state. */
#include <dk/core/time.h>
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/scroll_text.h>

/** The timing of a scrolling text. */
typedef struct dk_scroll_text_style {
    int32_t
        step_ms; /**< the milliseconds from one step to the next: one character, or one step of a wait */
    int32_t pause_steps; /**< the steps that the text waits at each end */
} dk_scroll_text_style;

/**
 * The state of one scrolling text. Make it with `dk_scroll_text_make` (all zero) and change it only with the functions of this file.
 * The state knows its text and starts again when the text changes.
 */
typedef struct dk_scroll_text {
    int32_t offset;     /**< the number of characters cut from the start of the text */
    int32_t forward;    /**< not 0: the text moves to its end */
    int32_t pause;      /**< 0 while the text moves; else the steps of the wait */
    int32_t carry;      /**< the time of the block clock that is not yet used */
    uint32_t clock;     /**< the block clock at the last advance */
    uint32_t started;   /**< not 0 when `clock` has a value */
    uint32_t has_text;  /**< not 0 when the state knows its text */
    uint32_t text_len;  /**< the length of the text */
    uint32_t text_hash; /**< a hash of the text */
} dk_scroll_text;

/**
 * Returns a new state, with all members zero.
 * @return the state
 */
static inline dk_scroll_text dk_scroll_text_make(void)
{
    dk_scroll_text s = {0};
    return s;
}

/**
 * Returns the default timing: 100 ms for each step and a wait of 8 steps at each end.
 * @return the timing
 */
static inline dk_scroll_text_style dk_scroll_text_style_default(void)
{
    dk_scroll_text_style s = {DK_SCROLL_TEXT_STEP_MS, DK_SCROLL_TEXT_PAUSE_STEPS};
    return s;
}

/**
 * Puts the text back at its start. The state does this itself when its text changes. You can call it more than once.
 * @param s the state; NULL does nothing
 */
static inline void dk_scroll_text_reset(dk_scroll_text *s)
{
    if (s) {
        s->offset = 0;
        s->forward = 0;
        s->pause = 0;
        s->carry = 0;
        s->started = 0;
    }
}

/**
 * Returns a hash of a text, and its length.
 * @param text the text; NULL is an empty text
 * @param len receives the number of characters
 * @return the hash
 */
static inline uint32_t dk_scroll_text_identity(const char *text, uint32_t *len)
{
    uint32_t h = 2166136261u, n = 0;
    while (text && text[n]) {
        h = (h ^ (uint8_t)text[n]) * 16777619u;
        n++;
    }
    *len = n;
    return h;
}

/**
 * Sets the text of the state. A new text starts again from its start.
 * @param s the state; not NULL
 * @param text the text; NULL is an empty text
 * @return the number of characters
 */
static inline uint32_t dk_scroll_text_follow(dk_scroll_text *s, const char *text)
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

/**
 * Adds `ms` milliseconds to the next advance, for a story or a test that shows a text at a given time. A module does not need it.
 * @param s the state; NULL does nothing
 * @param ms the milliseconds; 0 or less does nothing
 */
static inline void dk_scroll_text_wind(dk_scroll_text *s, int32_t ms)
{
    if (s && ms > 0)
        s->carry += (int32_t)((uint32_t)ms * DK_BLOCKS_PER_SECOND / 1000u);
}

/**
 * Returns the number of characters of `text` that fit in `room` pixels, from the first character, at most 32.
 * @param c the canvas that measures; NULL, or a canvas that cannot measure, fits all
 * @param font the font of the text
 * @param text the text; NULL fits none
 * @param room the width in pixels
 * @return the number of characters
 */
static inline uint32_t dk_scroll_text_fit_in(const dk_canvas *c, dk_font font, const char *text,
                                             int32_t room)
{
    char line[DK_CANVAS_TEXT_MAX + 1];
    uint32_t n = dk_text_fit_append(line, 0, DK_CANVAS_TEXT_MAX, text, DK_CANVAS_TEXT_MAX);
    return c ? dk_text_fit_in(c, font, line, n, room) : n;
}

/**
 * Does the same as `dk_scroll_text_fit_in`, in the small font.
 * @param c the canvas that measures; NULL fits all
 * @param text the text; NULL fits none
 * @param room the width in pixels
 * @return the number of characters
 */
static inline uint32_t dk_scroll_text_fit(const dk_canvas *c, const char *text, int32_t room)
{
    return dk_scroll_text_fit_in(c, DK_FONT_SMALL, text, room);
}

/**
 * Moves the state by one step. A text that fits stays at offset 0.
 * @param s the state; NULL does nothing
 * @param len the number of characters of the text
 * @param fit the number of characters that fit the box (`dk_scroll_text_fit`)
 * @param pause_steps the steps of the wait at each end
 */
static inline void dk_scroll_text_step(dk_scroll_text *s, int32_t len, int32_t fit,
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

/**
 * Moves the text for the time since the last call. The first call only starts the clock. You can call it at any rate.
 * @param c the box of the text; NULL does nothing
 * @param font the font of the text
 * @param text the text; NULL is an empty text
 * @param s the state; NULL does nothing
 * @param style the timing; NULL for the default timing. A `step_ms` below 1 does nothing
 */
static inline void dk_scroll_text_advance_in(const dk_canvas *c, dk_font font, const char *text,
                                             dk_scroll_text *s, const dk_scroll_text_style *style)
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

/**
 * Does the same as `dk_scroll_text_advance_in`, in the small font.
 * @param c the box of the text; NULL does nothing
 * @param text the text; NULL is an empty text
 * @param s the state; NULL does nothing
 * @param style the timing; NULL for the default timing
 */
static inline void dk_scroll_text_advance(const dk_canvas *c, const char *text, dk_scroll_text *s,
                                          const dk_scroll_text_style *style)
{
    dk_scroll_text_advance_in(c, DK_FONT_SMALL, text, s, style);
}

/**
 * Returns the number of characters that the state cut from the start of `text`. It returns 0 when the state does not scroll this text.
 * @param s the state; NULL gives 0
 * @param text the text; NULL is an empty text
 * @return the number of characters
 */
static inline uint32_t dk_scroll_text_offset(const dk_scroll_text *s, const char *text)
{
    uint32_t len, hash;
    if (!s || s->offset <= 0)
        return 0;
    hash = dk_scroll_text_identity(text, &len);
    return s->has_text && s->text_len == len && s->text_hash == hash ? (uint32_t)s->offset : 0;
}

/**
 * Draws the text in the box `c`, from the offset of the state: as many characters as fit the width. It does not clear the box.
 * @param c the box; NULL or a canvas without a `text_in` call draws nothing
 * @param font the font of the text
 * @param text the text; NULL draws nothing
 * @param s the state; NULL draws from the start
 */
static inline void dk_scroll_text_draw_in(const dk_canvas *c, dk_font font, const char *text,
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

/**
 * Does the same as `dk_scroll_text_draw_in`, in the small font, with the `text` call of the canvas.
 * @param c the box; NULL or a canvas without a `text` call draws nothing
 * @param text the text; NULL draws nothing
 * @param s the state; NULL draws from the start
 */
static inline void dk_scroll_text_draw(const dk_canvas *c, const char *text,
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
#endif
