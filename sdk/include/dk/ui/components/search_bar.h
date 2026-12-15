/* <dk/ui/components/search_bar.h>: the bar at the bottom of a list that shows what the list is narrowed by. It fills the box it is given (the bottom 9 rows of the list box; stock: rows 55..63, finding 207 section 3
   [V]) and covers the last list row: the box is cleared, a 1 pixel rule is drawn on its second row, `SEARCH: "<text>"` at the left (the text cut at 12 characters) and `FN+NO: CLEAR` ending at the right edge,
   in the small font (the stock draws them in the header font, whose box is the UI font's and which differs only in a 1 pixel space; the canvas has no header font), not inverted.
   The stock has no filter indicator (finding 207 section 3): `dk_search_bar_style_filter` is digikit's own style of the same bar, `FILTER: <value>`, the value cut at 16 characters and no right hint (the key to clear a
   filter is not decided). The box is the bottom of the list box, placed with `dk_layout_place` (<dk/ui/layout/align.h>). */
#ifndef DK_UI_COMPONENTS_SEARCH_BAR_H
#define DK_UI_COMPONENTS_SEARCH_BAR_H
#include <dk/platform/canvas.h>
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
 * Draws the bar in `c`, which is its box.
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
    int32_t right;
    if (!c || !c->fill_rect || !c->text || !c->text_width)
        return;
    if (!style) {
        stock = dk_search_bar_style_stock();
        style = &stock;
    }
    right = (int32_t)c->width - 1;
    c->fill_rect(c, 0, 0, right, style->height - 1, 0);
    c->fill_rect(c, 0, style->rule_y, right, style->rule_y, 1);
    for (const char *p = style->label; p && *p && n < 32; p++)
        line[n++] = *p;
    if (style->quoted && n < 32)
        line[n++] = '"';
    room = style->max_chars < 0 ? 0 : (uint32_t)style->max_chars;
    for (const char *p = value; p && *p && room && n < 32 - (style->quoted ? 1u : 0u); p++, room--)
        line[n++] = *p;
    if (style->quoted && n < 32)
        line[n++] = '"';
    line[n] = 0;
    c->text(c, style->text_x, style->text_y, line);
    if (style->hint) {
        int32_t x = right + 1 - c->text_width(c, style->hint);
        c->text(c, x < 0 ? 0 : x, style->text_y, style->hint);
    }
}
#endif
