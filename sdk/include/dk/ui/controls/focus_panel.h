/**
 * @file dk/ui/controls/focus_panel.h
 *
 * A side panel of a focus is a list of text rows beside the main list. It has its own cursor, its own window and the keys of a list.
 *
 * Use it when a screen with a focus (<dk/ui/controls/focus.h>) opens a panel of actions for a row. The focus keeps the cursor. You keep the texts and draw them with `dk_side_panel_draw` (<dk/ui/components/side_panel.h>).
 */
#ifndef DK_UI_CONTROLS_FOCUS_PANEL_H
#define DK_UI_CONTROLS_FOCUS_PANEL_H
/* For maintainers: the state and the behaviour are the focus's, in the system package (runtime/core/focus). The chooser view (sdk/src/chooser/view.c), which a module links, is the user. */
#include <dk/ui/controls/focus.h>
#include <stdint.h>

/**
 * Adds a side panel to the focus. The panel has no focus until you give it one (`dk_focus_set`), usually when the list reports `DK_FOCUS_LIST_ADJUSTED`.
 * NO, and the arrow that points back to the list, report `DK_FOCUS_PANEL_LEAVE`. A refused call is logged and the focus stays as it was.
 * @param focus the focus of the view
 * @param side 0 for a panel at the left edge, 1 for the right edge (`dk_panel_side`)
 * @return the component, or `DK_FOCUS_NONE` when the call is refused
 * @since runtime 0.22.0
 */
dk_component dk_focus_add_panel(dk_focus *focus, uint32_t side);

/**
 * Sets the number of rows of the panel and its cursor. Call it when the panel opens.
 * @param focus the focus of the view
 * @param panel the component that `dk_focus_add_panel` returned
 * @param count the rows
 * @param row the row of the cursor; it is kept in range
 * @since runtime 0.22.0
 */
void dk_focus_panel_show(dk_focus *focus, dk_component panel, uint32_t count, uint32_t row);

/**
 * Tells the focus how many rows the panel holds. A move with FUNC steps by this number. Your draw calls it.
 * @since runtime 0.22.0
 */
void dk_focus_panel_shown(dk_focus *focus, dk_component panel, uint32_t rows);

/**
 * Returns the row of the panel cursor.
 * @since runtime 0.22.0
 */
uint32_t dk_focus_panel_selected(dk_focus *focus, dk_component panel);

/**
 * Returns the first row that the panel shows.
 * @since runtime 0.22.0
 */
uint32_t dk_focus_panel_top(dk_focus *focus, dk_component panel);
#endif
