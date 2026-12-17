/* <dk/ui/components/scroll_text.h>: a text wider than its box, shown by the rule read from the stock code for the selected row of its compact menus (finding 209; read from code, not yet seen on screen, so digikit's default): from a character offset that
   moves one character per step to the end, waits, moves back to the start, waits, and so on. The component has two parts. `dk_scroll_text` is the state of one scrolling text
   (the offset, the direction, the pause and the milliseconds not yet spent); its verbs are `dk_scroll_text_reset` and `dk_scroll_text_advance`, and the caller owns it, so a list
   keeps one for its selected row and resets it when the selection moves. `dk_scroll_text_draw` is the pure draw: the part of the text that starts at the offset and fits the box.
   Time comes in as an argument (milliseconds of emulated or frame time that passed since the last advance); nothing here reads a clock. A text that fits the box never moves.
   The box is the canvas the component is given, at the text's origin; the box's width is the room. Stateless apart from the value the caller holds: no allocation, no static
   state, no macro. */
#ifndef DK_UI_COMPONENTS_SCROLL_TEXT_H
#define DK_UI_COMPONENTS_SCROLL_TEXT_H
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
 * The state of one scrolling text. Treat the fields as private: change it with the verbs below.
 */
typedef struct dk_scroll_text {
    int32_t offset;  /**< characters cut off the start of the text */
    int32_t forward; /**< nonzero: moving towards the end of the text */
    int32_t
        pause; /**< 0 while moving, else the steps spent at the end it stands at (1 on arrival) */
    int32_t
        carry_ms; /**< milliseconds given to `dk_scroll_text_advance` and not yet spent on a step */
} dk_scroll_text;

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
 * Puts the text back at its start with the pause not begun: the stock code does this whenever the cursor moves (every selection change). Safe to repeat.
 * @param s the state; NULL does nothing
 */
static inline void dk_scroll_text_reset(dk_scroll_text *s)
{
    if (s) {
        s->offset = 0;
        s->forward = 0;
        s->pause = 0;
        s->carry_ms = 0;
    }
}

/**
 * The number of characters of `text` that fit in `room` pixels, counted from its first character (read from the stock code: counted the same way for every offset).
 * @param c the canvas that measures; NULL or a canvas that cannot measure fits all of the text (up to the 32 characters a call takes)
 * @param font the font the text is drawn in
 * @param text the text; NULL fits none
 * @param room the room in pixels
 * @return the characters that fit
 */
static inline uint32_t dk_scroll_text_fit_in(const dk_canvas *c, dk_font font, const char *text,
                                             int32_t room)
{
    char line[33];
    uint32_t n = dk_text_append(line, 0, 32, text, 32);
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
 * @param len the characters of the text a call draws (at most 32, the rule of every canvas)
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
 * Spends `elapsed_ms` on steps: one step each `style->step_ms`, the rest kept for the next call. Safe to call with 0.
 * @param c the box the text is drawn in; its width is the room
 * @param font the font the text is drawn in
 * @param text the text; NULL is an empty one
 * @param s the state; NULL does nothing
 * @param elapsed_ms the milliseconds since the last call (never negative)
 * @param style the timing; NULL for the default timing
 */
static inline void dk_scroll_text_advance_in(const dk_canvas *c, dk_font font, const char *text,
                                             dk_scroll_text *s, int32_t elapsed_ms,
                                             const dk_scroll_text_style *style)
{
    dk_scroll_text_style fallback;
    int32_t len, fit;
    if (!c || !s)
        return;
    if (!style) {
        fallback = dk_scroll_text_style_default();
        style = &fallback;
    }
    if (style->step_ms < 1)
        return;
    len = 0;
    while (text && text[len] && len < DK_SUB_TEXT_MAX)
        len++;
    fit = (int32_t)dk_scroll_text_fit_in(c, font, text, (int32_t)c->width);
    s->carry_ms += elapsed_ms < 0 ? 0 : elapsed_ms;
    while (s->carry_ms >= style->step_ms) {
        s->carry_ms -= style->step_ms;
        dk_scroll_text_step(s, len, fit, style->pause_steps);
    }
}

/**
 * The same in the small font.
 * @param c the box the text is drawn in; its width is the room
 * @param text the text; NULL is an empty one
 * @param s the state; NULL does nothing
 * @param elapsed_ms the milliseconds since the last call (never negative)
 * @param style the timing; NULL for the default timing
 */
static inline void dk_scroll_text_advance(const dk_canvas *c, const char *text, dk_scroll_text *s,
                                          int32_t elapsed_ms, const dk_scroll_text_style *style)
{
    dk_scroll_text_advance_in(c, DK_FONT_SMALL, text, s, elapsed_ms, style);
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
    char line[33];
    uint32_t n, skip = s && s->offset > 0 ? (uint32_t)s->offset : 0;
    if (!c || !c->text_in || !text)
        return;
    while (skip && *text) {
        text++;
        skip--;
    }
    n = dk_text_append(line, 0, 32, text, 32);
    dk_text_fit_in(c, font, line, n, (int32_t)c->width);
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
    char line[33];
    uint32_t n, skip = s && s->offset > 0 ? (uint32_t)s->offset : 0;
    if (!c || !c->text || !text)
        return;
    while (skip && *text) {
        text++;
        skip--;
    }
    n = dk_text_append(line, 0, 32, text, 32);
    dk_text_fit(c, line, n, (int32_t)c->width);
    c->text(c, 0, 0, line);
}
#endif
