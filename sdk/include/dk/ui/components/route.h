/**
 * @file dk/ui/components/route.h
 * The route tags show the route of an effect: `MASTER`, `SEND` or both.
 *
 * Use them on the page of an effect that declares its routes (`routes` of its `dk_effect_def`). Give `dk_route_draw` the box, the routes that the effect allows and the route in use. It shows one tag for each allowed route. The tag of the route in use is inverted; the other has an outline.
 */
#ifndef DK_UI_COMPONENTS_ROUTE_H
#define DK_UI_COMPONENTS_ROUTE_H
/* For maintainers: the words are the stock ones of SETTINGS > FX ROUTING (finding 65); the tags are the choice of digikit. The route values are declared in sdk/decl/page.toml. */
#include <dk/page/gen/page_consts.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/route.h>

/** The measurements and texts of the route tags. Get them with `dk_route_style_stock`, change the fields that you need, and give the struct to `dk_route_draw`. */
typedef struct dk_route_style {
    int32_t height;     /**< the height of a tag */
    int32_t pad;        /**< the columns between the edge of a tag and its text */
    int32_t gap;        /**< the columns between two tags */
    int32_t text_y;     /**< the top row of the text in a tag */
    const char *master; /**< the text of the master (insert) tag */
    const char *send;   /**< the text of the send tag */
} dk_route_style;

/**
 * Returns the stock style, with the texts `MASTER` and `SEND`.
 * @return the style
 */
static inline dk_route_style dk_route_style_stock(void)
{
    dk_route_style s = {DK_ROUTE_TAG_H,      DK_ROUTE_TAG_PAD, DK_ROUTE_TAG_GAP,
                        DK_ROUTE_TAG_TEXT_Y, "MASTER",         "SEND"};
    return s;
}

/** Used by `dk_route_draw`. Draws one tag at column `x` and row `y`, and returns the column after it. */
static inline int32_t dk_route_tag_draw_(const dk_canvas *c, int32_t x, int32_t y, const char *text,
                                         int active, const dk_route_style *style)
{
    int32_t w = c->text_width(c, text) + 2 * style->pad;
    c->fill_rect(c, x, y, x + w - 1, y + style->height - 1, 0);
    c->text(c, x + style->pad, y + style->text_y, text);
    if (active)
        c->invert_rect(c, x, y, x + w - 1, y + style->height - 1);
    else
        c->frame_rect(c, x, y, x + w - 1, y + style->height - 1, 1);
    return x + w + style->gap;
}

/**
 * Draws the route tags in the box `c`, in its centre, `MASTER` first. The edge of the box cuts a tag that does not fit.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect`, `invert_rect`, `frame_rect`, `text` or `text_width` call
 * @param allowed the routes of the effect: `DK_ROUTE_MASTER`, `DK_ROUTE_SEND` or both; 0 draws nothing
 * @param active the route in use: `DK_ROUTE_MASTER` or `DK_ROUTE_SEND`; another value inverts no tag
 * @param style the measurements and texts; NULL for the stock style
 */
static inline void dk_route_draw(const dk_canvas *c, uint32_t allowed, uint32_t active,
                                 const dk_route_style *style)
{
    dk_route_style stock;
    int32_t width = 0, x, y;
    uint32_t shown = allowed & (DK_ROUTE_MASTER | DK_ROUTE_SEND);
    if (!c || !c->fill_rect || !c->invert_rect || !c->frame_rect || !c->text || !c->text_width)
        return;
    if (!style) {
        stock = dk_route_style_stock();
        style = &stock;
    }
    if (shown & DK_ROUTE_MASTER)
        width += c->text_width(c, style->master) + 2 * style->pad;
    if (shown & DK_ROUTE_SEND)
        width += c->text_width(c, style->send) + 2 * style->pad;
    if (shown == (DK_ROUTE_MASTER | DK_ROUTE_SEND))
        width += style->gap;
    x = ((int32_t)c->width - width) / 2;
    if (x < 0)
        x = 0;
    y = ((int32_t)c->height - style->height) / 2;
    if (y < 0)
        y = 0;
    if (shown & DK_ROUTE_MASTER)
        x = dk_route_tag_draw_(c, x, y, style->master, active == DK_ROUTE_MASTER, style);
    if (shown & DK_ROUTE_SEND)
        dk_route_tag_draw_(c, x, y, style->send, active == DK_ROUTE_SEND, style);
}
#endif
