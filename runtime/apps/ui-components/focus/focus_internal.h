/* core/ui-components: what the focus connectors of the package read of a focus (package-internal: none of these is an import of a module). The files that include this header are the focus layer
   of the package (focus_list.c, plain_list.c, focus_panel.c, scroll_page.c, chooser_view.c): they read the cursor, the window and the scroll position of the module's focus and call the drawing
   components with them. They are listed in tools/nx/layercheck/ui-layers.mjs. */
#ifndef DK_UI_COMPONENTS_FOCUS_INTERNAL_H
#define DK_UI_COMPONENTS_FOCUS_INTERNAL_H
#include "../src/ui_components.h"
#include <dk/ui/controls/focus.h>

/** The rows the box of a list holds, which the focus keeps for the page of a FUNC move: called by the list's draw on every frame. */
void dk_focus_list_shown(dk_focus *focus, dk_component list, uint32_t rows);
/** The window start of a list, the cursor and the window of a panel and the page of a scroll component: read and reported by the draws of the package. */
uint32_t dk_focus_list_top(dk_focus *focus, dk_component list);
uint32_t dk_focus_panel_top(dk_focus *focus, dk_component panel);
uint32_t dk_focus_panel_selected(dk_focus *focus, dk_component panel);
void dk_focus_panel_shown(dk_focus *focus, dk_component panel, uint32_t rows);
uint32_t dk_focus_scroll_top(dk_focus *focus, dk_component scroll);
void dk_focus_scroll_set(dk_focus *focus, dk_component scroll, uint32_t count, uint32_t fit);

/* The verbs and the draws of the side panel, the scroll view and the plain list of a focus. They are used by the chooser view of this part only: no module calls them, so none is an import. */
#include <dk/ui/components/browser_list.h>

/** Declare a side panel of the view: a list of text rows beside the main list, with its own cursor, its own window and the keys of a list. The panel has no focus until the module gives it
    one (`dk_focus_set`), usually when the list reports `DK_FOCUS_LIST_ADJUSTED`; which panel is open is which component has the focus. NO and the arrow that points back to the list report
    `DK_FOCUS_PANEL_LEAVE`. The texts are the module's: it gives the count with `dk_focus_panel_show` and draws them (`dk_focus_panel_draw`, <dk/ui/components/side_panel.h>). A refusal is logged and the
    focus stays as it was.
    @param side 0 for a panel at the left edge (`DK_PANEL_SIDE_LEFT`), 1 for the right edge
    @return the component, or `DK_FOCUS_NONE` when refused (a bad side, a full focus) */
dk_component dk_focus_add_panel(dk_focus *focus, uint32_t side);

/** The panel `panel` shows `count` rows with the cursor on `row` (kept in range). Safe to repeat. Call it when the panel opens. */
void dk_focus_panel_show(dk_focus *focus, dk_component panel, uint32_t count, uint32_t row);

/** Declare a read-only page that is taller than the screen (INFO text). UP and DOWN move it a row, with FUNC a page, the level knob by the list's feel; NO on a tap reports
    `DK_FOCUS_SCROLL_BACK`. The text and the rows are drawn by `dk_focus_scroll_page_draw` (<dk/ui/components/scroll_page.h>). It has no focus until the module gives it one (`dk_focus_set`).
    @return the component, or `DK_FOCUS_NONE` when refused (a full focus) */
dk_component dk_focus_add_scroll(dk_focus *focus);

/** The page of `scroll` goes back to its first row. Call it when the page opens with new text. Safe to repeat. */
void dk_focus_scroll_to_top(dk_focus *focus, dk_component scroll);

/** Give the component `component` the focus: its chords go to the view pool. Refused (logged) for a component that does not exist. Safe to repeat. */
void dk_focus_set(dk_focus *focus, dk_component component);

/** The component that has the focus, or `DK_FOCUS_NONE` when the focus has no component. */
dk_component dk_focus_focused(dk_focus *focus);

/**
 * Draws the list that a focus serves as plain rows in `c`, the look of the stock sample browser (finding 234 [D]): compact rows at pitch 8, the cursor row inverted, each row `left`, the name and `right`
 * (kept at the right edge) in aligned columns, and the scroll bar at the right edge when there are more rows than the box holds. The window follows the cursor: the rows scroll by one at the edge of
 * the box, and a FUNC move steps by the rows the box holds (the draw tells the focus). The cursor, the window and the knob are the focus's, as in `dk_focus_list_draw`. An empty list draws `rows->empty`
 * centred. The title and the folder bar are the screen's.
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param list the component `dk_focus_add_list` returned
 * @param rows the rows now, made by `dk_browser_view_make` (<dk/ui/components/browser_list.h>); its `cursor` is ignored
 * @param style the measurements, made by `dk_browser_list_style_plain` (<dk/ui/components/browser_list.h>); NULL for the plain style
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
 * wrapped and how many the box holds, so the page rests with its last row at the bottom. An import of the system package (<dk/ui/components/scroll_page.h> has the drawing without a focus).
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param scroll the component `dk_focus_add_scroll` returned
 * @param text the lines, each ended by a newline ('\n'); NULL draws nothing
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_scroll_page_draw(const dk_canvas *c, dk_focus *focus, dk_component scroll,
                                   const char *text);

#endif
