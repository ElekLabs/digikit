/* menu_view.h: the one owner of how a view of the menu opens and goes. The view's state is an arena block that starts with a `menu_view`; `slot` names the menu's pointer to it, which is set while
   the view is open and cleared when it is gone, whoever closed it. Hand-written. */
#ifndef MENU_VIEW_H
#define MENU_VIEW_H
#include <dk/platform/ui.h>
#include <dk/platform/input_event.h>

typedef struct menu_view {
    dk_ui_view *handle;
    struct menu_view **slot;
    void (*release)(struct menu_view *v); /* gives the block and what it holds back */
} menu_view;

/* Opens the view under `id` with its draw and input, which get the block. 0: the pool refused it; the block is still the caller's. */
int menu_view_open(dk_ui *ui, menu_view *v, menu_view **slot, const char *id,
                   void (*draw)(void *, const dk_canvas *),
                   int32_t (*input)(void *, const dk_input_event *));
/* `menu_view_open` for a view that also has a tick, every `tick_ms`. */
int menu_view_open_ticking(dk_ui *ui, menu_view *v, menu_view **slot, const char *id,
                           void (*draw)(void *, const dk_canvas *),
                           int32_t (*input)(void *, const dk_input_event *), void (*tick)(void *),
                           uint32_t tick_ms);
/* Closes the view; nothing for NULL. */
void menu_view_close(const menu_view *v);

#endif
