/* The views of the menu (menu_view.h). */
#include "menu_view.h"

static void menu_view_released(void *arg)
{
    menu_view *v = arg;
    *v->slot = 0;
    v->release(v);
}

int menu_view_open_ticking(dk_ui *ui, menu_view *v, menu_view **slot, const char *id,
                           void (*draw)(void *, const dk_canvas *),
                           int32_t (*input)(void *, const dk_input_event *), void (*tick)(void *),
                           uint32_t tick_ms)
{
    dk_ui_view_desc desc = {sizeof desc, id, 0, draw, input, menu_view_released, v, tick, tick_ms};
    v->slot = slot;
    v->handle = dk_ui_view_open(ui, &desc);
    if (!v->handle)
        return 0;
    *slot = v;
    return 1;
}

int menu_view_open(dk_ui *ui, menu_view *v, menu_view **slot, const char *id,
                   void (*draw)(void *, const dk_canvas *),
                   int32_t (*input)(void *, const dk_input_event *))
{
    return menu_view_open_ticking(ui, v, slot, id, draw, input, 0, 0);
}

void menu_view_close(const menu_view *v)
{
    if (v && v->handle)
        dk_ui_view_close(v->handle);
}
