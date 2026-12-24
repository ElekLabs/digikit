/* <dk/ui/components/scroll_text.h>: a text wider than its box, shown by the rule read from the stock code for the selected row of its compact menus (finding 209; read from code, not yet seen on screen, so digikit's default): from a character offset that
   moves one character per step to the end, waits, moves back to the start, waits, and so on. The component has two parts. `dk_scroll_text` is the state of one scrolling text
   (the offset, the direction, the pause, the time not yet spent, and which text it scrolls); its verb is `dk_scroll_text_advance`, and the caller owns it, so a list keeps one for its
   selected row. The state remembers its text (its length and a hash of all of it) and starts again from the start by itself when the text it is given is another: a cursor move needs
   no reset call. It reads the block clock (`dk_time_blocks`, <dk/core/time.h>) itself and keeps the last reading, so a module passes and sees no time; the first advance only starts
   the clock. `dk_scroll_text_draw` is the pure draw: the part of the text that starts at the offset and fits the box (from the start for a text the state was not advanced on). A text that
   fits the box never moves, and a text of any length reaches its end. The cap of `DK_CANVAS_TEXT_MAX` (32) characters is on the visible window (what `dk_scroll_text_draw` and `dk_scroll_text_fit` copy and measure), not on the text.
   The box is the canvas the component is given, at the text's origin; the box's width is the room. Stateless apart from the value the caller holds: no allocation, no static
   state, no macro. A host test or a story shows a text at a chosen moment with `dk_scroll_text_wind`, which gives the next advance time that did not pass. */
#ifndef DK_UI_COMPONENTS_SCROLL_TEXT_H
#define DK_UI_COMPONENTS_SCROLL_TEXT_H
#include <dk/core/time.h>
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/scroll_text.h>

/** The timing of a scrolling text. Plain data: copy a style, change a field, pass it. */
typedef struct dk_scroll_text_style {
    int32_t step_ms; /**< milliseconds between two steps (one character, or one tick of a pause) */
    int32_t pause_steps; /**< steps the text waits at each end before it turns */
} dk_scroll_text_style;

/**
 * The state of one scrolling text. Treat the fields as private: change it with the verbs below. A zeroed state is a state at rest (`dk_scroll_text_make` returns one); a state filled
 * field by field is not.
 */
typedef struct dk_scroll_text {
    int32_t offset;  /**< characters cut off the start of the text */
    int32_t forward; /**< nonzero: moving towards the end of the text */
    int32_t
        pause; /**< 0 while moving, else the steps spent at the end it stands at (1 on arrival) */
    int32_t carry;      /**< blocks of the block clock not yet spent on a step */
    uint32_t clock;     /**< the block clock reading of the last advance */
    uint32_t started;   /**< nonzero once `clock` holds a reading */
    uint32_t has_text;  /**< nonzero once the state knows its text */
    uint32_t text_len;  /**< the characters of the text it scrolls */
    uint32_t text_hash; /**< a hash of all of them */
} dk_scroll_text;

/**
 * A state at rest, scrolling no text yet: all zero.
 * @return the state
 */
static inline dk_scroll_text dk_scroll_text_make(void)
{
    dk_scroll_text s = {0};
    return s;
}

/**
 * The default timing, the one read from the stock code: one step per `DK_SCROLL_TEXT_STEP_MS` and 8 steps of pause at each end (finding 209, <dk/ui/metrics/scroll_text.h>).
 * @return the timing
 */
static inline dk_scroll_text_style dk_scroll_text_style_default(void)
{
    dk_scroll_text_style s = {DK_SCROLL_TEXT_STEP_MS, DK_SCROLL_TEXT_PAUSE_STEPS};
    return s;
}

/**
 * Puts the text back at its start with the pause not begun and the clock stopped (the stock code does this whenever the cursor moves; the state does it by itself when its text
 * changes, so a module rarely calls this). Safe to repeat.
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
 * The identity of a text: its length and a hash of all of it (FNV-1a), so two names of one length differ and a changed text is found whatever buffer holds it.
 * @param text the text; NULL is an empty one
 * @param len receives the characters of the text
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
 * Makes `text` the text the state scrolls: another text than the one it knew starts again from its start.
 * @param s the state
 * @param text the text; NULL is an empty one
 * @return the characters of the text
 */
static inline uint32_t dk_scroll_text_follow(dk_scroll_text *s, const char *text)
{
    uint32_t len, hash = dk_scroll_text_identity(text, &len);
    if (!s->has_text || s->text_len != len || s->text_hash != hash) {
        if (s->has_text)
            dk_scroll_text_reset(
                s); /* another text; a state that knew none is at rest, and keeps the time it was wound */
        s->has_text = 1;
        s->text_len = len;
        s->text_hash = hash;
    }
    return len;
}

/**
 * Gives the next advance `ms` milliseconds that did not pass, to show a text at a chosen moment (a story, a host test). A module has no use for it.
 * @param s the state; NULL does nothing
 * @param ms the milliseconds; zero or less does nothing
 */
static inline void dk_scroll_text_wind(dk_scroll_text *s, int32_t ms)
{
    if (s && ms > 0)
        s->carry += (int32_t)((uint32_t)ms * DK_BLOCKS_PER_SECOND / 1000u);
}

/**
 * The number of characters of `text` that fit in `room` pixels, counted from its first character (read from the stock code: counted the same way for every offset).
 * @param c the canvas that measures; NULL or a canvas that cannot measure fits all of the text (up to the 32 characters a canvas call takes)
 * @param font the font the text is drawn in
 * @param text the text; NULL fits none
 * @param room the room in pixels
 * @return the characters that fit
 */
static inline uint32_t dk_scroll_text_fit_in(const dk_canvas *c, dk_font font, const char *text,
                                             int32_t room)
{
    char line[DK_CANVAS_TEXT_MAX + 1];
    uint32_t n = dk_text_fit_append(line, 0, DK_CANVAS_TEXT_MAX, text, DK_CANVAS_TEXT_MAX);
    return c ? dk_text_fit_in(c, font, line, n, room) : n;
}

/**
 * The same in the small font.
 * @param c the canvas that measures; NULL fits all of the text (up to the 32 characters a call takes)
 * @param text the text; NULL fits none
 * @param room the room in pixels
 * @return the characters that fit
 */
static inline uint32_t dk_scroll_text_fit(const dk_canvas *c, const char *text, int32_t room)
{
    return dk_scroll_text_fit_in(c, DK_FONT_SMALL, text, room);
}

/**
 * One step of the rule. At the start the text waits, then moves one character a step to the end, waits, and moves back; the pause is `pause_steps` steps long after the
 * step of arrival. A text that fits (`len <= fit`) stays at offset 0 (the rest of the state is left as it is).
 * @param s the state; NULL does nothing
 * @param len the characters of the text (whatever its length)
 * @param fit the characters of the text that fit its box (`dk_scroll_text_fit`)
 * @param pause_steps the steps of pause at each end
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
 * Spends the block clock time since the last advance on steps: one step each `style->step_ms`, the rest kept for the next call. The state follows `text` (another text starts
 * again from its start); the first advance only starts the clock. Safe to call at any rate, also twice in a row.
 * @param c the box the text is drawn in; its width is the room
 * @param font the font the text is drawn in
 * @param text the text; NULL is an empty one
 * @param s the state; NULL does nothing
 * @param style the timing; NULL for the default timing
 */
static inline void dk_scroll_text_advance_in(const dk_canvas *c, dk_font font, const char *text,
                                             dk_scroll_text *s, const dk_scroll_text_style *style)
{
    enum {
        MAX_ELAPSED = 1 << 16
    }; /* blocks: a longer pause (or a wrapped clock) is one long pause */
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
 * The same in the small font.
 * @param c the box the text is drawn in; its width is the room
 * @param text the text; NULL is an empty one
 * @param s the state; NULL does nothing
 * @param style the timing; NULL for the default timing
 */
static inline void dk_scroll_text_advance(const dk_canvas *c, const char *text, dk_scroll_text *s,
                                          const dk_scroll_text_style *style)
{
    dk_scroll_text_advance_in(c, DK_FONT_SMALL, text, s, style);
}

/**
 * The characters of `text` the state has cut off its start: its offset, or 0 for a text the state is not scrolling (it was not advanced on this one yet).
 * @param s the state; NULL is 0
 * @param text the text; NULL is an empty one
 * @return the offset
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
 * Draws the text from the state's offset at the top-left of `c`, which is its box: the characters that fit its width in `font`, cut by whole characters. Does not clear the box.
 * @param c the box; NULL or a canvas without `text_in` draws nothing
 * @param font the font to draw in
 * @param text the text; NULL or an empty one draws nothing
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
 * The same in the small font, through the canvas's `text`.
 * @param c the box; NULL or a canvas without `text` draws nothing
 * @param text the text; NULL or an empty one draws nothing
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
