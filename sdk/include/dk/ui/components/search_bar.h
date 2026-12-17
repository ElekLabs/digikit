/* <dk/ui/components/search_bar.h>: the bar at the bottom of a list that shows what the list is narrowed by. It fills the box it is given (the bottom 9 rows of the list box; stock: rows 55..63, finding 207 section 3
   [V]) and covers the last list row: the box is cleared, a 1 pixel rule is drawn on its second row, `SEARCH: "<text>"` at the left (the text cut at 12 characters) and `FN+NO: CLEAR` ending at the right edge,
   in the small font (the stock draws them in the header font, whose box is the UI font's and which differs only in a 1 pixel space; the canvas has no header font), not inverted.
   The stock has no filter indicator (finding 207 section 3): `dk_search_bar_style_filter` is digikit's own style of the same bar, `FILTER: <value>`, the value cut at 16 characters and no right hint (the key to clear a
   filter is not decided). The box is the bottom of the list box, placed with `dk_layout_place` (<dk/ui/layout/align.h>).
   A filter longer than the room scrolls instead of being cut: `dk_search_bar_draw_scrolling` draws the value as a scrolling text (<dk/ui/components/scroll_text.h>) in the room between the label
   and the hint, and `dk_search_bar_advance` spends time on it. Only an unquoted style scrolls; digikit's own behaviour, the stock search text is cut. */
#ifndef DK_UI_COMPONENTS_SEARCH_BAR_H
#define DK_UI_COMPONENTS_SEARCH_BAR_H
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/search_bar.h>

/** The measurements and wording of a search bar. Plain data: copy a style, change a field, pass it. */
typedef struct dk_search_bar_style {
    int32_t height; /**< rows of the bar, cleared before drawing */
    int32_t rule_y; /**< the rule's row */
    int32_t text_x; /**< the text's left column */
    int32_t text_y; /**< the text box's top row */
    int32_t
        max_chars; /**< characters of the value shown; the rest is cut (the text call takes 32 characters in all) */
    int32_t quoted;    /**< nonzero: the value is in double quotes */
    const char *label; /**< the text before the value, with its colon and space */
    const char *hint;  /**< the text ending at the right edge; NULL for none */
} dk_search_bar_style;

/**
 * The stock style: `SEARCH: "` the value cut at 12 characters `"` and `FN+NO: CLEAR` (finding 207 section 3 [V], <dk/ui/metrics/search_bar.h>).
 * @return the measurements
 */
static inline dk_search_bar_style dk_search_bar_style_stock(void)
{
    dk_search_bar_style s = {DK_SEARCH_BAR_H,      DK_SEARCH_BAR_RULE_Y,    DK_SEARCH_BAR_TEXT_X,
                             DK_SEARCH_BAR_TEXT_Y, DK_SEARCH_BAR_MAX_CHARS, 1,
                             "SEARCH: ",           "FN+NO: CLEAR"};
    return s;
}

/**
 * Digikit's own filter style (the stock has none): the same bar with `FILTER: ` and the value unquoted, cut at 16 characters, with no hint on the right.
 * @return the measurements
 */
static inline dk_search_bar_style dk_search_bar_style_filter(void)
{
    dk_search_bar_style s = dk_search_bar_style_stock();
    s.max_chars = DK_FILTER_BAR_MAX_CHARS;
    s.quoted = 0;
    s.label = "FILTER: ";
    s.hint = 0;
    return s;
}

/**
 * Clears the bar and draws its rule: the chrome every draw of the bar starts with.
 * @param c the bar's box; needs `fill_rect`
 * @param style the measurements
 */
static inline void dk_search_bar_chrome(const dk_canvas *c, const dk_search_bar_style *style)
{
    int32_t right = (int32_t)c->width - 1;
    c->fill_rect(c, 0, 0, right, style->height - 1, 0);
    c->fill_rect(c, 0, style->rule_y, right, style->rule_y, 1);
}

/**
 * Draws the hint at the right edge, if the style has one.
 * @param c the bar's box; needs `text` and `text_width`
 * @param style the measurements
 */
static inline void dk_search_bar_hint(const dk_canvas *c, const dk_search_bar_style *style)
{
    if (style->hint) {
        int32_t x = (int32_t)c->width - c->text_width(c, style->hint);
        c->text(c, x < 0 ? 0 : x, style->text_y, style->hint);
    }
}

/**
 * Draws the bar in `c`, which is its box. The value is cut at the style's `max_chars`.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param value the search text or the filter value; NULL for an empty one
 * @param style the measurements; NULL for the stock search style
 */
static inline void dk_search_bar_draw(const dk_canvas *c, const char *value,
                                      const dk_search_bar_style *style)
{
    dk_search_bar_style stock;
    char line[33];
    uint32_t n = 0, room;
    if (!c || !c->fill_rect || !c->text || !c->text_width)
        return;
    if (!style) {
        stock = dk_search_bar_style_stock();
        style = &stock;
    }
    dk_search_bar_chrome(c, style);
    n = dk_text_append(line, 0, 32, style->label, 32);
    if (style->quoted)
        n = dk_text_append(line, n, 32, "\"", 1);
    room = style->max_chars < 0 ? 0 : (uint32_t)style->max_chars;
    n = dk_text_append(line, n, style->quoted ? 31 : 32, value, room);
    if (style->quoted)
        n = dk_text_append(line, n, 32, "\"", 1);
    c->text(c, style->text_x, style->text_y, line);
    dk_search_bar_hint(c, style);
}

/**
 * The column where the value starts: the place the plain draw puts it, in one text call with the label. That is the label's width plus the font's spacing after its last character (a
 * text's width has no spacing after its last character), found by measuring the label with a character after it. The one rule for both draws.
 * @param c the bar's box; needs `text_width`
 * @param style the measurements
 * @return the value's left column
 */
static inline int32_t dk_search_bar_value_x(const dk_canvas *c, const dk_search_bar_style *style)
{
    char probe[34];
    uint32_t n = dk_text_append(probe, 0, 32, style->label, 32);
    dk_text_append(probe, n, 33, "I", 1);
    return style->text_x + c->text_width(c, probe) - c->text_width(c, "I");
}

/**
 * The box of the value of an unquoted bar: from the end of the label to the start of the hint (or the right edge), the rows of the text. The value of a bar that scrolls is drawn and
 * advanced in this box.
 * @param c the bar's box; NULL or a canvas without `text_width` gives an empty box and must not be drawn on
 * @param style the measurements; NULL for the stock search style
 * @return the value's box, borrowing `c`
 */
static inline dk_sub_canvas dk_search_bar_value_box(const dk_canvas *c,
                                                    const dk_search_bar_style *style)
{
    dk_search_bar_style stock;
    int32_t x, right;
    if (!c || !c->text_width)
        return dk_canvas_sub(0, 0, 0, 0, 0);
    if (!style) {
        stock = dk_search_bar_style_stock();
        style = &stock;
    }
    x = dk_search_bar_value_x(c, style);
    right = (int32_t)c->width;
    if (style->hint)
        right -= c->text_width(c, style->hint) + 1;
    return dk_canvas_sub(c, x, style->text_y, right > x ? right - x : 0,
                         c->height > (uint32_t)style->text_y ? (int32_t)c->height - style->text_y
                                                             : 0);
}

/**
 * Draws the bar with the value as a scrolling text: the label, then the part of the value that starts at the scroll's offset and fits the room, then the hint. A quoted style, or a
 * NULL `scroll`, draws as `dk_search_bar_draw` (the value cut at `max_chars`).
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param value the filter value; NULL for an empty one
 * @param scroll the state of the value's scroll, advanced with `dk_search_bar_advance`
 * @param style the measurements; NULL for the stock search style
 */
static inline void dk_search_bar_draw_scrolling(const dk_canvas *c, const char *value,
                                                const dk_scroll_text *scroll,
                                                const dk_search_bar_style *style)
{
    dk_search_bar_style stock;
    dk_sub_canvas box;
    if (!c || !c->fill_rect || !c->text || !c->text_width)
        return;
    if (!style) {
        stock = dk_search_bar_style_stock();
        style = &stock;
    }
    if (!scroll || style->quoted) {
        dk_search_bar_draw(c, value, style);
        return;
    }
    dk_search_bar_chrome(c, style);
    c->text(c, style->text_x, style->text_y, style->label);
    box = dk_search_bar_value_box(c, style);
    dk_scroll_text_draw(&box.canvas, value, scroll);
    dk_search_bar_hint(c, style);
}

/**
 * Spends `elapsed_ms` on the scroll of the value, in the value's room. A quoted style does not scroll, so nothing changes.
 * @param c the bar's box
 * @param value the filter value
 * @param scroll the state; NULL does nothing
 * @param style the measurements; NULL for the stock search style
 * @param elapsed_ms the milliseconds since the last call
 */
static inline void dk_search_bar_advance(const dk_canvas *c, const char *value,
                                         dk_scroll_text *scroll, const dk_search_bar_style *style,
                                         int32_t elapsed_ms)
{
    dk_search_bar_style stock;
    dk_sub_canvas box;
    if (!c || !c->text_width)
        return;
    if (!style) {
        stock = dk_search_bar_style_stock();
        style = &stock;
    }
    if (style->quoted)
        return;
    box = dk_search_bar_value_box(c, style);
    dk_scroll_text_advance(&box.canvas, value, scroll, elapsed_ms, 0);
}
#endif
