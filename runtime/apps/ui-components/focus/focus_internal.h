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
#endif
