/* <dk/ui/metrics/settings_pane.h>: the measurements of the left pane of the stock settings lists (VerticalMenuView and VerticalSettingsMenuView, finding 203 section 4 [V]; verified
   against the paints 0x4011a234 and 0x4011ad24 and the ctor 0x40119f6c, one geometry on every device). The pane is shown only for a non-empty title: the title is drawn at x 3 with its
   capitals on rows 3..7 (a clear box of rows 2..8), and a 1 pixel rule lies under it on screen row 11 from column 3 to column 36. The settings rows start at column 39
   (<dk/ui/metrics/list.h>), so the pane is the 39 columns before them. The stock also blits the menu's icon at 1, 1 counted up from the bottom, so at the bottom left (paint 0x4011a234 calls the blit 0x40114168 with the icon object of the view, x 1, y_up 1; the size is the object's own and not fixed [O]): the component draws one when its style has an icon.
   The one source: the settings pane component (<dk/ui/components/settings_pane.h>) reads it here. */
#ifndef DK_UI_METRICS_SETTINGS_PANE_H
#define DK_UI_METRICS_SETTINGS_PANE_H

enum {
    DK_SETTINGS_PANE_W =
        39, /* the pane: screen columns 0..38, the rows' bar starts at 39 (finding 203 section 4 [V]) */
    DK_SETTINGS_PANE_TEXT_X = 3, /* the title's left column: `draw_box(font, 3, H-8, left)` */
    DK_SETTINGS_PANE_TEXT_Y =
        2, /* the title's top row: the clear box is rows 2..8, the capitals 3..7 */
    DK_SETTINGS_PANE_TEXT_ROWS = 7,  /* rows of the title's clear box */
    DK_SETTINGS_PANE_RULE_Y = 11,    /* the rule's screen row: y_up H-12 */
    DK_SETTINGS_PANE_RULE_X = 3,     /* the rule's left column */
    DK_SETTINGS_PANE_RULE_W = 34,    /* its width: columns 3..36 */
    DK_SETTINGS_PANE_ICON_X = 1,     /* the icon's left column: the stock blit's x 1 */
    DK_SETTINGS_PANE_ICON_BOTTOM = 1 /* empty rows under the icon: the stock blit's y_up 1 */
};

#endif
