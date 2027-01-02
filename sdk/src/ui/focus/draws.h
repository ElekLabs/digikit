/* The draws of a focus that the chooser view uses (plain_list.c, panel.c, scroll_page.c): they read the cursor, the window and the scroll position of the module's focus and call the drawing components with
   them. SDK sources that a module links; `dk_focus_list_draw` (list.c) is the public one, in <dk/ui/controls/focus.h>. */
#ifndef DK_SDK_UI_FOCUS_DRAWS_H
#define DK_SDK_UI_FOCUS_DRAWS_H
#include <dk/ui/components/browser_list.h>
#include <dk/ui/controls/focus.h>
#include <dk/ui/controls/focus_panel.h>
#include <dk/ui/controls/focus_scroll.h>

struct dk_page_lines;

/**
 * Draws the list that a focus serves as plain rows in `c`, the look of the stock sample browser (finding 234 [D]): compact rows at pitch 8, the cursor row inverted, each row `left`, the name and `right`
 * (kept at the right edge) in aligned columns, and the scroll bar at the right edge when there are more rows than the box holds. The window follows the cursor: the rows scroll by one at the edge of
 * the box, and a FUNC move steps by the rows the box holds (the draw tells the focus). The cursor, the window and the knob are the focus's, as in `dk_focus_list_draw`. An empty list draws `rows->empty`
 * centred. The title and the folder bar are the screen's.
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param list the component `dk_focus_add_list` returned
 * @param rows the rows now, made by `dk_browser_view_make` (<dk/ui/components/browser_list.h>); its `cursor` is ignored
 * @param style the measurements, made by `dk_browser_list_style_stock` (<dk/ui/components/browser_list.h>), or NULL for the plain style
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_list_draw_plain(const dk_canvas *c, dk_focus *focus, dk_component list,
                                  const struct dk_browser_view *rows,
                                  const struct dk_browser_list_style *style);

/**
 * Draws the side panel that a focus serves (`dk_focus_add_panel`), open, over the list box `c`. The cursor and the window are the focus's, so the module keeps none. The draw tells the focus how many
 * rows the panel holds, and a FUNC move steps by that number. Call it in `draw` while the panel has the focus.
 * @param c the list box; NULL draws nothing
 * @param focus the view's focus
 * @param panel the component `dk_focus_add_panel` returned
 * @param side the box edge the panel is on: 0 left, 1 right (`dk_panel_side` of <dk/ui/components/side_panel.h>)
 * @param items the item texts: `count` of them (the module's; `dk_focus_panel_show` gave the count to the focus)
 * @param count the items in all
 * @param style the measurements, made by `dk_side_panel_style_stock`; NULL for the stock style
 * @return the item rows the panel holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_panel_draw(const dk_canvas *c, dk_focus *focus, dk_component panel, uint32_t side,
                             const char *const *items, uint32_t count, const void *style);

/**
 * Draws a text page in `c`, which is its box, below the screen's title bar, from the first row of the scroll component of a focus (`dk_focus_add_scroll`). Tells the focus how many rows the text has when
 * wrapped and how many the box holds, so the page rests with its last row at the bottom. (../scroll_page.h has the drawing without a focus).
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param scroll the component `dk_focus_add_scroll` returned
 * @param lines the lines (../scroll_page.h), pulled on every call; NULL draws nothing
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_scroll_page_draw(const dk_canvas *c, dk_focus *focus, dk_component scroll,
                                   const struct dk_page_lines *lines);

#endif
