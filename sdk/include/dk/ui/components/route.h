/* <dk/ui/components/route.h>: the route of an effect, drawn as tags. The stock has the words only (SETTINGS > FX ROUTING says `MASTER` or `SEND`, finding 65); the tags are digikit's own,
   their style a digikit choice. It fills the box it is given: one tag for each route the effect allows, `MASTER` first, then `SEND`, centred across and down; the active route's tag is
   inverted (a lit bar), the other allowed route's is a one pixel outline, a route the effect does not allow has no tag. An effect that allows one route shows one tag (an insert that cannot
   move, a send only effect); one that allows both shows both. The route values are the SDK's own, `DK_ROUTE_MASTER` and `DK_ROUTE_SEND` (<dk/page/gen/page_consts.h>, declared in
   sdk/decl/page.toml), the ones `dk_fx_set_routes` takes. A tag wider than the box is cut at its edge. */
#ifndef DK_UI_COMPONENTS_ROUTE_H
#define DK_UI_COMPONENTS_ROUTE_H
#include <dk/page/gen/page_consts.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/route.h>

/** The measurements and the words of the route tags. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_route_style {
    int32_t height;     /**< rows of a tag */
    int32_t pad;        /**< columns between a tag's edge and its text */
    int32_t gap;        /**< columns between two tags */
    int32_t text_y;     /**< the text's top row in a tag */
    const char *master; /**< the text of the master (insert) tag */
    const char *send;   /**< the text of the send tag */
} dk_route_style;

/**
 * The stock style: the words of SETTINGS > FX ROUTING and the measurements of <dk/ui/metrics/route.h>.
 * @return the stock measurements
 */
static inline dk_route_style dk_route_style_stock(void)
{
    dk_route_style s = {DK_ROUTE_TAG_H,      DK_ROUTE_TAG_PAD, DK_ROUTE_TAG_GAP,
                        DK_ROUTE_TAG_TEXT_Y, "MASTER",         "SEND"};
    return s;
}

/**
 * Draws one tag at the left column `x` of the box's row `y`; returns the column after it.
 * Not part of the contract: the one drawing rule of the tags, the name is private to this header.
 */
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
 * Draws the route tags of an effect in `c`, which is their box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param allowed the routes the effect may run on: DK_ROUTE_MASTER, DK_ROUTE_SEND or both; 0 draws nothing
 * @param active the route in force: DK_ROUTE_MASTER or DK_ROUTE_SEND; another value inverts no tag
 * @param style the measurements and words; NULL for the stock style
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
