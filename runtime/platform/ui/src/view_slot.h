/* core/ui: the state of the pool of module views (view_pool.h): the slots and what the pool's own files do to one. Private to view_pool.c, view_route.c, view_unwind.c, the one `ui_views`
   object of module_views.c and the host test; a caller of the pool uses only view_pool.h. */
#ifndef DK_UI_VIEW_SLOT_H
#define DK_UI_VIEW_SLOT_H
#include "view_pool.h"

enum { UI_VIEW_FREE, UI_VIEW_OPENING, UI_VIEW_OPEN, UI_VIEW_CLOSING };

typedef struct ui_view {
    uint8_t state;
    uint16_t count; /* changes at each open of this slot; part of the handle */
    uintptr_t owner;
    uint32_t fw_view;     /* the firmware view, opaque */
    dk_ui_view_desc desc; /* a copy */
} ui_view;

struct ui_views {
    ui_view v[DK_UI_VIEWS];
    uint32_t
        synthetic; /* inside the delivery of a synthetic up (view_unwind.c): a view cannot be opened then */
    const ui_view_fw *fw;
    ui_defer *defer; /* the actions that wait for a key release, shared with the text input */
};

/* Clears the desc of a slot, or only its callbacks and argument (the flags stay: they say how the firmware view treats keys until it is gone). */
void ui_view_clear_desc(ui_view *v);
void ui_view_drop_callbacks(ui_view *v);

#endif
