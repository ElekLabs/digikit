/**
 * @file dk/ui/components/settings_pane.h
 * The settings pane is the left part of a settings screen: the title of the menu over a line.
 *
 * Use it next to a list of `dk_selection_row_draw` rows. Give `dk_settings_pane_draw` the box left of the rows (`DK_SETTINGS_PANE_W` columns) and the title.
 *
 * Limits: the edge of the box cuts a long title. The pane can show one icon, at the bottom left.
 */
#ifndef DK_UI_COMPONENTS_SETTINGS_PANE_H
#define DK_UI_COMPONENTS_SETTINGS_PANE_H
/* For maintainers: the stock views are VerticalMenuView and VerticalSettingsMenuView (finding 203 section 4). */
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/settings_pane.h>

/** The measurements of a settings pane. Get the stock values with `dk_settings_pane_style_stock`, change the fields that you need, and give the struct to `dk_settings_pane_draw`. */
typedef struct dk_settings_pane_style {
    int32_t text_x;       /**< the left column of the title */
    int32_t text_y;       /**< the top row of the title */
    int32_t text_rows;    /**< the rows that the call clears for the title, from `text_y` */
    int32_t rule_y;       /**< the row of the line */
    int32_t rule_x;       /**< the left column of the line */
    int32_t rule_w;       /**< the width of the line */
    const dk_glyph *icon; /**< the icon of the menu, or NULL for none */
    int32_t icon_x;       /**< the left column of the icon */
    int32_t icon_bottom;  /**< the empty rows between the icon and the bottom of the box */
} dk_settings_pane_style;

/**
 * Returns the style of the stock settings pane, with no icon.
 * @return the style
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
 * Draws the settings pane in the box `c`. It clears the rows of the title only, not the whole box.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect` or `text` call
 * @param title the title of the menu; NULL or "" draws nothing, and no line
 * @param style the measurements, from `dk_settings_pane_style_stock`; NULL for the stock style. The icon also needs a canvas with a `glyph` call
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
