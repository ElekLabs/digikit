/**
 * @file dk/ui/components/search_bar.h
 * A search bar is the bar at the bottom of a list that shows the search text or the filter value.
 *
 * Use it while your list shows only the items that match. Give `dk_search_bar_draw` the bottom 9 rows of the list box and the text. The bar covers the last row of the list. There are two styles: search (the default) and filter.
 *
 * Limits: the bar cuts a search text at 12 characters and a filter value at 16. A filter value can scroll in place of that.
 */
#ifndef DK_UI_COMPONENTS_SEARCH_BAR_H
#define DK_UI_COMPONENTS_SEARCH_BAR_H
/* For maintainers: the stock search bar is finding 207 section 3; it uses the header font, which the canvas does not have. The stock has no filter bar. The drawing is in
   runtime/apps/ui-components/src/search_bar.c, in the system package. */
#include <stddef.h>
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/search_bar.h>

/** The measurements and texts of a search bar. Get them with `dk_search_bar_style_stock` or `dk_search_bar_style_filter`, and change the fields that you need. */
typedef struct dk_search_bar_style {
    uint32_t
        size; /**< the size of this struct in bytes; the two style functions set it; do not change it */
    int32_t height; /**< the rows of the bar; the call clears them */
    int32_t rule_y; /**< the row of the line at the top of the bar */
    int32_t text_x; /**< the left column of the text */
    int32_t text_y; /**< the top row of the text */
    int32_t
        max_chars; /**< the most characters of the value that the bar shows; the label and value have 32 characters in all */
    int32_t quoted;    /**< not 0: the value stands in double quotes, and it does not scroll */
    const char *label; /**< the text before the value, for example "SEARCH: "; not NULL */
    const char *hint;  /**< the text at the right edge; NULL for none */
} dk_search_bar_style;

/** The smallest `size` that a `dk_search_bar_style` can have. It never changes. */
enum {
    DK_SEARCH_BAR_STYLE_SIZE_V1 = offsetof(struct dk_search_bar_style, hint) + sizeof(const char *)
};

/**
 * Returns the style of the stock search bar: `SEARCH: "text"` at the left and `FN+NO: CLEAR` at the right.
 * @return the style
 */
static inline dk_search_bar_style dk_search_bar_style_stock(void)
{
    dk_search_bar_style s = {(uint32_t)sizeof(dk_search_bar_style),
                             DK_SEARCH_BAR_H,
                             DK_SEARCH_BAR_RULE_Y,
                             DK_SEARCH_BAR_TEXT_X,
                             DK_SEARCH_BAR_TEXT_Y,
                             DK_SEARCH_BAR_MAX_CHARS,
                             1,
                             "SEARCH: ",
                             "FN+NO: CLEAR"};
    return s;
}

/**
 * Returns the filter style: `FILTER: value`, with no quotes and no text at the right.
 * @return the style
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
 * Clears the bar and draws its line. The draw calls of the search bar use this.
 * @param c the box of the bar; it needs a `fill_rect` call
 * @param style the measurements; not NULL
 */
static inline void dk_search_bar_chrome(const dk_canvas *c, const dk_search_bar_style *style)
{
    int32_t right = (int32_t)c->width - 1;
    c->fill_rect(c, 0, 0, right, style->height - 1, 0);
    c->fill_rect(c, 0, style->rule_y, right, style->rule_y, 1);
}

/**
 * Draws the text at the right edge, when the style has one.
 * @param c the box of the bar; it needs `text` and `text_width` calls
 * @param style the measurements; not NULL
 */
static inline void dk_search_bar_hint(const dk_canvas *c, const dk_search_bar_style *style)
{
    if (style->hint) {
        int32_t x = (int32_t)c->width - c->text_width(c, style->hint);
        c->text(c, x < 0 ? 0 : x, style->text_y, style->hint);
    }
}

/**
 * Draws the search bar in the box `c`.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect`, `text` or `text_width` call
 * @param value the search text or filter value; NULL for an empty one
 * @param style the measurements; NULL for the search style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.4
 */
void dk_search_bar_draw(const dk_canvas *c, const char *value, const dk_search_bar_style *style);

/**
 * Returns the column where the value starts: after the label.
 * @param c the box of the bar; it needs a `text_width` call
 * @param style the measurements; not NULL
 * @return the column
 */
static inline int32_t dk_search_bar_value_x(const dk_canvas *c, const dk_search_bar_style *style)
{
    char probe[34];
    uint32_t n = dk_text_fit_append(probe, 0, DK_CANVAS_TEXT_MAX, style->label, DK_CANVAS_TEXT_MAX);
    dk_text_fit_append(probe, n, DK_CANVAS_TEXT_MAX + 1, "I", 1);
    return style->text_x + c->text_width(c, probe) - c->text_width(c, "I");
}

/**
 * Returns the box of the value: from the end of the label to the text at the right.
 * @param c the box of the bar; NULL or a box without a `text_width` call gives an empty box, and you must not draw on it
 * @param style the measurements; NULL for the search style
 * @return the box; it is valid only while `c` is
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
 * Draws the bar with a value that can scroll. A style with quotes, or a NULL `scroll`, draws the same as `dk_search_bar_draw`.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect`, `text` or `text_width` call
 * @param value the filter value; NULL for an empty one
 * @param scroll the scroll state that you keep; move it with `dk_search_bar_advance`
 * @param style the measurements; NULL for the search style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.4
 */
void dk_search_bar_draw_scrolling(const dk_canvas *c, const char *value,
                                  const dk_scroll_text *scroll, const dk_search_bar_style *style);

/**
 * Moves a long value for the time since the last call. A style with quotes does not scroll.
 * @param c the box of the bar; NULL does nothing
 * @param value the filter value
 * @param scroll the scroll state; NULL does nothing
 * @param style the measurements; NULL for the search style. When `style->size` is too small, the call logs a warning and does nothing
 * @since runtime 0.20.4
 */
void dk_search_bar_advance(const dk_canvas *c, const char *value, dk_scroll_text *scroll,
                           const dk_search_bar_style *style);
#endif
