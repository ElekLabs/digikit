/**
 * @file dk/ui/controls/focus_scroll.h
 *
 * A scroll page of a focus is a read-only text that is taller than the screen, for example an INFO page.
 *
 * Use it in a screen with a focus (<dk/ui/controls/focus.h>). UP and DOWN move the page one row, with FUNC one page, and the level knob moves it too. NO reports `DK_FOCUS_SCROLL_BACK`.
 * The focus keeps the first row. You wrap and draw the text.
 */
#ifndef DK_UI_CONTROLS_FOCUS_SCROLL_H
#define DK_UI_CONTROLS_FOCUS_SCROLL_H
/* For maintainers: the state and the behaviour are the focus's, in the system package (runtime/core/focus). The chooser view (sdk/src/chooser/view.c), which a module links, is the user. */
#include <dk/ui/controls/focus.h>
#include <stdint.h>

/**
 * Adds a scroll page to the focus. It has no focus until you give it one (`dk_focus_set`).
 * @return the component, or `DK_FOCUS_NONE` when the call is refused (a full focus)
 * @since runtime 0.22.0
 */
dk_component dk_focus_add_scroll(dk_focus *focus);

/**
 * Puts the page back on its first row. Call it when the page opens with a new text.
 * @since runtime 0.22.0
 */
void dk_focus_scroll_to_top(dk_focus *focus, dk_component scroll);

/**
 * Tells the focus how many rows the wrapped text has and how many the screen holds. Your draw calls it, so the page stops with its last row at the bottom.
 * @param focus the focus of the view
 * @param scroll the component that `dk_focus_add_scroll` returned
 * @param count the rows of the text
 * @param fit the rows that the screen holds
 * @since runtime 0.22.0
 */
void dk_focus_scroll_set(dk_focus *focus, dk_component scroll, uint32_t count, uint32_t fit);

/**
 * Returns the first row of the page.
 * @since runtime 0.22.0
 */
uint32_t dk_focus_scroll_top(dk_focus *focus, dk_component scroll);
#endif
