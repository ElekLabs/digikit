/* <dk/ui/components/settings_pane.h>: the left pane of a settings list, the title of the menu over a rule (the stock VerticalMenuView and VerticalSettingsMenuView, finding 203
   section 4). It fills the box it is given, the columns before the list's rows (`DK_SETTINGS_PANE_W` of them in the stock): the title in the small font from the text origin, clear
   rows around it, and a rule under it. The stock blits the menu's icon at the bottom left (finding 203 section 4: at 1, 1 counted up from the bottom); a style with an `icon` draws it
   there, before the title. Long text runs to the box's edge and is cut there. Like the stock, an empty title (NULL or "") draws nothing, not even the rule. The list
   itself is `dk_selection_row_draw` in the stock settings style, in the box beside the pane. */
#ifndef DK_UI_COMPONENTS_SETTINGS_PANE_H
#define DK_UI_COMPONENTS_SETTINGS_PANE_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/settings_pane.h>

/** The measurements inside a settings pane. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_settings_pane_style {
    int32_t text_x;    /**< the title's left column */
    int32_t text_y;    /**< the title's top row */
    int32_t text_rows; /**< rows of the clear box the title is drawn in, from `text_y` */
    int32_t rule_y;    /**< the rule's row */
    int32_t rule_x;    /**< the rule's left column */
    int32_t rule_w;    /**< the rule's width */
    const dk_glyph *
        icon; /**< the menu's icon, or NULL for none (a stock menu blits its own, whose size varies) */
    int32_t icon_x;      /**< the icon's left column */
    int32_t icon_bottom; /**< empty rows under the icon, to the bottom of the box */
} dk_settings_pane_style;

/**
 * The stock style, from <dk/ui/metrics/settings_pane.h> (finding 203 section 4 [V]), with no icon.
 * @return the stock measurements
 */
static inline dk_settings_pane_style dk_settings_pane_style_stock(void)
{
    dk_settings_pane_style s = {DK_SETTINGS_PANE_TEXT_X,
                                DK_SETTINGS_PANE_TEXT_Y,
                                DK_SETTINGS_PANE_TEXT_ROWS,
                                DK_SETTINGS_PANE_RULE_Y,
                                DK_SETTINGS_PANE_RULE_X,
                                DK_SETTINGS_PANE_RULE_W,
                                0,
                                DK_SETTINGS_PANE_ICON_X,
                                DK_SETTINGS_PANE_ICON_BOTTOM};
    return s;
}

/**
 * Draws the pane in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param title the menu's title; NULL or "" draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_settings_pane_draw(const dk_canvas *c, const char *title,
                                         const dk_settings_pane_style *style)
{
    dk_settings_pane_style stock;
    int32_t right;
    if (!c || !c->fill_rect || !c->text || !title || !title[0])
        return;
    if (!style) {
        stock = dk_settings_pane_style_stock();
        style = &stock;
    }
    right = (int32_t)c->width - 1;
    if (style->icon && c->glyph)
        c->glyph(c, style->icon, 0, style->icon_x,
                 (int32_t)c->height - style->icon_bottom - style->icon->h);
    c->fill_rect(c, style->text_x, style->text_y, right, style->text_y + style->text_rows - 1, 0);
    c->text(c, style->text_x, style->text_y, title);
    c->fill_rect(c, style->rule_x, style->rule_y, style->rule_x + style->rule_w - 1, style->rule_y,
                 1);
}
#endif
